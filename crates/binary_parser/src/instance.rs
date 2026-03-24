use std::sync::Arc;

use crate::buffer::Buffer;
use crate::expression::Number;

use crate::traits::{Endianess, StringFormat, Variable, VariableInstance};

pub struct Instance {
  location: u64,
  length: u64,
  buffer: Arc<Buffer>,
  variable: Arc<dyn Variable>,
}

impl Instance {
  pub fn new(
    buffer: Arc<Buffer>,
    location: u64,
    length: u64,
    variable: Arc<dyn Variable>,
  ) -> Instance {
    Instance {
      buffer,
      location,
      length,
      variable,
    }
  }
}

impl VariableInstance for Instance {
  fn get_variable(&self) -> Arc<dyn Variable> {
    self.variable.clone()
  }

  fn get_start(&self) -> u64 {
    self.location
  }

  fn get_end(&self) -> u64 {
    self.location + self.length
  }

  fn get_length(&self) -> u64 {
    self.length
  }

  fn get_raw_value(&self) -> Option<Number> {
    self.buffer.get_value_range(
      self.location,
      self.location + self.length,
      self.variable.get_endianess() == Endianess::BigEndian,
    )
  }

  fn get_value(&self) -> Option<Number> {
    self.variable.get_value(self)
  }

  fn get_value_as_string(&self, _format: StringFormat) -> Option<String> {
    self.variable.get_value_as_string(self)
  }
}
