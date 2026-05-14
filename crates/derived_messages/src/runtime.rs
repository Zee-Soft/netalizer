use std::{
    collections::HashSet,
    env, fs,
    path::{Path, PathBuf},
    sync::{Arc, RwLock},
};

use anyhow::Result;
use binary_parser::{Buffer, Hook, Hooks, Parser, ProcessedState, RuntimeContext, State, Tag};

use crate::DerivedMessageStore;

pub struct MessageParser {
    parser: Parser,
    pub(crate) runtime_context: Arc<DerivedMessageStore>,
    /// Lowercased top-level protocol tags that should be filtered from user-facing
    /// surfaces. Populated from `hidden: true` hook entries in loaded protocols.
    hidden_protocol_tags: HashSet<String>,
}

impl MessageParser {
    pub fn new() -> Result<MessageParser> {
        let mut parser = Parser::new();
        let mut hidden_protocol_tags = HashSet::new();

        for file in get_netalizer_archive_files() {
            let hidden = load_file(file, &mut parser)?;
            hidden_protocol_tags.extend(hidden);
        }

        Ok(MessageParser {
            parser,
            runtime_context: Arc::new(DerivedMessageStore::default()),
            hidden_protocol_tags,
        })
    }

    pub fn empty() -> MessageParser {
        MessageParser {
            parser: Parser::new(),
            runtime_context: Arc::new(DerivedMessageStore::default()),
            hidden_protocol_tags: HashSet::new(),
        }
    }

    pub fn load_file(&mut self, path: PathBuf) -> Result<()> {
        let hidden = load_file(path, &mut self.parser)?;
        self.hidden_protocol_tags.extend(hidden);
        Ok(())
    }

    /// Returns the set of lowercased top-level protocol tags whose decoded messages
    /// should be hidden from user-facing surfaces.
    pub fn hidden_protocol_tags(&self) -> &HashSet<String> {
        &self.hidden_protocol_tags
    }

    pub fn add_hook(&mut self, hook: Arc<Hook>) {
        self.parser.add_hook(hook);
    }

    pub fn get_hook(&self) -> Arc<Hooks> {
        self.parser.get_hook()
    }

    pub fn create_message(&self, buffer: Arc<Buffer>) -> Arc<RwLock<dyn State>> {
        self.parser
            .create_message_with_runtime(buffer, Some(self.runtime_context.clone()))
    }

    pub fn parse_message(
        &self,
        state: Arc<RwLock<dyn State>>,
        hook_tag: &Arc<Tag>,
    ) -> Option<Arc<RwLock<dyn ProcessedState>>> {
        self.parser.parse_message(state, hook_tag)
    }

    pub fn parse_buffer(&self, buffer: Arc<Buffer>) -> Option<Arc<RwLock<dyn ProcessedState>>> {
        self.runtime_context.clear_completed_messages();
        self.parser
            .parse_buffer_with_runtime(buffer, Some(self.runtime_context.clone()))
    }

    pub fn parse_buffer_messages(
        &self,
        buffer: Arc<Buffer>,
    ) -> Vec<Arc<RwLock<dyn ProcessedState>>> {
        self.runtime_context.clear_completed_messages();

        let mut messages = Vec::new();
        if let Some(message) = self
            .parser
            .parse_buffer_with_runtime(buffer, Some(self.runtime_context.clone()))
        {
            messages.push(message);
        }

        messages.extend(self.runtime_context.take_completed_messages());
        messages
    }

    pub fn parse_buffer_from_tag(
        &self,
        buffer: Arc<Buffer>,
        hook_tag: &Arc<Tag>,
    ) -> Option<Arc<RwLock<dyn ProcessedState>>> {
        self.parser.parse_buffer_from_tag_with_runtime(
            buffer,
            hook_tag,
            Some(self.runtime_context.clone()),
        )
    }
}

