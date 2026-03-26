#![allow(dead_code)]

use binary_parser::{Endianess, Expression, Number, Tag, Variable, VariableInstance};

pub struct Numeric {
  aliases: std::sync::Arc<Vec<std::sync::Arc<Tag>>>,
  tag: std::sync::Arc<Tag>,

  endianess: Endianess,

  start: std::sync::Arc<Expression>,
  length: std::sync::Arc<Expression>,

  offset: Number,
  multiplayer: Number,
}

impl Numeric {
  pub fn new(
    tag: std::sync::Arc<Tag>,
    aliases: std::sync::Arc<Vec<std::sync::Arc<Tag>>>,
    endianess: Endianess,
    start: std::sync::Arc<Expression>,
    length: std::sync::Arc<Expression>,
    offset: Number,
    multiplayer: Number,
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

  fn get_value(&self, inst: &dyn VariableInstance) -> Option<Number> {
    inst
      .get_raw_value()
      .map(|f| f * self.multiplayer.clone() + self.offset.clone())
  }

  fn get_value_as_string(&self, inst: &dyn VariableInstance) -> Option<String> {
    Some(self.get_value(inst)?.to_string())
  }
}
