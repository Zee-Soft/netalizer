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

#[cfg(test)]
mod tests {
  use super::*;
  use crate::expression::Token;
  use crate::parser::ParseState;
  use crate::schemas::statics_schema::StaticSchemaBuilder;
  use crate::variable::RawVariable;
  use crate::Endianess;

  /// Helper: create a real State backed by a buffer with the given bytes.
  fn make_state(data: Vec<u8>) -> Arc<RwLock<dyn State>> {
    let hooks = Arc::new(RwLock::new(Hooks::new()));
    let buffer = Arc::new(Buffer::new(Arc::new(data)));
    ParseState::new(buffer, hooks)
  }

  /// Helper: create a real State + Hooks pair.
  fn make_state_and_hooks(data: Vec<u8>) -> (Arc<RwLock<dyn State>>, Arc<RwLock<Hooks>>) {
    let hooks = Arc::new(RwLock::new(Hooks::new()));
    let buffer = Arc::new(Buffer::new(Arc::new(data)));
    let state = ParseState::new(buffer, hooks.clone());
    (state, hooks)
  }

  // ─────────────────────────────────────────────
  // LuaSchema construction
  // ─────────────────────────────────────────────

  #[test]
  fn new_with_valid_script() {
    let schema = LuaSchema::new("function parse(state, hooks) end");
    assert!(schema.is_ok());
  }

  #[test]
  fn new_with_empty_script() {
    let schema = LuaSchema::new("");
    assert!(schema.is_ok());
  }

  #[test]
  fn new_with_syntax_error() {
    let schema = LuaSchema::new("this is not valid lua @@!!");
    assert!(schema.is_err());
  }

  #[test]
  fn new_with_runtime_error_in_top_level() {
    let schema = LuaSchema::new("error('boom')");
    assert!(schema.is_err());
  }

  #[test]
  fn debug_impl() {
    let schema = LuaSchema::new("").unwrap();
    let debug_str = format!("{:?}", schema);
    assert!(debug_str.contains("LuaSchema"));
  }

  // ─────────────────────────────────────────────
  // Schema::parse — Lua function invocation
  // ─────────────────────────────────────────────

  #[test]
  fn parse_calls_lua_parse_function() {
    // The Lua script sets a global to prove parse() was called
    let schema = LuaSchema::new(
      r#"
      called = false
      function parse(state, hooks)
        called = true
      end
      "#,
    )
    .unwrap();

    let (state, hooks) = make_state_and_hooks(vec![0u8; 8]);
    schema.parse(&state, &hooks).unwrap();

    let lua = schema.lua.lock().unwrap();
    let called: bool = lua.globals().get("called").unwrap();
    assert!(called);
  }

  #[test]
  fn parse_error_when_no_parse_function() {
    let schema = LuaSchema::new("x = 1").unwrap();
    let (state, hooks) = make_state_and_hooks(vec![0u8; 8]);
    let result = schema.parse(&state, &hooks);
    assert!(result.is_err());
  }

  #[test]
  fn parse_error_on_lua_runtime_error() {
    let schema = LuaSchema::new(
      r#"
      function parse(state, hooks)
        error("intentional failure")
      end
      "#,
    )
    .unwrap();

    let (state, hooks) = make_state_and_hooks(vec![0u8; 8]);
    let result = schema.parse(&state, &hooks);
    assert!(result.is_err());
  }

  #[test]
  fn parse_can_read_buffer_position_from_lua() {
    let schema = LuaSchema::new(
      r#"
      captured_pos = -1
      function parse(state, hooks)
        captured_pos = state:get_buffer_position()
      end
      "#,
    )
    .unwrap();

    let (state, hooks) = make_state_and_hooks(vec![0u8; 8]);
    schema.parse(&state, &hooks).unwrap();

    let lua = schema.lua.lock().unwrap();
    let pos: f64 = lua.globals().get("captured_pos").unwrap();
    assert_eq!(pos, 0.0);
  }

  #[test]
  fn parse_can_set_buffer_position_from_lua() {
    let schema = LuaSchema::new(
      r#"
      function parse(state, hooks)
        state:set_buffer_position(42)
      end
      "#,
    )
    .unwrap();

    let (state, hooks) = make_state_and_hooks(vec![0u8; 8]);
    schema.parse(&state, &hooks).unwrap();

    let pos = state.read().unwrap().get_buffer_position();
    assert_eq!(pos, 42);
  }

