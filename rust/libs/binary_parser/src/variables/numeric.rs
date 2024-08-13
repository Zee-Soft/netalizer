use crate::tags::Tag;
use crate::traits::VariableInstance;
use crate::traits::{Endianess, Variable};
use crate::Expression;

pub struct Numeric {
  aliases: std::sync::Arc<Vec<std::sync::Arc<Tag>>>,
  tag: std::sync::Arc<Tag>,

  endianess: Endianess,

  start: std::sync::Arc<Expression>,
  length: std::sync::Arc<Expression>,

  offset: f64,
  multiplayer: f64,
}

impl Numeric {
  pub fn new(
    tag: std::sync::Arc<Tag>,
    aliases: std::sync::Arc<Vec<std::sync::Arc<Tag>>>,
    endianess: Endianess,
    start: std::sync::Arc<Expression>,
    length: std::sync::Arc<Expression>,
    offset: f64,
    multiplayer: f64,
  ) -> Numeric {
    Numeric {
      aliases,
      endianess,
      length,
      multiplayer,
      start,
      tag,
      offset,
    }
  }
}

impl Variable for Numeric {
  fn is_using_tag(&self, tag: &std::sync::Arc<Tag>) -> bool {
    self.tag == *tag
  }

  fn get_tags(&self) -> std::sync::Arc<Vec<std::sync::Arc<Tag>>> {
    self.aliases.clone()
  }

  fn get_endianess(&self) -> Endianess {
    self.endianess
  }

  fn get_start(&self) -> std::sync::Arc<Expression> {
    self.start.clone()
  }

  fn get_length(&self) -> std::sync::Arc<Expression> {
    self.length.clone()
  }

  fn get_value(&self, inst: &dyn VariableInstance) -> Option<f64> {
    inst
      .get_raw_value()
      .map(|f| f as f64 * self.multiplayer + self.offset)
  }

  fn get_value_as_string(&self, inst: &dyn VariableInstance) -> Option<String> {
    Some(self.get_value(inst)?.to_string())
  }
}