/// Loads a single protocol file (yml/dbc/vsdb) into `parser`, returning any
/// hidden top-level protocol tags declared in the file.
fn load_file(path: PathBuf, parser: &mut Parser) -> Result<Vec<String>> {
    if let Some(ext) = path.extension().and_then(|ext| ext.to_str()) {
        match ext {
            "yml" => {
                let (hooks, hidden) = read_yml_file_as_hooks(&path)?;
                hooks.into_iter().for_each(|hook| parser.add_hook(hook));
                return Ok(hidden);
            }
            "dbc" => {
                let (hooks, hidden) = read_dbc_file_as_hooks(&path)?;
                hooks.into_iter().for_each(|hook| parser.add_hook(hook));
                return Ok(hidden);
            }
            "vsdb" => {
                let (hooks, hidden) = read_vsdb_file_as_hooks(&path)?;
                hooks.into_iter().for_each(|hook| parser.add_hook(hook));
                return Ok(hidden);
            }
            _ => (),
        }
    }

    Ok(Vec::new())
}

fn read_dbc_file_as_hooks(path: &Path) -> Result<(Vec<Arc<Hook>>, Vec<String>)> {
    let yml = fs::read_to_string(path).unwrap();
    let protocol = dbc_parser::gen_hook_from_dbc_string(&yml)?;
    let hidden = protocol.hidden_protocol_tags();
    let hooks = protocol_to_hook::gen_hook_from_protocol(protocol)?;
    Ok((hooks.into_iter().map(Arc::new).collect(), hidden))
}

fn read_yml_file_as_hooks(path: &Path) -> Result<(Vec<Arc<Hook>>, Vec<String>)> {
    let yml = fs::read_to_string(path).unwrap();
    let protocol = yml_parser::gen_hook_from_yml_string(&yml)?;
    let hidden = protocol.hidden_protocol_tags();
    let hooks = protocol_to_hook::gen_hook_from_protocol(protocol)?;
    Ok((hooks.into_iter().map(Arc::new).collect(), hidden))
}

fn read_vsdb_file_as_hooks(path: &Path) -> Result<(Vec<Arc<Hook>>, Vec<String>)> {
    let protocol = vsdb_parser::gen_hook_from_vsdb_file(path)?;
    let hidden = protocol.hidden_protocol_tags();
    let hooks = protocol_to_hook::gen_hook_from_protocol(protocol)?;
    Ok((hooks.into_iter().map(Arc::new).collect(), hidden))
}

fn get_netalizer_archive_files() -> Vec<PathBuf> {
    let decoding_file_location =
        env::var("NETALIZER_FILE_ARCHIVE_LOCATION").unwrap_or(String::from(
            env::current_dir()
                .unwrap_or_default()
                .join("files")
                .to_str()
                .unwrap_or(""),
        ));

    let mut files: Vec<PathBuf> = Vec::new();
    get_files_recursively(&decoding_file_location, &mut files);
    files
}

