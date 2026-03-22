use std::sync::{Arc, Mutex, RwLock};

use binary_parser::{
  Endianess, Expression, Number, State, StringFormat, Tag, Variable, VariableInstance,
};

use crate::traits::EditableVariable;

#[derive(Debug, Clone)]
pub struct RawEditableVariable {
  tags: Arc<Vec<Arc<Tag>>>,

  endianess: Endianess,

  start: Arc<Mutex<Expression>>,
  length: Arc<Expression>,
}

impl RawEditableVariable {
  pub fn new(
    aliases: Arc<Vec<Arc<Tag>>>,
    tag: Arc<Tag>,
    endianess: Endianess,
    start: Arc<Expression>,
    length: Arc<Expression>,
  ) -> RawEditableVariable {
    let mut tags = (*aliases).clone();
    tags.push(tag.clone());
    RawEditableVariable {
      tags: Arc::new(tags),
      endianess,
      start: Arc::new(Mutex::new(start.as_ref().clone())),
      length,
    }
  }
}

impl EditableVariable for RawEditableVariable {
  fn get_length(&self) -> Arc<Expression> {
    self.length.clone()
  }

  fn as_arc_variable(self: Arc<Self>, add_to_start: Expression) -> Arc<dyn Variable> {
    Arc::new(RawVariable::new(
      self.tags.clone(),
      self.endianess,
      Arc::new(self.start.lock().unwrap().clone().add(&add_to_start)),
      self.length.clone(),
    ))
  }
}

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
    state: Arc<std::sync::RwLock<dyn binary_parser::State>>,
  ) -> Arc<dyn VariableInstance> {
    Arc::new(RawVariableInstance::new(state, start, self))
  }
}

#[derive(Debug)]
pub struct RawVariableInstance {
  location: u64,
  state: Arc<RwLock<dyn State>>,
  variable: Arc<RawVariable>,
}

impl RawVariableInstance {
  pub fn new(
    state: Arc<RwLock<dyn State>>,
    location: u64,
    variable: Arc<RawVariable>,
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
    Some(self.get_value()?.to_string())
  }
}
