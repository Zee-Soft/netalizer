use std::collections::HashMap;

use crate::serde_decoding::{DecodingSchema, Field, Protocol};

pub fn extract_state_from_file(yml: &Protocol) -> HashMap<String, u64> {
  let states = HashMap::new();

  yml.hooks.iter().fold(states, |acc, hook| {
    extract_state_from_decoding(acc, &hook.decoding)
  })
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
        if let Some(fields) = &hook.default_fields {
          for field in fields.iter() {
            states = extract_state_from_decoding(states, field.as_ref());
          }
        }
      }
    },
    DecodingSchema::Variable(variable) => {
      if let Some(var_states) = variable.states.as_ref() {
        for state in var_states {
          if let Some(tag) = state.tag.as_ref() {
            state.value.and_then(|x| states.insert(tag.clone(), x));
          }
        }
      }
    }
  }
  states
}
