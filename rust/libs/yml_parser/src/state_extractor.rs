use std::collections::HashMap;

use crate::serde_decoding::{Decoding, DecodingSchema, Field, ProtocolFile};

pub fn extract_state_from_file(yml: &ProtocolFile) -> HashMap<String, u64> {
  let states = HashMap::new();

  let decoding = match yml.decoding.as_ref() {
    Some(decoding) => decoding,
    None => return states,
  };

  match decoding {
    Decoding::Inline(decoding_schema) => {
      extract_state_from_decoding(states, &decoding_schema.as_ref())
    }
    _ => states,
  }
}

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
      Field::Switch(switch) => {
        for case in switch.cases.iter() {
          states = extract_state_from_decoding(states, &case.1.as_ref());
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
    },
    DecodingSchema::Variable(variable) => {
      if let Some(var_states) = variable.states.as_ref() {
        for state in var_states {
          if let Some(tag) = state.tag.as_ref() {
            states.insert(tag.clone(), 0);
          }
        }
      }
    }
  }
  states
}
