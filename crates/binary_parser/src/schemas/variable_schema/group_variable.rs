use std::sync::{Arc, RwLock};
use std::vec;

use crate::buffer::Buffer;
use crate::{Number, number_to_u64};
use crate::tags::Tag;
use crate::traits::{SchemaInstance, State, StringFormat};
use crate::{Variable, VariableInstance, VariableType};

#[derive(Clone)]
pub struct GroupVariableInstance {
  buffer: Arc<Buffer>,
  start_location: u64,
  end_location: Option<u64>,
  schema: Arc<dyn Variable>,
}

impl GroupVariableInstance {
  pub fn new(state: &Arc<RwLock<dyn State>>, schema: &Arc<dyn Variable>) -> GroupVariableInstance {
    let read_state = state.read().unwrap();
    let start_location = read_state.get_buffer_position()
      + read_state.solve(&schema.get_start()).and_then(|value| number_to_u64(&value)).unwrap_or(0);
    let buffer = read_state.get_buffer();
    GroupVariableInstance {
      buffer,
      start_location,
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
    self.end_location.map_or(0, |v| v - self.start_location)
  }

  fn get_raw_value(&self) -> Option<Number> {
    self
      .end_location
      .and_then(|v| self.buffer.get_value_range(self.start_location, v, true))
  }

  fn get_value(&self) -> Option<Number> {
    self.get_raw_value()
  }

  fn get_value_as_string(&self, _format: StringFormat) -> Option<String> {
    self.get_value().map(|v| v.to_string())
  }
}

pub struct GroupVariableSchema {
  group: Arc<RwLock<GroupVariableInstance>>,
  variables: Arc<Vec<Arc<dyn Variable>>>,
}

impl GroupVariableSchema {
  pub fn new(state: &Arc<RwLock<dyn State>>, schema: &Arc<dyn Variable>) -> GroupVariableSchema {
    let group = Arc::new(RwLock::new(GroupVariableInstance::new(state, schema)));
    GroupVariableSchema {
      group: group.clone(),
      variables: Arc::new(vec![schema.clone()]),
    }
  }

  pub fn set_end_location(&mut self, end_location: u64) {
    self.group.write().unwrap().set_end_location(end_location)
  }

  pub fn get_variable_value(&self, tag_type: &VariableType) -> Option<Number> {
    self.group.read().unwrap().get_variable_value(tag_type)
  }
}

impl SchemaInstance for GroupVariableSchema {
  fn get_start(&self) -> u64 {
    self.group.read().unwrap().get_start()
  }

  fn get_end(&self) -> u64 {
    self.group.read().unwrap().get_end()
  }

  fn get_length(&self) -> u64 {
    self.group.read().unwrap().get_length()
  }

  fn get_variable_instance(&self, tag: &Arc<Tag>) -> Option<Arc<dyn VariableInstance>> {
    if self.group.read().unwrap().get_variable().is_using_tag(tag) {
      Some(Arc::new(self.group.read().unwrap().clone()))
    } else {
      None
    }
  }

  fn get_variable_instances(&self) -> Vec<Arc<dyn VariableInstance>> {
    vec![Arc::new(self.group.read().unwrap().clone())]
  }

  fn get_variables(&self) -> Arc<Vec<Arc<dyn Variable>>> {
    self.variables.clone()
  }
}