  #[test]
  fn parse_roundtrip_buffer_position() {
    let schema = LuaSchema::new(
      r#"
      captured = -1
      function parse(state, hooks)
        state:set_buffer_position(100)
        captured = state:get_buffer_position()
      end
      "#,
    )
    .unwrap();

    let (state, hooks) = make_state_and_hooks(vec![0u8; 16]);
    schema.parse(&state, &hooks).unwrap();

    let lua = schema.lua.lock().unwrap();
    let captured: f64 = lua.globals().get("captured").unwrap();
    assert_eq!(captured, 100.0);
  }

  #[test]
  fn parse_multiple_calls_share_lua_state() {
    let schema = LuaSchema::new(
      r#"
      counter = 0
      function parse(state, hooks)
        counter = counter + 1
      end
      "#,
    )
    .unwrap();

    let (state, hooks) = make_state_and_hooks(vec![0u8; 8]);
    schema.parse(&state, &hooks).unwrap();
    schema.parse(&state, &hooks).unwrap();
    schema.parse(&state, &hooks).unwrap();

    let lua = schema.lua.lock().unwrap();
    let counter: i64 = lua.globals().get("counter").unwrap();
    assert_eq!(counter, 3);
  }

  // ─────────────────────────────────────────────
  // Schema::get_instance
  // ─────────────────────────────────────────────

  #[test]
  fn get_instance_returns_valid_schema_instance() {
    let schema = LuaSchema::new("function parse(s,h) end").unwrap();
    let state = make_state(vec![0u8; 4]);
    let instance = schema.get_instance(&state);
    let inst = instance.read().unwrap();
    assert_eq!(inst.get_start(), 0);
    assert_eq!(inst.get_end(), 0);
    assert_eq!(inst.get_length(), 0);
  }

  // ─────────────────────────────────────────────
  // SchemaInstance trait
  // ─────────────────────────────────────────────

  #[test]
  fn schema_instance_get_variable_instance_returns_none() {
    let schema = LuaSchema::new("function parse(s,h) end").unwrap();
    let state = make_state(vec![0u8; 4]);
    let instance = schema.get_instance(&state);
    let inst = instance.read().unwrap();
    let tag = Tag::get_tag("nonexistent");
    assert!(inst.get_variable_instance(&tag).is_none());
  }

  #[test]
  fn schema_instance_get_variable_instances_is_empty() {
    let schema = LuaSchema::new("function parse(s,h) end").unwrap();
    let state = make_state(vec![0u8; 4]);
    let instance = schema.get_instance(&state);
    let inst = instance.read().unwrap();
    assert!(inst.get_variable_instances().is_empty());
  }

  #[test]
  fn schema_instance_get_variables_is_empty() {
    let schema = LuaSchema::new("function parse(s,h) end").unwrap();
    let state = make_state(vec![0u8; 4]);
    let instance = schema.get_instance(&state);
    let inst = instance.read().unwrap();
    assert!(inst.get_variables().is_empty());
  }

  #[test]
  fn schema_instance_has_child_returns_false() {
    let schema = LuaSchema::new("function parse(s,h) end").unwrap();
    let state = make_state(vec![0u8; 4]);
    let instance = schema.get_instance(&state);
    let inst = instance.read().unwrap();
    let tag = Tag::get_tag("any");
    assert!(!inst.has_child(&tag));
  }

  // ─────────────────────────────────────────────
  // PreprocessedState delegation
  // ─────────────────────────────────────────────

  #[test]
  fn preprocessed_state_set_and_get_value() {
    let schema = LuaSchema::new("function parse(s,h) end").unwrap();
    let state = make_state(vec![0u8; 4]);
    let instance = schema.get_instance(&state);

    let tag = Tag::get_tag("my_tag");
    instance.write().unwrap().set_state_value(&tag, 42.0);
    let val = instance.read().unwrap().get_state_value(&tag);
    // Value is delegated to the underlying state
    assert_eq!(val, Some(42.0));
  }

  #[test]
  fn preprocessed_state_get_missing_value() {
    let schema = LuaSchema::new("function parse(s,h) end").unwrap();
    let state = make_state(vec![0u8; 4]);
    let instance = schema.get_instance(&state);

    let tag = Tag::get_tag("missing_tag");
    let val = instance.read().unwrap().get_state_value(&tag);
    assert!(val.is_none());
  }

