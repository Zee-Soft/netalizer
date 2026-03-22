use crate::tags::Tag;
use crate::Expression;

use std::sync::{Arc, RwLock};

use crate::expression::Number;

use crate::traits::State;
use crate::traits::{Endianess, StringFormat, Variable, VariableInstance};

#[derive(Debug)]
pub struct RawVariable {
  tags: Arc<Vec<Arc<Tag>>>,

  endianess: Endianess,

  start: Arc<Expression>,
  length: Arc<Expression>,
}

impl RawVariable {
  pub fn new(
    tags: Arc<Vec<Arc<Tag>>>,
    endianess: Endianess,
    start: Arc<Expression>,
    length: Arc<Expression>,
  ) -> RawVariable {
    RawVariable {
      tags,
      endianess,
      start,
      length,
    }
  }
}

impl Variable for RawVariable {
  fn is_using_tag(&self, tag: &Arc<Tag>) -> bool {
    self.tags.contains(tag)
  }

  fn get_tags(&self) -> Arc<Vec<Arc<Tag>>> {
    self.tags.clone()
  }

  fn get_endianess(&self) -> Endianess {
    self.endianess
  }

  fn get_start(&self) -> Arc<Expression> {
    self.start.clone()
  }

  fn get_length(&self) -> Arc<Expression> {
    self.length.clone()
  }

  fn get_instance(
    self: Arc<Self>,
    start: u64,
    state: Arc<std::sync::RwLock<dyn crate::State>>,
  ) -> Arc<dyn VariableInstance> {
    Arc::new(RawVariableInstance::new(state, start, self))
  }
}

#[derive(Debug)]
pub struct RawVariableInstance {
  location: u64,
  state: Arc<RwLock<dyn State>>,
  variable: Arc<dyn Variable>,
}

impl RawVariableInstance {
  pub fn new(
    state: Arc<RwLock<dyn State>>,
    location: u64,
    variable: Arc<dyn Variable>,
  ) -> RawVariableInstance {
    RawVariableInstance {
      state,
      location,
      variable,
    }
  }
}

impl VariableInstance for RawVariableInstance {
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
    let state = self.state.read().unwrap();
    let length = state
      .solve(&self.variable.as_ref().get_length())
      .unwrap_or(0.0) as u64;
    state.get_value_range(
      self.location,
      self.location + length,
      self.variable.as_ref().get_endianess() == Endianess::BigEndian,
    )
  }

  fn get_value(&self) -> Option<Number> {
    self.get_raw_value().map(|f| f as f64)
  }

  fn get_value_as_string(&self, _format: StringFormat) -> Option<String> {
    Some(self.get_value()?.to_string())
  }
}
