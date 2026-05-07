#![allow(dead_code)]

use std::{collections::HashMap, sync::{Arc, Mutex, RwLock}};

use crate::traits::{Schema, SchemaInstance};
use crate::{
  Buffer, Expression, Hook, Hooks, Number, PreprocessedState, ProcessedState, SchemaInitializer,
  State, Tag, Variable, VariableInstance, number_from_i64, number_from_str, number_to_f64,
  number_to_u64,
};

use anyhow::{Result, anyhow};
use mlua::{AnyUserData, Function, Lua, UserData, UserDataMethods, Value as LuaValue};

use crate::parser::ParseState;
use crate::parser::Parser;
use crate::{DerivedMessageBuffer, RuntimeContext};

pub struct LuaSchemaInitializer {
  schema: Arc<LuaSchema>,
}

impl LuaSchemaInitializer {
  pub fn new(schema: Arc<LuaSchema>) -> LuaSchemaInitializer {
    LuaSchemaInitializer { schema }
  }
}

impl SchemaInitializer for LuaSchemaInitializer {
  fn init(&self) -> Arc<dyn Schema> {
    self.schema.clone()
  }
}

pub struct DerivedMessageSchemaInitializer {
  schema: Arc<DerivedMessageSchema>,
}

impl DerivedMessageSchemaInitializer {
  pub fn new(schema: Arc<DerivedMessageSchema>) -> DerivedMessageSchemaInitializer {
    DerivedMessageSchemaInitializer { schema }
  }
}

impl SchemaInitializer for DerivedMessageSchemaInitializer {
  fn init(&self) -> Arc<dyn Schema> {
    self.schema.clone()
  }
}

#[derive(Clone, Debug)]
pub struct LuaFieldDefinition {
  relative_tag: String,
  variable: Arc<dyn Variable>,
}

impl LuaFieldDefinition {
  pub fn new(relative_tag: String, variable: Arc<dyn Variable>) -> LuaFieldDefinition {
    LuaFieldDefinition {
      relative_tag,
      variable,
    }
  }

  fn matches(&self, tag: &str) -> bool {
    self.relative_tag == tag || self.variable.is_using_tag(&Tag::get_tag(tag))
  }
}

#[derive(Debug)]
pub struct LuaSchema {
  source: String,
  fields: Arc<Vec<LuaFieldDefinition>>,
}

#[derive(Debug)]
pub struct DerivedMessageSchema {
  source: String,
  tag: Arc<Tag>,
  init_tag: Arc<Tag>,
}

impl LuaSchema {
  pub fn new(source: String, fields: Vec<LuaFieldDefinition>) -> LuaSchema {
    LuaSchema {
      source,
      fields: Arc::new(fields),
    }
  }
}

impl DerivedMessageSchema {
  pub fn new(
    source: String,
    tag: Arc<Tag>,
    init_tag: Arc<Tag>,
  ) -> DerivedMessageSchema {
    DerivedMessageSchema {
      source,
      tag,
      init_tag,
    }
  }
}

impl Schema for LuaSchema {
  fn parse(&self, state: &Arc<RwLock<dyn State>>, _hooks: &Arc<Hooks>) -> Result<()> {
    let lua = Lua::new();
    let state_api = LuaStateApi {
      state: state.clone(),
      hooks: None,
      init_tag: None,
    };
    let fields_api = LuaFieldWriter {
      definitions: self.fields.clone(),
      values: Arc::new(Mutex::new(HashMap::new())),
    };

    lua.globals().set("state", state_api.clone())?;
    lua.globals().set("fields", fields_api.clone())?;
    lua.load(&self.source).exec()?;

    if let Ok(on_message) = lua.globals().get::<_, Function>("on_message") {
      on_message.call::<_, ()>((state_api.clone(), fields_api.clone()))?;
    }

    if let Some(instance) = fields_api.build_schema_instance() {
      state.write().unwrap().add_schema_instance(instance);
    }

    Ok(())
  }

  fn get_instance(&self, state: &Arc<RwLock<dyn State>>) -> Arc<RwLock<dyn SchemaInstance>> {
    LuaSchemaInstance::new(state)
  }
}

