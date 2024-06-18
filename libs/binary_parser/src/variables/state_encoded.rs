use crate::tags::Tag;
use crate::traits::VariableInstance;
use crate::traits::{Endianess, Variable};
use crate::Expression;

pub struct StateEncoded {
  pub tag: std::sync::Arc<Tag>,
  pub short_name: String,
  pub long_name: String,
  pub endianess: Endianess,

  pub unit: String,

  pub start: std::rc::Rc<Expression>,
  pub length: std::rc::Rc<Expression>,

  pub states: std::collections::HashMap<u64, String>,
}

impl StateEncoded {
  pub fn new(
    tag: std::sync::Arc<Tag>,
    short_name: &str,
    long_name: &str,
    endianess: Endianess,
    unit: &str,
    start: std::rc::Rc<Expression>,
    length: std::rc::Rc<Expression>,
    states: std::collections::HashMap<u64, String>,
  ) -> StateEncoded {
    StateEncoded {
      tag,
      short_name: String::from(short_name),
      long_name: String::from(long_name),
      endianess,
      unit: String::from(unit),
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

  fn get_short_name(&self) -> String {
    self.short_name.clone()
  }

  fn get_long_name(&self) -> String {
    self.long_name.clone()
  }

  fn get_unit(&self) -> String {
    self.unit.clone()
  }

  fn get_start(&self) -> std::rc::Rc<Expression> {
    self.start.clone()
  }

  fn get_length(&self) -> std::rc::Rc<Expression> {
    self.length.clone()
  }

  fn get_endianess(&self) -> Endianess {
    self.endianess
  }

  fn get_value(&self, inst: &dyn VariableInstance) -> Option<f64> {
    inst.get_raw_value().map(|f| f as f64)
  }

  fn get_value_as_string(&self, inst: &dyn VariableInstance) -> Option<String> {
    let val = inst.get_raw_value()?;
    Some(self.states.get(&val).unwrap_or(&val.to_string()).clone())
  }
}
