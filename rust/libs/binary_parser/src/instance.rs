use std::sync::{Arc, RwLock};

use crate::expression::Number;
use crate::tags::Tag;

use crate::traits::State;
use crate::traits::{Endianess, StringFormat, Variable, VariableInstance};

pub struct Instance {
  location: u64,
  state: Arc<RwLock<dyn State>>,
  variable: Arc<dyn Variable>,
}

impl Instance {
  pub fn new(
    state: Arc<RwLock<dyn State>>,
    location: u64,
    variable: Arc<dyn Variable>,
  ) -> Instance {
    Instance {
      state,
      location,
      variable,
    }
  }
}

const CONST_VEV: Vec<Arc<dyn VariableInstance>> = vec![];

impl VariableInstance for Instance {
  fn get_variable(&self) -> Arc<dyn Variable> {
    self.variable.clone()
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
      .read()
      .unwrap()
      .solve(&self.variable.get_length())
      .unwrap_or(0.0) as u64
  }

  fn get_raw_value(&self) -> Option<u64> {
    self.state.read().unwrap().get_value_range(
      self.location,
      self.location
        + self
          .state
          .read()
          .unwrap()
          .solve(&self.variable.as_ref().get_length())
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

  fn get_child(&self, _tag: &Arc<Tag>) -> Option<Arc<dyn VariableInstance>> {
    None
  }

  fn get_children(&self) -> Vec<Arc<dyn VariableInstance>> {
    CONST_VEV
  }
}