  #[test]
  fn preprocessed_state_add_and_get_schema_instances() {
    let schema = LuaSchema::new("function parse(s,h) end").unwrap();
    let state = make_state(vec![0u8; 4]);
    let instance = schema.get_instance(&state);

    // Initially empty
    assert!(instance.read().unwrap().get_schema_instances().is_empty());

    // Add a child instance (another LuaSchemaInstance)
    let child = LuaSchemaInstance::new(&state);
    instance.write().unwrap().add_schema_instance(child);

    assert_eq!(instance.read().unwrap().get_schema_instances().len(), 1);
  }

  // ─────────────────────────────────────────────
  // State trait delegation
  // ─────────────────────────────────────────────

  #[test]
  fn state_get_buffer_position_delegates() {
    let schema = LuaSchema::new("function parse(s,h) end").unwrap();
    let state = make_state(vec![0u8; 4]);

    // Set position on the underlying state
    state.write().unwrap().set_buffer_position(10);

    let instance = schema.get_instance(&state);
    let pos = instance.read().unwrap().get_buffer_position();
    assert_eq!(pos, 10);
  }

  #[test]
  fn state_set_buffer_position_delegates() {
    let schema = LuaSchema::new("function parse(s,h) end").unwrap();
    let state = make_state(vec![0u8; 4]);
    let instance = schema.get_instance(&state);

    instance.write().unwrap().set_buffer_position(25);
    let pos = state.read().unwrap().get_buffer_position();
    assert_eq!(pos, 25);
  }

  #[test]
  fn state_increment_buffer_position() {
    let schema = LuaSchema::new("function parse(s,h) end").unwrap();
    let state = make_state(vec![0u8; 4]);
    let instance = schema.get_instance(&state);

    instance.write().unwrap().set_buffer_position(10);
    instance.write().unwrap().increment_buffer_position(5);

    let pos = state.read().unwrap().get_buffer_position();
    assert_eq!(pos, 15);
  }

  #[test]
  fn state_decrement_buffer_position() {
    let schema = LuaSchema::new("function parse(s,h) end").unwrap();
    let state = make_state(vec![0u8; 4]);
    let instance = schema.get_instance(&state);

    instance.write().unwrap().set_buffer_position(20);
    instance.write().unwrap().decrement_buffer_position(7);

    let pos = state.read().unwrap().get_buffer_position();
    assert_eq!(pos, 13);
  }

  #[test]
  fn state_solve_constant_expression() {
    let schema = LuaSchema::new("function parse(s,h) end").unwrap();
    let state = make_state(vec![0u8; 4]);
    let instance = schema.get_instance(&state);

    let expr = Arc::new(Expression::Constant(99.0));
    let result = instance.read().unwrap().solve(&expr);
    assert_eq!(result, Some(99.0));
  }

  #[test]
  fn state_clean_state_clears_underlying() {
    let schema = LuaSchema::new("function parse(s,h) end").unwrap();
    let state = make_state(vec![0u8; 4]);

    // Set some state value
    let tag = Tag::get_tag("temp");
    state.write().unwrap().set_state_value(&tag, 5.0);
    assert_eq!(state.read().unwrap().get_state_value(&tag), Some(5.0));

    // Clean via instance
    let instance = schema.get_instance(&state);
    instance.write().unwrap().clean_state();

    // State values should be cleared
    assert!(state.read().unwrap().get_state_value(&tag).is_none());
  }

  #[test]
  fn state_get_schema_instances_within_range_empty() {
    let schema = LuaSchema::new("function parse(s,h) end").unwrap();
    let state = make_state(vec![0u8; 4]);
    let instance = schema.get_instance(&state);

    let result = instance
      .read()
      .unwrap()
      .get_schema_instances_within_range(0, 100);
    assert!(result.is_empty());
  }

  // ─────────────────────────────────────────────
  // ProcessedState delegation
  // ─────────────────────────────────────────────

  #[test]
  fn processed_state_get_buffer() {
    let data = vec![0xAA, 0xBB, 0xCC, 0xDD];
    let schema = LuaSchema::new("function parse(s,h) end").unwrap();
    let state = make_state(data);
    let instance = schema.get_instance(&state);

    let buf = instance.read().unwrap().get_buffer();
    assert_eq!(buf.get_buffer_bit_size(), 32); // 4 bytes = 32 bits
  }

