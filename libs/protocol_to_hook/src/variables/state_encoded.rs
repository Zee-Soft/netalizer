use binary_parser::{
  Endianess, Expression, Number, State, StringFormat, Tag, Variable, VariableInstance,
};
use std::sync::{Arc, RwLock};

#[derive(Debug)]
pub struct StateEncoded {
  pub aliases: std::sync::Arc<Vec<std::sync::Arc<Tag>>>,
  pub tag: std::sync::Arc<Tag>,
  pub endianess: Endianess,

  pub start: std::sync::Arc<Expression>,
  pub length: std::sync::Arc<Expression>,

  pub states: std::collections::HashMap<u64, String>,
}

impl StateEncoded {
  pub fn new(
    aliases: std::sync::Arc<Vec<std::sync::Arc<Tag>>>,
    tag: std::sync::Arc<Tag>,
    endianess: Endianess,
    start: std::sync::Arc<Expression>,
    length: std::sync::Arc<Expression>,
    states: std::collections::HashMap<u64, String>,
  ) -> StateEncoded {
    StateEncoded {
      aliases,
      tag,
      endianess,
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

  fn get_tags(&self) -> std::sync::Arc<Vec<std::sync::Arc<Tag>>> {
    self.aliases.clone()
  }

  fn get_start(&self) -> std::sync::Arc<Expression> {
    self.start.clone()
  }

  fn get_length(&self) -> std::sync::Arc<Expression> {
    self.length.clone()
  }

  fn get_endianess(&self) -> Endianess {
    self.endianess
  }

  fn get_instance(
    self: std::sync::Arc<Self>,
    start: u64,
    state: std::sync::Arc<std::sync::RwLock<dyn binary_parser::State>>,
  ) -> std::sync::Arc<dyn VariableInstance> {
    std::sync::Arc::new(StateEncodedInstance::new(state, start, self))
  }
  // fn get_value(&self, inst: &dyn VariableInstance) -> Option<f64> {
  //   inst.get_raw_value().map(|f| f as f64)
  // }

  // fn get_value_as_string(&self, inst: &dyn VariableInstance) -> Option<String> {
  //   let val = inst.get_raw_value()?;
  //   Some(
  //     self
  //       .states
  //       .get(&(val as u64))
  //       .unwrap_or(&val.to_string())
  //       .clone(),
  //   )
  // }
}

#[derive(Debug)]
pub struct StateEncodedInstance {
  location: u64,
  state: Arc<RwLock<dyn State>>,
  variable: Arc<StateEncoded>,
}

impl StateEncodedInstance {
  pub fn new(
    state: Arc<RwLock<dyn State>>,
    location: u64,
    variable: Arc<StateEncoded>,
  ) -> StateEncodedInstance {
    StateEncodedInstance {
      state,
      location,
      variable,
    }
  }
}

impl VariableInstance for StateEncodedInstance {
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
    self.get_raw_value().map(|f| f as f64)
  }

  fn get_value_as_string(&self, _format: StringFormat) -> Option<String> {
    let val = self.get_raw_value()?;
    Some(
      self
        .variable
        .states
        .get(&(val as u64))
        .unwrap_or(&val.to_string())
        .clone(),
    )
  }
}
