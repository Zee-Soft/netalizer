//! Collects all state `tag → value` mappings from an ANDF protocol.
//!
//! Recursively walks every DecodingSchema node looking for Variables with `states`.
//! Each state that has both a `tag` and a `value` is registered in a HashMap.
//! This map is later used by the expression parser to resolve `#StateName` references
//! to their numeric values (e.g. `#Ethercat_CMD_APRD → 1`).

use std::collections::HashMap;

use crate::serde_decoding::{DecodingSchema, Field, Protocol};

/// Entry point: extract all state tags from every hook in the protocol.
pub fn extract_state_from_file(yml: &Protocol) -> HashMap<String, u64> {
  let states = HashMap::new();

  let states = yml
    .hooks
    .iter()
    .fold(states, |acc, hook| extract_state_from_decoding(acc, &hook.decoding));

  yml
    .derived_messages
    .iter()
    .fold(states, |acc, derived_message| {
      if let Some(decoding) = derived_message.entry_decoding.as_ref() {
        extract_state_from_decoding(acc, decoding)
      } else {
        acc
      }
    })
}

/// Recursively traverse the DecodingSchema tree, collecting state tag→value pairs.
fn extract_state_from_decoding(
  states: HashMap<String, u64>,
  decoding: &DecodingSchema,
) -> HashMap<String, u64> {
  let mut states = states;
  match decoding {
    DecodingSchema::Field(field) => match field {
      Field::Group(group) => {
        for field in group.fields.iter() {
          states = extract_state_from_decoding(states, field.as_ref());
        }
      }
      Field::DerivedMessage(derived_message) => {
        for field in derived_message.fields.iter() {
          states = extract_state_from_decoding(states, field.as_ref());
        }
      }
      Field::Switch(switch) => {
        for case in switch.cases.iter() {
          states = extract_state_from_decoding(states, case.1.as_ref());
        }
      }
      Field::ElseIf(else_if) => {
        for expression in else_if.expressions.iter() {
          states = extract_state_from_decoding(states, &expression.decoding);
        }
      }
      Field::Hook(hook) => {
        for field in hook.fields.iter() {
          states = extract_state_from_decoding(states, field.as_ref());
        }
      }
      Field::Lua(lua) => {
        for field in lua.fields.iter() {
          states = extract_state_from_decoding(states, field.as_ref());
        }
      }
    },
    DecodingSchema::Variable(variable) => {
      if let Some(var_states) = variable.states.as_ref() {
        for state in var_states {
          if let Some(tag) = state.tag.as_ref()
            && let Some(value) = state.value
          {
            states.insert(tag.clone(), value);
          }
        }
      }
    }
  }
  states
}