fn get_files_recursively(dir: &str, files: &mut Vec<PathBuf>) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                get_files_recursively(path.to_str().unwrap(), files);
            } else if let Some(file_name) = path.extension()
                && file_name
                    .to_str()
                    .is_some_and(|s| s == "yml" || s == "vsdb")
            {
                files.push(path);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Result;
    use binary_parser::RuntimeContext;
    use protocol_to_hook::Protocol;
    use std::sync::Arc;

    #[test]
    fn test_parse() -> Result<()> {
        let _message_parser = MessageParser::new()?;
        Ok(())
    }

    #[test]
    fn derived_message_field_can_parse_assembled_buffer() -> Result<()> {
        let mut message_parser = MessageParser::empty();
        let protocol: Protocol = serde_yaml::from_str(
            r#"
version: 1.0.0
derived_messages:
  - expression: "1"
    location: root.raw
    init: derived.main
    lua: |
      function on_message(state, buffer_manager)
        local buf = buffer_manager:get_buffer(1)
        buf:set_buffer(state:get_payload("root.raw"))
        state:parse_buffer(buf)
        buf:clear()
      end
hooks:
  - expression: "1"
    location: parser.main
    decoding:
      tag: root
      type: group
      fields:
        - name: Raw
          tag: raw
          type: hook
          length: 16
  - expression: "1"
    location: derived.main
    decoding:
      tag: derived
      type: group
      fields:
        - name: Copy
          tag: copy
          length: 16
"#,
        )?;

        for hook in protocol_to_hook::gen_hook_from_protocol(protocol)? {
            message_parser.add_hook(Arc::new(hook));
        }

        let parsed =
            message_parser.parse_buffer_messages(Arc::new(Buffer::new(Arc::new(vec![0x12, 0x34]))));

        assert_eq!(parsed.len(), 2);

        let derived_message = parsed[1].read().unwrap();
        let copy = derived_message
            .get_variable_instance(&Tag::get_tag("derived.copy"))
            .expect("derived copy exists");

        assert_eq!(
            copy.get_value(),
            Some(binary_parser::number_from_u64(0x1234))
        );
        Ok(())
    }

    #[test]
    fn derived_message_can_resolve_init_from_named_decoding() -> Result<()> {
        let mut message_parser = MessageParser::empty();
        let protocol = yml_parser::gen_hook_from_yml_string(
            r#"
version: 1.0.0
derived_messages:
  - expression: "1"
    location: root.raw
    init: derived.main
    lua: |
      function on_message(state, buffer_manager)
        local buf = buffer_manager:get_buffer(1)
        buf:set_buffer(state:get_payload("root.raw"))
        state:parse_buffer(buf)
        buf:clear()
      end
hooks:
  - expression: "1"
    location: parser.main
    decoding:
      tag: root
      type: group
      fields:
        - name: Raw
          tag: raw
          type: hook
          length: 16
decodings:
  DERIVED:
    tag: derived
    type: group
    fields:
      - name: Copy
        tag: copy
        length: 16
"#,
        )?;

        for hook in protocol_to_hook::gen_hook_from_protocol(protocol)? {
            message_parser.add_hook(Arc::new(hook));
        }

        let parsed =
            message_parser.parse_buffer_messages(Arc::new(Buffer::new(Arc::new(vec![0x12, 0x34]))));

        assert_eq!(parsed.len(), 2);

        let derived_message = parsed[1].read().unwrap();
        let copy = derived_message
            .get_variable_instance(&Tag::get_tag("derived.copy"))
            .expect("derived copy exists");

        assert_eq!(
            copy.get_value(),
            Some(binary_parser::number_from_u64(0x1234))
        );
        Ok(())
    }

    #[test]
    fn parse_buffer_from_tag_can_start_from_non_root_hook() -> Result<()> {
        let mut message_parser = MessageParser::empty();
        let protocol: Protocol = serde_yaml::from_str(
            r#"
version: 1.0.0
hooks:
  - expression: "1"
    location: derived.main
    decoding:
      tag: derived
      type: group
      fields:
        - name: Copy
          tag: copy
          length: 16
"#,
        )?;

        for hook in protocol_to_hook::gen_hook_from_protocol(protocol)? {
            message_parser.add_hook(Arc::new(hook));
        }

        let parsed = message_parser
            .parse_buffer_from_tag(
                Arc::new(Buffer::new(Arc::new(vec![0x12, 0x34]))),
                &Tag::get_tag("derived.main"),
            )
            .expect("buffer parses from derived.main");

        let parsed = parsed.read().unwrap();
        let copy = parsed
            .get_variable_instance(&Tag::get_tag("derived.copy"))
            .expect("derived copy exists");

        assert_eq!(
            copy.get_value(),
            Some(binary_parser::number_from_u64(0x1234))
        );
        Ok(())
    }

    #[test]
    fn lua_field_can_set_manual_child_values() -> Result<()> {
        let mut message_parser = MessageParser::empty();
        let protocol: Protocol = serde_yaml::from_str(
            r#"
version: 1.0.0
hooks:
  - expression: "1"
    location: parser.main
    decoding:
      tag: root
      type: group
      fields:
        - name: Raw
          tag: raw
          length: 16
        - name: Script
          tag: script
          type: lua
          lua: |
            function on_message(state, fields)
              fields:set("copy", state:get("root.raw"))
            end
          fields:
            - name: Copy
              tag: copy
              format: hex
"#,
        )?;

        for hook in protocol_to_hook::gen_hook_from_protocol(protocol)? {
            message_parser.add_hook(Arc::new(hook));
        }

        let parsed = message_parser
            .parse_buffer(Arc::new(Buffer::new(Arc::new(vec![0x12, 0x34]))))
            .expect("buffer parses");

        let parsed = parsed.read().unwrap();
        let copy = parsed
            .get_variable_instance(&Tag::get_tag("root.script.copy"))
            .expect("manual lua copy exists");

        assert_eq!(
            copy.get_value(),
            Some(binary_parser::number_from_u64(0x1234))
        );
        Ok(())
    }

    #[test]
    fn can_hook_lists_can_select_decoding_by_arb_id() -> Result<()> {
        let mut message_parser = MessageParser::empty();

        let can_protocol: Protocol = serde_yaml::from_str(
            r#"
hooks:
  - expression: "1"
    location: parser.main
    decoding:
      name: CAN Frame
      tag: can
      type: group
      fields:
        - name: ArbId
          tag: arb_id
          length: 32
        - name: Data Length
          tag: data_length
          length: 8
        - name: Data
          tag: data
          type: hook
          length: can.data_length * 8
"#,
        )?;

        let isotp_protocol: Protocol = serde_yaml::from_str(
            r#"
hooks:
  - expression: can.arb_id == 0x7E8
    location: can.data
    decoding:
      name: ISO-TP
      tag: isotp
      type: group
      fields:
        - name: PCI Type
          tag: pci_type
          length: 4
        - name: Data Length
          tag: data_length
          length: 4
        - name: Payload
          tag: payload
          aliases:
            - isotp.payload
          type: hook
          length: isotp.data_length * 8
  - expression: can.arb_id == 0x7E8
    location: isotp.payload
    decoding:
      name: Payload Decoder
      tag: uds
      type: group
      fields:
        - name: Service
          tag: service
          length: 8
        - name: Rest
          tag: rest
          length: isotp.payload_bits - 8
"#,
        )?;

        for protocol in [can_protocol, isotp_protocol] {
            for hook in protocol_to_hook::gen_hook_from_protocol(protocol)? {
                message_parser.add_hook(Arc::new(hook));
            }
        }

        let frame = Arc::new(Buffer::new(Arc::new(vec![
            0x00, 0x00, 0x07, 0xE8, 0x08, 0x03, 0x62, 0xF1, 0x90, 0x00, 0x00, 0x00, 0x00,
        ])));

        let parsed = message_parser.parse_buffer(frame).expect("buffer parses");
        let parsed = parsed.read().unwrap();
        let service = parsed
            .get_variable_instance(&Tag::get_tag("uds.service"))
            .expect("uds service exists after arb-id-selected hook parse");

        assert_eq!(
            service.get_value(),
            Some(binary_parser::number_from_u64(0x62))
        );
        Ok(())
    }

    #[test]
    fn can_isotp_multi_frame_support_end_to_end() -> Result<()> {
        let mut message_parser = MessageParser::empty();
        let protocol: Protocol = serde_yaml::from_str(
            r#"
version: 1.0.0
derived_messages:
  - expression: can.arb_id == 0x7E8
    location: can.data
    init: uds.main
    lua: |
      function on_message(state, buffer_manager)
        local can_data = state:get_payload("can.data")
        local first_byte = string.byte(can_data, 1)
        local pci_type = (first_byte >> 4) & 0x0F
        local buf = buffer_manager:get_buffer(state:get("can.arb_id"))
        if pci_type == 1 then
          local second_byte = string.byte(can_data, 2)
          local total_bytes = ((first_byte & 0x0F) << 8) | second_byte
          local payload = string.sub(can_data, 3)
          buf:set_expected_length(total_bytes)
          buf:append(payload)
          if total_bytes <= 6 then
            state:parse_buffer(buf)
            buf:clear()
          end
        elseif pci_type == 2 then
          local payload = string.sub(can_data, 2)
          buf:append(payload)
          local expected = buf:get_expected_length()
          if expected and buf:length() >= expected then
            state:parse_buffer(buf)
            buf:clear()
          end
        end
      end
hooks:
  - expression: "1"
    location: parser.main
    decoding:
      name: CAN Frame
      tag: can
      type: group
      fields:
        - name: ArbId
          tag: arb_id
          length: 32
        - name: Data Length
          tag: data_length
          length: 8
        - name: Data
          tag: data
          type: hook
          length: can.data_length * 8
  - expression: "1"
    location: uds.main
    decoding:
      name: UDS
      tag: uds
      type: group
      fields:
        - name: Service
          tag: service
          length: 8
        - name: DID
          tag: did
          length: 16
        - name: Data Block
          tag: data_block
          length: 40
"#,
        )?;

        for hook in protocol_to_hook::gen_hook_from_protocol(protocol)? {
            message_parser.add_hook(Arc::new(hook));
        }

        let first_frame = Arc::new(Buffer::new(Arc::new(vec![
            0x00, 0x00, 0x07, 0xE8, 0x08, 0x10, 0x08, 0x62, 0xF1, 0x90, 0x12, 0x34, 0x56,
        ])));

        let first_messages = message_parser.parse_buffer_messages(first_frame);
        assert_eq!(first_messages.len(), 1);

        let first_root = first_messages[0].read().unwrap();
        let first_arb_id = first_root
            .get_variable_instance(&Tag::get_tag("can.arb_id"))
            .expect("first frame arb id exists");
        assert_eq!(
            first_arb_id.get_value(),
            Some(binary_parser::number_from_u64(0x7E8))
        );
        assert!(
            first_root
                .get_variable_instance(&Tag::get_tag("uds.service"))
                .is_none()
        );

        let assembled_buffer = message_parser
            .runtime_context
            .get_derived_buffer("uds.main", &[0x7E8]);
        assert_eq!(assembled_buffer.get_expected_length(), Some(8));
        assert_eq!(assembled_buffer.get_length(), 6);

        let second_frame = Arc::new(Buffer::new(Arc::new(vec![
            0x00, 0x00, 0x07, 0xE8, 0x08, 0x21, 0x78, 0x9A, 0x00, 0x00, 0x00, 0x00, 0x00,
        ])));

        let second_messages = message_parser.parse_buffer_messages(second_frame);
        assert_eq!(second_messages.len(), 2);

        let second_root = second_messages[0].read().unwrap();
        let second_arb_id = second_root
            .get_variable_instance(&Tag::get_tag("can.arb_id"))
            .expect("second frame arb id exists");
        assert_eq!(
            second_arb_id.get_value(),
            Some(binary_parser::number_from_u64(0x7E8))
        );

        let derived_message = second_messages[1].read().unwrap();
        let service = derived_message
            .get_variable_instance(&Tag::get_tag("uds.service"))
            .expect("uds service exists");
        let did = derived_message
            .get_variable_instance(&Tag::get_tag("uds.did"))
            .expect("uds did exists");
        let data_block = derived_message
            .get_variable_instance(&Tag::get_tag("uds.data_block"))
            .expect("uds data block exists");

        assert_eq!(
            service.get_value(),
            Some(binary_parser::number_from_u64(0x62))
        );
        assert_eq!(
            did.get_value(),
            Some(binary_parser::number_from_u64(0xF190))
        );
        assert_eq!(
            data_block.get_value(),
            Some(binary_parser::number_from_u64(0x123456789A))
        );
        Ok(())
    }
}
