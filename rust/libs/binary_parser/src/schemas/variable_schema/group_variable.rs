use std::sync::{Arc, RwLock};
use std::vec;

use crate::tags::Tag;
use crate::traits::{SchemaInstance, State, StringFormat};
use crate::{Variable, VariableInstance};

#[derive(Clone)]
pub struct GroupVariableInstance {
  state: Arc<RwLock<dyn State>>,
  start_location: u64,
  end_location: Option<u64>,
  schema: Arc<dyn Variable>,
}

impl GroupVariableInstance {
  pub fn new(state: &Arc<RwLock<dyn State>>, schema: &Arc<dyn Variable>) -> GroupVariableInstance {
    let read_state = state.read().unwrap();
    let start_location = read_state.get_buffer_position()
      + read_state.solve(&schema.get_start()).unwrap_or(0.0) as u64;
    GroupVariableInstance {
      state: state.clone(),
      start_location: start_location,
      end_location: None,
      schema: schema.clone(),
    }
  }

  pub fn set_end_location(&mut self, end_location: u64) {
    self.end_location = Some(end_location)
  }
}

impl VariableInstance for GroupVariableInstance {
  fn get_variable(&self) -> Arc<dyn Variable> {
    self.schema.clone()
  }

  fn get_start(&self) -> u64 {
    self.start_location
  }

  fn get_end(&self) -> u64 {
    self.start_location + VariableInstance::get_length(self)
  }

  fn get_length(&self) -> u64 {
    self.end_location.map_or_else(
      || self.state.read().unwrap().get_buffer_position() - self.start_location,
      |v| v - self.start_location,
    )
  }

  fn get_raw_value(&self) -> Option<u64> {
    self
      .end_location
      .map_or_else(|| None, |v| Some(v - self.start_location))
  }

  fn get_value(&self) -> Option<f64> {
    self.get_raw_value().map(|v| v as f64)
  }

  fn get_value_as_string(&self, _format: StringFormat) -> Option<String> {
    self.get_value().map(|v| v.to_string())
  }

  fn get_child(&self, tag: &Arc<Tag>) -> Option<Arc<dyn VariableInstance>> {
    let start = VariableInstance::get_start(self);
    let end = VariableInstance::get_end(self);

    if start == end {
      None
    } else {
      self
        .state
        .read()
        .unwrap()
        .get_variable_instance_within_range(tag, start, end)
    }
  }

  fn get_children(&self) -> Vec<Arc<dyn VariableInstance>> {
    let start = VariableInstance::get_start(self);
    let end = VariableInstance::get_end(self);

    if start == end {
      vec![]
    } else {
      self
        .state
        .read()
        .unwrap()
        .get_variable_instances_within_range(start, end)
    }
  }
}

impl SchemaInstance for GroupVariableInstance {
  fn get_start(&self) -> u64 {
    VariableInstance::get_start(self)
  }

  fn get_end(&self) -> u64 {
    VariableInstance::get_end(self)
  }

  fn get_length(&self) -> u64 {
    VariableInstance::get_length(self)
  }

  fn get_variable_instance(&self, tag: &Arc<Tag>) -> Option<Arc<dyn VariableInstance>> {
    VariableInstance::get_child(self, tag)
  }

  fn get_variable_instances(&self) -> Vec<Arc<dyn VariableInstance>> {
    VariableInstance::get_children(self)
  }

  fn get_variables(&self) -> Arc<Vec<Arc<dyn Variable>>> {
    Arc::new(vec![self.schema.clone()])
  }
}
