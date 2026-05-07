//! # protocol_to_hook
//!
//! Transforms ANDF protocol definitions (YAML) into executable `binary_parser::Hook` objects.
//!
//! ## Pipeline
//!
//! ```text
//! YAML file → Protocol (serde) → extract states → gen schema → compile expressions → Vec<Hook>
//! ```
//!
//! The single entry point is [`gen_hook_from_protocol`], which orchestrates:
//! 1. **State extraction** — collect all `#StateName → value` constants
//! 2. **Schema generation** — convert the decoding tree into a `NextSegment` chain
//! 3. **Expression compilation** — parse string expressions into RPN token arrays

use std::sync::Arc;

use binary_parser::{DerivedMessageSchema, Hook, Schema, SchemaInitializer, Tag, VariableSchemaInitializer};
pub use expression_parser::{gen_expression, validate_expression};
use segment_gen::gen_schema_from_protocol;
pub use serde_decoding::{
  DecodingSchema, DerivedMessageLister, Endianess, ExpressionValue, Field, Group, HookLister,
  Loop, LoopState, LuaField, Protocol, State, Variable,
};
use state_extractor::extract_state_from_file;

mod expression_parser;
mod segment_gen;
mod serde_decoding;
mod state_extractor;
mod traits;
mod variable_selector;
mod variables;

use anyhow::{Context, Result};

struct ExistingSchemaInitializer {
  schema: Arc<dyn Schema>,
}

impl ExistingSchemaInitializer {
  fn new(schema: Arc<dyn Schema>) -> ExistingSchemaInitializer {
    ExistingSchemaInitializer { schema }
  }
}

impl SchemaInitializer for ExistingSchemaInitializer {
  fn init(&self) -> Arc<dyn Schema> {
    self.schema.clone()
  }
}

/// Converts an ANDF `Protocol` (deserialized from YAML) into a list of `binary_parser::Hook`s.
///
/// Each hook in the protocol gets:
/// - A `VariableSchemaInitializer` built from the decoding tree (the parsing instructions)
/// - A compiled `Expression` from the hook's activation condition
/// - A `Tag` identifying the hook location it attaches to (e.g. `eth.payload`)
pub fn gen_hook_from_protocol(protocol: Protocol) -> Result<Vec<Hook>> {
  // Phase 1: Walk the entire protocol tree to collect state tag→value mappings.
  // These are used to resolve #StateName references in expressions (e.g. #Ethercat_CMD_APRD → 1).
  let states = extract_state_from_file(&protocol);
  let hooks = protocol
    .hooks
    .iter()
    .map(|x| -> Result<Hook> {
      // Phase 2: Convert the DecodingSchema tree into a NextSegment chain
      // (the runtime execution plan for the binary parser).
      let segment = gen_schema_from_protocol(&x.decoding, &states).context("No segment found")?;

      // Phase 3: Compile the hook's activation expression (e.g. "eth.type == 0x0800")
      // and wire everything into a binary_parser::Hook.
      let hook = Hook::new(
        Arc::new(VariableSchemaInitializer::new(segment.clone())?),
        Arc::new(gen_expression(&x.expression, &states, "")),
        Tag::get_tag(x.location.as_str()),
      );
      Ok(hook)
    })
    .collect::<Result<Vec<Hook>>>()?;

  let derived_message_hooks = protocol
    .derived_messages
    .iter()
    .map(|x| -> Result<Vec<Hook>> {
      let source_hook = Hook::new(
        Arc::new(ExistingSchemaInitializer::new(Arc::new(DerivedMessageSchema::new(
          x.lua.clone(),
          Tag::get_tag(&x.init),
          Tag::get_tag(&x.init),
        )))),
        Arc::new(gen_expression(&x.expression, &states, "")),
        Tag::get_tag(x.location.as_str()),
      );

      let mut hooks = vec![source_hook];

      if let Some(entry_decoding) = x.entry_decoding.as_ref() {
        let entry_segment = gen_schema_from_protocol(entry_decoding, &states)
          .context("No derived message entry segment found")?;

        hooks.push(Hook::new(
          Arc::new(VariableSchemaInitializer::new(entry_segment)?),
          Arc::new(gen_expression(&ExpressionValue::String("1".to_string()), &states, "")),
          Tag::get_tag(&x.init),
        ));
      }

      Ok(hooks)
    })
    .collect::<Result<Vec<Vec<Hook>>>>()?;

  Ok(hooks
    .into_iter()
    .chain(derived_message_hooks.into_iter().flatten())
    .collect())
}

#[cfg(test)]
mod tests {
  use std::sync::Arc;