  #[test]
  fn processed_state_get_value_range() {
    // 0xAB = 171 decimal, at bits 0..8
    let data = vec![0xAB, 0x00, 0x00, 0x00];
    let schema = LuaSchema::new("function parse(s,h) end").unwrap();
    let state = make_state(data);
    let instance = schema.get_instance(&state);

    let val = instance.read().unwrap().get_value_range(0, 8, true);
    assert_eq!(val, Some(0xAB as f64));
  }

  #[test]
  fn processed_state_get_value_range_multibyte() {
    // 0xDEAD at bits 0..16 big-endian
    let data = vec![0xDE, 0xAD, 0x00, 0x00];
    let schema = LuaSchema::new("function parse(s,h) end").unwrap();
    let state = make_state(data);
    let instance = schema.get_instance(&state);

    let val = instance.read().unwrap().get_value_range(0, 16, true);
    assert_eq!(val, Some(0xDEAD as f64));
  }

  #[test]
  fn processed_state_get_variable_instance_none() {
    let schema = LuaSchema::new("function parse(s,h) end").unwrap();
    let state = make_state(vec![0u8; 4]);
    let instance = schema.get_instance(&state);

    let tag = Tag::get_tag("nonexistent_var");
    let result: Option<Arc<dyn VariableInstance>> =
      ProcessedState::get_variable_instance(&*instance.read().unwrap(), &tag);
    assert!(result.is_none());
  }

  #[test]
  fn processed_state_get_variable_instances_within_range_empty() {
    let schema = LuaSchema::new("function parse(s,h) end").unwrap();
    let state = make_state(vec![0u8; 4]);
    let instance = schema.get_instance(&state);

    let result = instance
      .read()
      .unwrap()
      .get_variable_instances_within_range(0, 32);
    assert!(result.is_empty());
  }

  #[test]
  fn processed_state_get_variable_instance_within_range_none() {
    let schema = LuaSchema::new("function parse(s,h) end").unwrap();
    let state = make_state(vec![0u8; 4]);
    let instance = schema.get_instance(&state);

    let tag = Tag::get_tag("test");
    let result = instance
      .read()
      .unwrap()
      .get_variable_instance_within_range(&tag, 0, 32);
    assert!(result.is_none());
  }

  // ─────────────────────────────────────────────
  // Integration: LuaSchema through Parser
  // ─────────────────────────────────────────────

  #[test]
  fn lua_schema_via_parser_noop() {
    use crate::parser::Parser;
    use crate::Hook;

    let mut parser = Parser::new();

    let lua_schema = Arc::new(LuaSchema::new("function parse(s, h) end").unwrap());
    let expression = Arc::new(Expression::Constant(1.0));
    let hook = Arc::new(Hook::new(
      lua_schema,
      expression,
      Tag::get_tag("parser.main"),
    ));
    parser.add_hook(hook);

    let result = parser.parse_buffer(Arc::new(Buffer::new(Arc::new(vec![0u8; 8]))));
    assert!(result.is_some());
  }

  #[test]
  fn lua_schema_via_parser_sets_position() {
    use crate::parser::Parser;
    use crate::Hook;

    let mut parser = Parser::new();

    let lua_schema = Arc::new(
      LuaSchema::new(
        r#"
        function parse(state, hooks)
          state:set_buffer_position(16)
        end
        "#,
      )
      .unwrap(),
    );
    let expression = Arc::new(Expression::Constant(1.0));
    let hook = Arc::new(Hook::new(
      lua_schema,
      expression,
      Tag::get_tag("parser.main"),
    ));
    parser.add_hook(hook);

    let result = parser.parse_buffer(Arc::new(Buffer::new(Arc::new(vec![0u8; 8]))));
    assert!(result.is_some());
  }

  // ─────────────────────────────────────────────
  // Thread safety: Send + Sync
  // ─────────────────────────────────────────────

  #[test]
  fn lua_schema_is_send_sync() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<LuaSchema>();
  }

  #[test]
  fn lua_schema_can_be_shared_across_threads() {
    let schema = Arc::new(LuaSchema::new("function parse(s, h) end").unwrap());

    let handles: Vec<_> = (0..4)
      .map(|_| {
        let schema = schema.clone();
        std::thread::spawn(move || {
          let (state, hooks) = make_state_and_hooks(vec![0u8; 8]);
          schema.parse(&state, &hooks).unwrap();
        })
      })
      .collect();

    for h in handles {
      h.join().unwrap();
    }
  }
}