impl Schema for DerivedMessageSchema {
  fn parse(&self, state: &Arc<RwLock<dyn State>>, hooks: &Arc<Hooks>) -> Result<()> {
    let lua = Lua::new();
    let state_api = LuaStateApi {
      state: state.clone(),
      hooks: Some(hooks.clone()),
      init_tag: Some(self.init_tag.clone()),
    };
    let buffer_manager = LuaBufferManager {
      family: self.tag.get_name().to_string(),
      runtime_context: state.read().unwrap().get_runtime_context(),
    };

    lua.globals().set("state", state_api.clone())?;
    lua.globals().set("buffer_manager", buffer_manager.clone())?;
    lua.load(&self.source).exec()?;

    match lua.globals().get::<_, Function>("on_message") {
      Ok(on_message) => {
        on_message.call::<_, ()>((state_api.clone(), buffer_manager.clone()))?;
      }
      Err(_) => {}
    }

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

#[derive(Clone)]
struct LuaManualVariableInstance {
  variable: Arc<dyn Variable>,
  value: Number,
}

impl VariableInstance for LuaManualVariableInstance {
  fn get_variable(&self) -> Arc<dyn Variable> {
    self.variable.clone()
  }

  fn get_start(&self) -> u64 {
    0
  }

  fn get_end(&self) -> u64 {
    0
  }

  fn get_length(&self) -> u64 {
    0
  }

  fn get_raw_value(&self) -> Option<Number> {
    Some(self.value.clone())
  }

  fn get_value(&self) -> Option<Number> {
    self.variable.get_value(self)
  }

  fn get_value_as_string(&self, _format: crate::traits::StringFormat) -> Option<String> {
    self.variable.get_value_as_string(self)
  }
}

struct LuaManualSchemaInstance {
  instances: Vec<Arc<dyn VariableInstance>>,
  variables: Arc<Vec<Arc<dyn Variable>>>,
}

impl LuaManualSchemaInstance {
  fn new(instances: Vec<Arc<dyn VariableInstance>>) -> LuaManualSchemaInstance {
    let variables = Arc::new(
      instances
        .iter()
        .map(|instance| instance.get_variable())
        .collect::<Vec<_>>(),
    );

    LuaManualSchemaInstance { instances, variables }
  }
}

impl SchemaInstance for LuaManualSchemaInstance {
  fn get_start(&self) -> u64 {
    0
  }

  fn get_end(&self) -> u64 {
    0
  }

  fn get_length(&self) -> u64 {
    0
  }

  fn get_variable_instance(&self, tag: &Arc<Tag>) -> Option<Arc<dyn VariableInstance>> {
    self
      .instances
      .iter()
      .rev()
      .find(|instance| instance.get_variable().is_using_tag(tag))
      .cloned()
  }

  fn get_variable_instances(&self) -> Vec<Arc<dyn VariableInstance>> {
    self.instances.clone()
  }

  fn get_variables(&self) -> Arc<Vec<Arc<dyn Variable>>> {
    self.variables.clone()
  }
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

  fn get_state_values(&self) -> HashMap<Arc<Tag>, Number> {
    self.state.read().unwrap().get_state_values()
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

  fn get_runtime_context(&self) -> Option<Arc<dyn RuntimeContext>> {
    self.state.read().unwrap().get_runtime_context()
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

  fn clean_state(&mut self) {
    self.state.write().unwrap().clean_state()
  }
}

#[derive(Clone)]
struct LuaStateApi {
  state: Arc<RwLock<dyn State>>,
  hooks: Option<Arc<Hooks>>,
  init_tag: Option<Arc<Tag>>,
}

#[derive(Clone)]
struct LuaFieldWriter {
  definitions: Arc<Vec<LuaFieldDefinition>>,
  values: Arc<Mutex<HashMap<String, Number>>>,
}

impl LuaFieldWriter {
  fn resolve_definition(&self, tag: &str) -> Option<LuaFieldDefinition> {
    self
      .definitions
      .iter()
      .find(|definition| definition.matches(tag))
      .cloned()
  }

  fn build_schema_instance(&self) -> Option<Arc<RwLock<dyn SchemaInstance>>> {
    let values = self.values.lock().unwrap();
    let instances = self
      .definitions
      .iter()
      .filter_map(|definition| {
        values.get(&definition.relative_tag).map(|value| {
          Arc::new(LuaManualVariableInstance {
            variable: definition.variable.clone(),
            value: value.clone(),
          }) as Arc<dyn VariableInstance>
        })
      })
      .collect::<Vec<_>>();

    if instances.is_empty() {
      None
    } else {
      Some(Arc::new(RwLock::new(LuaManualSchemaInstance::new(instances))))
    }
  }
}

impl UserData for LuaStateApi {
  fn add_methods<'lua, M: UserDataMethods<'lua, Self>>(methods: &mut M) {
    methods.add_method("get", |lua, this, tag: String| {
      let value = this
        .state
        .read()
        .unwrap()
        .get_variable_instance(&Tag::get_tag(&tag))
        .and_then(|instance| instance.get_value())
        .or_else(|| this.state.read().unwrap().get_state_value(&Tag::get_tag(&tag)));

      match value {
        Some(value) => {
          if let Some(integer) = number_to_u64(&value) {
            Ok(LuaValue::Integer(integer as i64))
          } else if let Some(float) = number_to_f64(&value) {
            Ok(LuaValue::Number(float))
          } else {
            Ok(LuaValue::String(lua.create_string(value.to_string())?))
          }
        }
        None => Ok(LuaValue::Nil),
      }
    });

    methods.add_method("get_payload", |lua, this, tag: String| {
      let payload = this
        .state
        .read()
        .unwrap()
        .get_variable_instance(&Tag::get_tag(&tag))
        .and_then(|instance| {
          this
            .state
            .read()
            .unwrap()
            .get_buffer()
            .get_bytes_range(instance.get_start(), instance.get_end())
        })
        .ok_or_else(|| mlua::Error::external(anyhow!("payload not found for tag {tag}")))?;

      Ok(lua.create_string(payload)?)
    });

    methods.add_method_mut("set", |_lua, this, (tag, value): (String, LuaValue)| {
      let number = match value {
        LuaValue::Integer(integer) => number_from_i64(integer),
        LuaValue::Number(number) => number_from_str(number.to_string().as_str())
          .ok_or_else(|| mlua::Error::external(anyhow!("invalid numeric value")))?,
        LuaValue::String(string) => number_from_str(string.to_str()?.as_ref())
          .ok_or_else(|| mlua::Error::external(anyhow!("invalid numeric string")))?,
        _ => {
          return Err(mlua::Error::external(anyhow!(
            "unsupported state value type"
          )));
        }
      };

      this
        .state
        .write()
        .unwrap()
        .set_state_value(&Tag::get_tag(&tag), number);
      Ok(())
    });

    methods.add_method("parse_buffer", |_lua, this, buffer: AnyUserData| {
      let buffer = buffer.borrow::<LuaDerivedMessageBuffer>()?;
      let hooks = this
        .hooks
        .clone()
        .ok_or_else(|| mlua::Error::external(anyhow!("parse_buffer is only available in derived messages")))?;
      let init_tag = this
        .init_tag
        .clone()
        .ok_or_else(|| mlua::Error::external(anyhow!("no init tag available for parse_buffer")))?;

      parse_derived_buffer(
        this.state.clone(),
        hooks,
        init_tag,
        Arc::new(Buffer::new(Arc::new(buffer.buffer.get_bytes()))),
      )
      .map_err(mlua::Error::external)?;

      Ok(())
    });
  }
}

impl UserData for LuaFieldWriter {
  fn add_methods<'lua, M: UserDataMethods<'lua, Self>>(methods: &mut M) {
    methods.add_method_mut("set", |_lua, this, (tag, value): (String, LuaValue)| {
      let definition = this.resolve_definition(&tag).ok_or_else(|| {
        mlua::Error::external(anyhow!("unknown lua field tag {tag}"))
      })?;

      let number = match value {
        LuaValue::Integer(integer) => number_from_i64(integer),
        LuaValue::Number(number) => number_from_str(number.to_string().as_str())
          .ok_or_else(|| mlua::Error::external(anyhow!("invalid numeric value")))?,
        LuaValue::String(string) => number_from_str(string.to_str()?.as_ref())
          .ok_or_else(|| mlua::Error::external(anyhow!("invalid numeric string")))?,
        _ => {
          return Err(mlua::Error::external(anyhow!(
            "unsupported lua field value type"
          )));
        }
      };

      this
        .values
        .lock()
        .unwrap()
        .insert(definition.relative_tag, number);
      Ok(())
    });
  }
}

#[derive(Clone)]
struct LuaBufferManager {
  family: String,
  runtime_context: Option<Arc<dyn RuntimeContext>>,
}

impl UserData for LuaBufferManager {
  fn add_methods<'lua, M: UserDataMethods<'lua, Self>>(methods: &mut M) {
    methods.add_method("get_buffer", |_lua, this, components: mlua::MultiValue| {
      let runtime_context = this.runtime_context.clone().ok_or_else(|| {
        mlua::Error::external(anyhow!("no runtime context available for derived buffers"))
      })?;

      let numeric_components = components
        .into_iter()
        .map(|value| match value {
          LuaValue::Integer(integer) => Ok(integer as u64),
          LuaValue::Number(number) => Ok(number as u64),
          _ => Err(mlua::Error::external(anyhow!(
            "buffer keys must be numeric"
          ))),
        })
        .collect::<Result<Vec<_>, _>>()?;

      let buffer = runtime_context.get_derived_buffer(&this.family, &numeric_components);
      Ok(LuaDerivedMessageBuffer { buffer })
    });
  }
}

#[derive(Clone)]
struct LuaDerivedMessageBuffer {
  buffer: Arc<dyn DerivedMessageBuffer>,
}

impl UserData for LuaDerivedMessageBuffer {
  fn add_methods<'lua, M: UserDataMethods<'lua, Self>>(methods: &mut M) {
    methods.add_method_mut("set_expected_length", |_lua, this, expected_length: u64| {
      this.buffer.set_expected_length(expected_length as usize);
      Ok(())
    });

    methods.add_method_mut("append", |_lua, this, bytes: mlua::String| {
      this.buffer.append_bytes(bytes.as_bytes());
      Ok(())
    });

    methods.add_method_mut("set_buffer", |_lua, this, bytes: mlua::String| {
      this.buffer.set_buffer(bytes.as_bytes().to_vec());
      Ok(())
    });

    methods.add_method_mut("clear", |_lua, this, ()| {
      this.buffer.clear();
      Ok(())
    });

    methods.add_method("is_complete", |_lua, this, ()| Ok(this.buffer.is_complete()));
    methods.add_method("get_expected_length", |_lua, this, ()| {
      Ok(this.buffer.get_expected_length().map(|length| length as u64))
    });
    methods.add_method("len", |_lua, this, ()| Ok(this.buffer.get_length() as u64));
    methods.add_method("length", |_lua, this, ()| Ok(this.buffer.get_length() as u64));
  }
}

fn parse_derived_buffer(
  state: Arc<RwLock<dyn State>>,
  hooks: Arc<Hooks>,
  init_tag: Arc<Tag>,
  buffer: Arc<Buffer>,
) -> Result<()> {
  let child_state = ParseState::initialize_with_runtime(
    buffer,
    hooks.clone(),
    state.read().unwrap().get_runtime_context(),
  );

  {
    let parent_state = state.read().unwrap();
    let mut child_state_write = child_state.write().unwrap();

    for (tag, value) in parent_state.get_state_values() {
      child_state_write.set_state_value(&tag, value);
    }
  }

  if let Some(parsed_message) = Parser::parse_state_with_hooks(child_state, &init_tag, &hooks)
    && let Some(runtime_context) = state.read().unwrap().get_runtime_context()
  {
    runtime_context.add_completed_message(parsed_message);
  }

  Ok(())
}

impl ProcessedState for LuaSchemaInstance {
  fn get_buffer(&self) -> Arc<Buffer> {
    self.state.read().unwrap().get_buffer()
  }

  fn get_schema_instances(&self) -> Vec<Arc<RwLock<dyn SchemaInstance>>> {
    PreprocessedState::get_schema_instances(&*self.state.read().unwrap())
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
      if let Ok(inst) = inst.read()
        && let Some(inst) = inst.get_variable_instance(tag)
        && inst.get_start() >= bit_start
        && inst.get_end() <= bit_end
      {
        return Some(inst);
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
      .filter(|inst| match inst.read() {
        Ok(inst) => inst.get_start() >= bit_start && inst.get_end() <= bit_end,
        _ => false,
      })
      .flat_map(|inst| {
        inst
          .read()
          .map(|x| x.get_variable_instances())
          .unwrap_or_default()
      })
      .collect()
  }
}
