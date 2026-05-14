pub mod message;
pub mod signal;
pub mod vsdb;
mod xml_utils;

use std::path::Path;
use std::sync::Arc;

use anyhow::Result;
use protocol_to_hook::{
  DecodingSchema, Endianess, ExpressionValue, Field, Group, HookLister, Protocol, State, Variable,
};

use signal::{Endian, SigType};

/// Parse a VSDB file and return the raw VSDB structure.
pub fn read_vsdb(file: &Path) -> Result<vsdb::VSDB, String> {
  vsdb::VSDB::parse(file)
}

/// Parse a VSDB file and produce a Protocol suitable for hook generation.
pub fn gen_hook_from_vsdb_file(file: &Path) -> Result<Protocol> {
  let db = read_vsdb(file).map_err(|e| anyhow::anyhow!("{}", e))?;

  let hooks = db
    .rx_messages
    .iter()
    .filter_map(|msg| {
      let arb_id = u64::from_str_radix(msg.arb_id.trim_start_matches("0x"), 16)
        .or_else(|_| msg.arb_id.parse::<u64>())
        .ok()?;

      let signals: Vec<Arc<DecodingSchema>> = msg
        .signals
        .iter()
        .map(|sig| {
          let (start, length, endian) = match &sig.sig_type {
            SigType::Analog {
              start,
              length,
              endianness,
              ..
            } => (
              *start as u64,
              *length as u64,
              Some(match endianness {
                Endian::Big => Endianess::Big,
                Endian::Little => Endianess::Little,
              }),
            ),
            SigType::Boolean { start, length } => (*start as u64, *length as u64, None),
            SigType::StateEncoded {
              start,
              length,
              endianness,
              ..
            } => (
              *start as u64,
              *length as u64,
              Some(match endianness {
                Endian::Big => Endianess::Big,
                Endian::Little => Endianess::Little,
              }),
            ),
            SigType::Text { start, length } => (*start as u64, *length as u64, None),
          };

          let states = match &sig.sig_type {
            SigType::StateEncoded { states, .. } => Some(
              states
                .iter()
                .map(|(val, name)| State {
                  name: name.clone(),
                  description: None,
                  tag: None,
                  start: None,
                  end: None,
                  value: Some(*val as u64),
                })
                .collect(),
            ),
            _ => None,
          };

          Arc::new(DecodingSchema::Variable(Variable {
            name: Some(sig.description.clone()),
            short_name: None,
            long_name: None,
            tag: Some(sig.description.to_lowercase().replace(' ', "_")),
            aliases: None,
            extend: None,
            format: None,
            length: Some(ExpressionValue::Integer(length)),
            value: None,
            states,
            start: Some(ExpressionValue::Integer(start)),
            enable: None,
            summary: None,
            endian,
            hidden: None,
          }))
        })
        .collect();

      if signals.is_empty() {
        return None;
      }

      Some(HookLister {
        expression: ExpressionValue::String(format!("can_frame.arb_id == {}", arb_id)),
        location: "can_frame.data".to_string(),
        decoding: Arc::new(DecodingSchema::Field(Field::Group(Group {
          aliases: None,
          enable: None,
          extend: None,
          fields: signals,
          format: None,
          long_name: None,
          name: Some(msg.description.clone()),
          recursion: None,
          short_name: None,
          start: None,
          tag: Some(msg.description.to_lowercase().replace(' ', "_")),
          hidden: None,
        }))),
      })
    })
    .collect();

  Ok(Protocol {
    hooks,
    derived_messages: Vec::new(),
  })
}

#[cfg(test)]
mod tests {
  #[test]
  fn it_works() {
    // Placeholder — needs a real .vsdb file to test
  }
}
