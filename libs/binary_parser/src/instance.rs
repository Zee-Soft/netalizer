use crate::expression::Number;
use crate::tags::Tag;

use crate::traits::State;
use crate::traits::{Endianess, StringFormat, Variable, VariableInstance};

pub struct Instance {
  location: u64,
  state: std::rc::Rc<std::cell::RefCell<dyn State>>,
  variable: std::rc::Rc<dyn Variable>,
}

impl Instance {
  pub fn new(
    state: std::rc::Rc<std::cell::RefCell<dyn State>>,
    location: u64,
    variable: std::rc::Rc<dyn Variable>,
  ) -> Instance {
    Instance {
      state,
      location,
      variable,
    }
  }
}

const CONST_VEV: Vec<std::rc::Rc<dyn VariableInstance>> = vec![];

impl VariableInstance for Instance {
  fn get_variable(&self) -> Option<std::rc::Rc<dyn Variable>> {
    Some(self.variable.clone())
  }

  fn get_start(&self) -> u64 {
    self.location
  }

  fn get_end(&self) -> u64 {
    self.location + self.get_length()
  }

  fn get_length(&self) -> u64 {
    self
      .state
      .borrow()
      .solve(&self.variable.get_length(), None)
      .unwrap_or(0.0) as u64
  }

  fn get_raw_value(&self) -> Option<u64> {
    self.state.borrow().get_value_range(
      self.location,
      self.location
        + self
          .state
          .borrow()
          .solve(&self.variable.as_ref().get_length(), None)
          .unwrap_or(0.0) as u64,
      self.variable.as_ref().get_endianess() == Endianess::BigEndian,
    )
  }

  fn get_value(&self) -> Option<Number> {
    self.variable.get_value(self)
  }

  fn get_value_as_string(&self, _format: StringFormat) -> Option<String> {
    self.variable.get_value_as_string(self)
  }

  fn get_child(&self, _tag: &std::sync::Arc<Tag>) -> Option<std::rc::Rc<dyn VariableInstance>> {
    None
  }

  fn get_children(&self) -> Vec<std::rc::Rc<dyn VariableInstance>> {
    CONST_VEV
  }
}
