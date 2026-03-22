use mlua::{FromLua, Lua, UserData, UserDataMethods, Value};
use std::sync::{Arc, Mutex, RwLock};

use crate::traits::{Schema, SchemaInstance};
use crate::{
  Buffer, Expression, Hooks, Number, PreprocessedState, ProcessedState, State, Tag, Variable,
  VariableInstance,
};

use anyhow::Result;

#[derive(Debug)]
pub struct LuaSchema {
  lua: Arc<Mutex<Lua>>,
}

impl LuaSchema {
  pub fn new(script: &str) -> Result<LuaSchema> {
    let lua = Lua::new();
    lua.load(script).exec()?;
    Ok(LuaSchema {
      lua: Arc::new(Mutex::new(lua)),
    })
  }
}

struct StateData(Arc<RwLock<dyn State>>);

struct HooksData(Arc<RwLock<Hooks>>);

impl UserData for Expression {}

impl UserData for StateData {
  fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
    methods.add_method("solve", |_, req, (a): (Arc<Expression>)| {
      Ok(req.0.read().unwrap().solve(&&a))
    });
    methods.add_method("get_buffer_position", |_, req, ()| {
      Ok((req.0).read().unwrap().get_buffer_position())
    });
    methods.add_method("set_buffer_position", |_, req, (val)| {
      Ok((req.0).write().unwrap().set_buffer_position(val))
    });
  }

}

impl UserData for HooksData {}

impl Schema for LuaSchema {
  fn parse(&self, state: &Arc<RwLock<dyn State>>, hooks: &Arc<RwLock<Hooks>>) -> Result<()> {
    let lua = self.lua.lock().unwrap();
    let globals = lua.globals();
    let parce = globals.get::<mlua::Function>("parse")?;

    let state_data = StateData(state.clone());
    let hooks_data = HooksData(hooks.clone());
    parce.call((state_data, hooks_data))?;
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
  fn new(state: &Arc<RwLock<dyn State>>) -> Arc<RwLock<dyn SchemaInstance>> {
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
        if let Ok(inst) = inst.read() {
          inst.get_start() >= bit_start && inst.get_end() <= bit_end
        } else {
          false
        }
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
