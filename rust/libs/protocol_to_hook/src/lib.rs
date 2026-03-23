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

use binary_parser::{Hook, SchemaInitializer, Tag, VariableSchema, VariableSchemaInitializer};
use expression_parser::gen_expression;
use segment_gen::gen_schema_from_protocol;
pub use serde_decoding::{
  DecodingSchema, Endianess, ExpressionValue, Field, Group, HookLister, Loop, LoopState, Protocol,
  State, Variable,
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
  let hooks = protocol.hooks.clone();
  Ok(
    hooks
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
      .collect::<Result<Vec<Hook>>>()?,
  )
}
