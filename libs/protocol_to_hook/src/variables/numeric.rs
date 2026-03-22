use binary_parser::{
  Endianess, Expression, Number, State, StringFormat, Tag, Variable, VariableInstance,
};
use std::sync::{Arc, RwLock};

#[derive(Debug)]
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

  fn get_instance(
    self: std::sync::Arc<Self>,
    start: u64,
    state: Arc<RwLock<dyn State>>,
  ) -> Arc<dyn VariableInstance> {
    Arc::new(NumericInstance::new(state, start, self))
  }
}

#[derive(Debug)]
pub struct NumericInstance {
  location: u64,
  state: Arc<RwLock<dyn State>>,
  variable: Arc<Numeric>,
}

impl NumericInstance {
  pub fn new(
    state: Arc<RwLock<dyn State>>,
    location: u64,
    variable: Arc<Numeric>,
  ) -> NumericInstance {
    NumericInstance {
      state,
      location,
      variable,
    }
  }
}

impl VariableInstance for NumericInstance {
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
    self
      .get_raw_value()
      .map(|f| f as f64 * self.variable.multiplayer + self.variable.offset)
  }

  fn get_value_as_string(&self, _format: StringFormat) -> Option<String> {
    Some(self.get_value()?.to_string())
  }
}
