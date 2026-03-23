use std::sync::{Arc, RwLock};

use crate::traits::{Schema, SchemaInstance};
use crate::{
  Buffer, Expression, Hook, Hooks, Number, PreprocessedState, ProcessedState, SchemaInitializer,
  State, Tag, Variable, VariableInstance,
};

use anyhow::Result;

pub struct LuaSchemaInitializer {}

impl SchemaInitializer for LuaSchemaInitializer {
  fn init(&self) -> Arc<dyn Schema> {
    Arc::new(LuaSchema::new())
  }
}

#[derive(Debug)]
pub struct LuaSchema {}

impl LuaSchema {
  pub fn new() -> LuaSchema {
    LuaSchema {}
  }
}

impl Schema for LuaSchema {
  fn parse(&self, state: &Arc<RwLock<dyn State>>, hooks: &Arc<RwLock<Hooks>>) -> Result<()> {
    Ok(())
  }

  fn get_instance(&self, state: &Arc<RwLock<dyn State>>) -> Arc<RwLock<dyn SchemaInstance>> {
    LuaSchemaInstance::new(state)
  }
}

struct LuaSchemaInstance {
  instances: Vec<Arc<RwLock<dyn SchemaInstance>>>,
  state: Arc<RwLock<dyn State>>,
}

impl LuaSchemaInstance {
  fn new(state: &Arc<RwLock<dyn State>>) -> Arc<RwLock<LuaSchemaInstance>> {
    Arc::new(RwLock::new(LuaSchemaInstance {
      instances: vec![],
      state: state.clone(),
    }))
  }
}

impl SchemaInstance for LuaSchemaInstance {
  fn get_start(&self) -> u64 {
    0
  }

  fn get_end(&self) -> u64 {
    0
  }

  fn get_length(&self) -> u64 {
    0
  }

  fn get_variable_instance(&self, _tag: &Arc<Tag>) -> Option<Arc<dyn VariableInstance>> {
    None
  }

  fn get_variable_instances(&self) -> Vec<Arc<dyn VariableInstance>> {
    vec![]
  }

  fn get_variables(&self) -> Arc<Vec<Arc<dyn Variable>>> {
    Arc::new(vec![])
  }
}

impl PreprocessedState for LuaSchemaInstance {
  fn get_state_value(&self, tag: &std::sync::Arc<Tag>) -> Option<Number> {
    self.state.read().unwrap().get_state_value(tag)
  }

  fn set_state_value(&mut self, tag: &std::sync::Arc<Tag>, value: Number) {
    self.state.write().unwrap().set_state_value(tag, value)
  }

  fn add_schema_instance(&mut self, inst: Arc<RwLock<dyn SchemaInstance>>) {
    self.instances.push(inst)
  }

  fn get_schema_instances(&self) -> Vec<Arc<RwLock<dyn SchemaInstance>>> {
    self.instances.clone()
  }
}

impl State for LuaSchemaInstance {
  fn solve(&self, expression: &Arc<Expression>) -> Option<Number> {
    self.state.read().unwrap().solve(expression)
  }

  fn get_buffer_position(&self) -> u64 {
    self.state.read().unwrap().get_buffer_position()
  }

  fn get_hook(&self, tag: &Arc<Tag>) -> Option<Arc<Hook>> {
    self.state.read().unwrap().get_hook(tag)
  }

  fn get_hooks(&self) -> Arc<RwLock<Hooks>> {
    self.state.read().unwrap().get_hooks()
  }

  fn set_buffer_position(&mut self, increment: u64) {
    self.state.write().unwrap().set_buffer_position(increment)
  }

  fn increment_buffer_position(&mut self, increment: u64) {
    self
      .state
      .write()
      .unwrap()
      .increment_buffer_position(increment)
  }

  fn decrement_buffer_position(&mut self, decrement: u64) {
    self
      .state
      .write()
      .unwrap()
      .decrement_buffer_position(decrement)
  }

  fn get_schema_instances_within_range(
    &self,
    bit_start: u64,
    bit_end: u64,
  ) -> Vec<Arc<RwLock<dyn SchemaInstance>>> {
    self
      .instances
      .iter()
      .filter(|inst| {
        let inst = inst.read().unwrap();
        inst.get_start() >= bit_start && inst.get_end() <= bit_end
      })
      .cloned()
      .collect()
  }

  fn clean_state(&mut self) {
    self.state.write().unwrap().clean_state()
  }
}

impl ProcessedState for LuaSchemaInstance {
  fn get_buffer(&self) -> Arc<Buffer> {
    self.state.read().unwrap().get_buffer()
  }

  fn get_value_range(&self, bit_start: u64, bit_end: u64, big_endian: bool) -> Option<Number> {
    self
      .state
      .read()
      .unwrap()
      .get_value_range(bit_start, bit_end, big_endian)
  }

  fn get_variable_instance(&self, tag: &std::sync::Arc<Tag>) -> Option<Arc<dyn VariableInstance>> {
    SchemaInstance::get_variable_instance(self, tag)
  }

  fn get_variable_instance_within_range(
    &self,
    tag: &std::sync::Arc<Tag>,
    bit_start: u64,
    bit_end: u64,
  ) -> Option<Arc<dyn VariableInstance>> {
    self.instances.iter().rev().find_map(|inst| {
      if let Ok(inst) = inst.read() {
        if let Some(inst) = inst.get_variable_instance(tag) {
          if inst.get_start() >= bit_start && inst.get_end() <= bit_end {
            return Some(inst);
          }
        }
      }
      None
    })
  }

  fn get_variable_instances(&self) -> Vec<Arc<dyn VariableInstance>> {
    self.state.read().unwrap().get_variable_instances()
  }

  fn get_variable_instances_within_range(
    &self,
    bit_start: u64,
    bit_end: u64,
  ) -> Vec<Arc<dyn VariableInstance>> {
    self
      .instances
      .iter()
      .filter(|inst| {
        match inst.read() { Ok(inst) => {
          inst.get_start() >= bit_start && inst.get_end() <= bit_end
        } _ => {
          false
        }}
      })
      .flat_map(|inst| {
        inst
          .read()
          .and_then(|x| Ok(x.get_variable_instances()))
          .unwrap_or_default()
      })
      .collect()
  }
}
