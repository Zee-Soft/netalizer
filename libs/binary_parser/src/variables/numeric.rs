use crate::tags::Tag;
use crate::traits::VariableInstance;
use crate::traits::{Endianess, Variable};
use crate::Expression;

pub struct Numeric {
  tag: std::sync::Arc<Tag>,
  endianess: Endianess,

  start: std::rc::Rc<Expression>,
  length: std::rc::Rc<Expression>,

  offset: f64,
  multiplayer: f64,
}

impl Numeric {
  pub fn new(
    tag: std::sync::Arc<Tag>,
    short_name: &str,
    long_name: &str,
    endianess: Endianess,
    unit: &str,
    start: std::rc::Rc<Expression>,
    length: std::rc::Rc<Expression>,
    offset: f64,
    multiplayer: f64,
  ) -> Numeric {
    Numeric {
      tag,
      short_name: String::from(short_name),
      long_name: String::from(long_name),
      endianess,
      unit: String::from(unit),
      start,
      length,
      offset,
      multiplayer,
    }
  }
}

impl Variable for Numeric {
  fn is_using_tag(&self, tag: &std::sync::Arc<Tag>) -> bool {
    self.tag == *tag
  }

  fn get_endianess(&self) -> Endianess {
    self.endianess
  }

  fn get_start(&self) -> std::rc::Rc<Expression> {
    self.start.clone()
  }

  fn get_length(&self) -> std::rc::Rc<Expression> {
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
