use std::sync::{Arc, RwLock};

use crate::expression::Number;

use crate::traits::State;
use crate::traits::{StringFormat, Variable, VariableInstance};

#[derive(Debug)]
pub struct ValueInstance {
  value: Number,
  location: u64,
  state: Arc<RwLock<dyn State>>,
  variable: Arc<dyn Variable>,
}

impl ValueInstance {
  pub fn new(
    value: Number,
    state: Arc<RwLock<dyn State>>,
    location: u64,
    variable: Arc<dyn Variable>,
  ) -> ValueInstance {
    ValueInstance {
      value,
      location,
      state,
      variable,
    }
  }
}

impl VariableInstance for ValueInstance {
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

  fn get_raw_value(&self) -> Option<Number> {
    Some(self.value)
  }

  fn get_value(&self) -> Option<Number> {
    self.get_raw_value().map(|f| f as f64)
  }

  fn get_value_as_string(&self, _format: StringFormat) -> Option<String> {
    Some(self.get_value()?.to_string())
  }
}
