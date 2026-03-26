#![allow(dead_code)]

use binary_parser::{Endianess, Expression, Number, Tag, Variable, VariableInstance, number_to_u64};

pub struct StateEncoded {
  pub aliases: std::sync::Arc<Vec<std::sync::Arc<Tag>>>,
  pub tag: std::sync::Arc<Tag>,
  pub endianess: Endianess,

  pub start: std::sync::Arc<Expression>,
  pub length: std::sync::Arc<Expression>,

  pub states: std::collections::HashMap<u64, String>,
}

impl StateEncoded {
  pub fn new(
    aliases: std::sync::Arc<Vec<std::sync::Arc<Tag>>>,
    tag: std::sync::Arc<Tag>,
    endianess: Endianess,
    start: std::sync::Arc<Expression>,
    length: std::sync::Arc<Expression>,
    states: std::collections::HashMap<u64, String>,
  ) -> StateEncoded {
    StateEncoded {
      aliases,
      tag,
      endianess,
      start,
      length,
      states,
    }
  }
}

impl Variable for StateEncoded {
  fn is_using_tag(&self, tag: &std::sync::Arc<Tag>) -> bool {
    self.tag == *tag
  }

  fn get_tags(&self) -> std::sync::Arc<Vec<std::sync::Arc<Tag>>> {
    self.aliases.clone()
  }

  fn get_start(&self) -> std::sync::Arc<Expression> {
    self.start.clone()
  }

  fn get_length(&self) -> std::sync::Arc<Expression> {
    self.length.clone()
  }

  fn get_endianess(&self) -> Endianess {
    self.endianess
  }

  fn get_value(&self, inst: &dyn VariableInstance) -> Option<Number> {
    inst.get_raw_value()
  }

  fn get_value_as_string(&self, inst: &dyn VariableInstance) -> Option<String> {
    let val = inst.get_raw_value()?;
    let key = number_to_u64(&val)?;
    Some(
      self
        .states
        .get(&key)
        .unwrap_or(&val.to_string())
        .clone(),
    )
  }
}