  use binary_parser::{Buffer, Parser, ProcessedState};

  use super::*;

  fn parse_with_protocol(
    protocol_yml: &str,
    data: Vec<u8>,
  ) -> Arc<std::sync::RwLock<dyn ProcessedState>> {
    let protocol: Protocol = serde_yaml::from_str(protocol_yml).expect("protocol parses");
    let hooks = gen_hook_from_protocol(protocol).expect("hooks build");
    let mut parser = Parser::new();
    for hook in hooks {
      parser.add_hook(Arc::new(hook));
    }

    parser
      .parse_buffer(Arc::new(Buffer::new(Arc::new(data))))
      .expect("buffer parses")
  }

  #[test]
  fn hook_runs_after_trailing_variables_following_group_field() {
    let parsed = parse_with_protocol(
      r#"
version: 1.0.0
hooks:
  - expression: "1"
    location: parser.main
    decoding:
      tag: root
      type: group
      fields:
        - name: Prefix
          tag: prefix
          length: 3
        - name: Flags
          tag: flags
          type: group
          fields:
            - name: A
              tag: a
              length: 1
            - name: B
              tag: b
              length: 1
            - name: C
              tag: c
              length: 1
        - name: Trailer
          tag: trailer
          length: 13
        - name: Payload
          tag: payload
          type: hook
          length: 8
  - expression: "1"
    location: root.payload
    decoding:
      tag: child
      type: group
      fields:
        - name: Inner
          tag: inner
          length: 8
"#,
      vec![0xFF, 0xFF, 0xFF, 0xFF],
    );

    let parsed = parsed.read().expect("state readable");
    let inner = parsed
      .get_variable_instance(&Tag::get_tag("child.inner"))
      .expect("child.inner exists");
    let trailer = parsed
      .get_variable_instance(&Tag::get_tag("root.trailer"))
      .expect("root.trailer exists");

    assert_eq!(trailer.get_start(), 6);
    assert_eq!(trailer.get_end(), 19);
    assert_eq!(inner.get_start(), 19);
    assert_eq!(inner.get_end(), 27);
  }

  #[test]
  fn lua_field_can_execute_and_parse_child_fields() {
    let parsed = parse_with_protocol(
      r#"
version: 1.0.0
hooks:
  - expression: "1"
    location: parser.main
    decoding:
      tag: root
      type: group
      fields:
        - name: Length
          tag: length
          length: 8
        - name: Script
          tag: script
          type: lua
          lua: |
            function on_message(state, fields)
              fields:set("payload", 0xAABB)
            end
          fields:
            - name: Payload
              tag: payload
              format: hex
"#,
      vec![0x02, 0xAA, 0xBB],
    );

    let parsed = parsed.read().expect("state readable");
    let payload = parsed
      .get_variable_instance(&Tag::get_tag("root.script.payload"))
      .expect("payload exists");

    assert_eq!(payload.get_value(), Some(binary_parser::number_from_u64(0xAABB)));
  }

  #[test]
  #[ignore = "Known reduced repro for dynamic trailing field hook placement; DHCP path is covered separately"]
  fn hook_waits_for_dynamic_trailing_field_after_group_field() {
    let parsed = parse_with_protocol(
      r#"
version: 1.0.0
hooks:
  - expression: "1"
    location: parser.main
    decoding:
      tag: root
      type: group
      fields:
        - name: Dynamic bytes
          tag: dyn_bytes
          length: 8
        - name: Flags
          tag: flags
          type: group
          fields:
            - name: A
              tag: a
              length: 1
            - name: B
              tag: b
              length: 1
            - name: C
              tag: c
              length: 1
        - name: Trailer
          tag: trailer
          length: 13
        - name: Dynamic field
          tag: dynamic_field
          length: ^.dyn_bytes * 8
        - name: Payload
          tag: payload
          type: hook
          length: 8
  - expression: "1"
    location: root.payload
    decoding:
      tag: child
      type: group
      fields:
        - name: Inner
          tag: inner
          length: 8
"#,
      vec![0x02, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF],
    );

    let parsed = parsed.read().expect("state readable");
    let dynamic_field = parsed
      .get_variable_instance(&Tag::get_tag("root.dynamic_field"))
      .expect("root.dynamic_field exists");
    let inner = parsed
      .get_variable_instance(&Tag::get_tag("child.inner"))
      .expect("child.inner exists");

    assert_eq!(dynamic_field.get_start(), 24);
    assert_eq!(dynamic_field.get_end(), 40);
    assert_eq!(inner.get_start(), 40);
    assert_eq!(inner.get_end(), 48);
  }
}
