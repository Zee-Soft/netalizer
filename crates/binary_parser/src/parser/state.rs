use crate::Endianess;
use crate::Hook;
use crate::RuntimeContext;
use crate::buffer::Buffer;
use crate::expression::Expression;
use crate::expression::Number;
use crate::hooks::Hooks;
use crate::raw_variable::RawVariable;
use crate::schemas::StaticSchemaBuilder;
use crate::tags::Tag;
use crate::traits::PreprocessedState;
use crate::traits::ProcessedState;
use crate::traits::SchemaInitializer;
use crate::traits::SchemaInstance;
use crate::traits::State;
use crate::traits::VariableInstance;
use crate::{number_from_u64, number_zero};

use log::{debug, trace};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::RwLock;

pub struct ParseState {
  buffer: Arc<Buffer>,
  buffer_position: u64,
  hooks: Arc<Hooks>,
  instances: Vec<Arc<RwLock<dyn SchemaInstance>>>,
  state: HashMap<std::sync::Arc<Tag>, Number>,
  runtime_context: Option<Arc<dyn RuntimeContext>>,
}

impl ParseState {
  pub fn initialize(buffer: Arc<Buffer>, hooks: Arc<Hooks>) -> Arc<RwLock<dyn State>> {
    Self::initialize_with_runtime(buffer, hooks, None)
  }

  pub fn initialize_with_runtime(
    buffer: Arc<Buffer>,
    hooks: Arc<Hooks>,
    runtime_context: Option<Arc<dyn RuntimeContext>>,
  ) -> Arc<RwLock<dyn State>> {
    let buffer_len = number_from_u64(buffer.get_buffer_bit_size());
    debug!(
      "[ParseState] new: buffer={} bits ({} bytes), {} hook locations",
      buffer.get_buffer_bit_size(),
      buffer.get_buffer_byte_size(),
      hooks.location_count()
    );
    let state = Arc::new(RwLock::new(ParseState {
      buffer,
      buffer_position: 0,
      hooks: hooks.clone(),
      instances: Vec::new(),
      state: HashMap::new(),
      runtime_context,
    }));

    let static_scheme = StaticSchemaBuilder::new()
      .add_variable(
        Arc::new(RawVariable::new(
          Arc::new(vec![]),
          Tag::get_tag("parser.main"),
          Endianess::BigEndian,
          Arc::new(Expression::Constant(number_zero())),
          Arc::new(Expression::Constant(buffer_len)),
        )),
        false,
      )
      .build()
      .init();

    static_scheme
      .parse(&(state.clone() as Arc<RwLock<dyn State>>), &hooks.clone())
      .unwrap();
    trace!(
      "[ParseState] initial schema parsed, {} instances",
      state.read().unwrap().instances.len()
    );
    state as Arc<RwLock<dyn State>>
  }
}

impl PreprocessedState for ParseState {
  fn add_schema_instance(&mut self, inst: Arc<RwLock<dyn SchemaInstance>>) {
    self.instances.push(inst.clone());
  }

  fn get_schema_instances(&self) -> Vec<Arc<RwLock<dyn SchemaInstance>>> {
    self.instances.clone()
  }

  fn get_state_value(&self, tag: &std::sync::Arc<Tag>) -> Option<Number> {
    self.state.get(tag).cloned()
  }

  fn get_state_values(&self) -> HashMap<std::sync::Arc<Tag>, Number> {
    self.state.clone()
  }

  fn set_state_value(&mut self, tag: &std::sync::Arc<Tag>, value: Number) {
    self.state.insert(tag.clone(), value);
  }
}

impl State for ParseState {
  fn solve(&self, expression: &Arc<Expression>) -> Option<Number> {
    expression.solve(
      |expression_tag, tag_type| {
        self
          .get_variable_instance(expression_tag)
          .and_then(|i| i.get_variable_value(tag_type))
      },
      |expression_tag| self.get_state_value(expression_tag),
    )
  }

  fn get_buffer_position(&self) -> u64 {
    self.buffer_position
  }

  fn get_hook(&self, tag: &std::sync::Arc<Tag>) -> Option<Arc<Hook>> {
    self.hooks.get_schema(tag, self)
  }

  fn get_runtime_context(&self) -> Option<Arc<dyn RuntimeContext>> {
    self.runtime_context.clone()
  }

  fn set_buffer_position(&mut self, increment: u64) {
    self.buffer_position = increment;
  }

  fn increment_buffer_position(&mut self, increment: u64) {
    self.buffer_position += increment;
  }

  fn decrement_buffer_position(&mut self, decrement: u64) {
    self.buffer_position -= decrement;
  }

  fn clean_state(&mut self) {
    self.state.clear()
  }
}

impl ProcessedState for ParseState {
  fn get_buffer(&self) -> Arc<Buffer> {
    self.buffer.clone()
  }

  fn get_schema_instances(&self) -> Vec<Arc<RwLock<dyn SchemaInstance>>> {
    self.instances.clone()
  }

  fn get_variable_instance(&self, tag: &std::sync::Arc<Tag>) -> Option<Arc<dyn VariableInstance>> {
    self
      .instances
      .iter()
      .rev()
      .find_map(|inst| inst.read().unwrap().get_variable_instance(tag))
  }

  fn get_variable_instances(&self) -> Vec<Arc<dyn VariableInstance>> {
    self
      .instances
      .iter()
      .flat_map(|inst| {
        inst
          .read()
          .map(|x| x.get_variable_instances())
          .unwrap_or_default()
      })
      .collect()
  }

  fn get_value_range(&self, bit_start: u64, bit_end: u64, big_endian: bool) -> Option<Number> {
    self.buffer.get_value_range(bit_start, bit_end, big_endian)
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

  fn get_variable_instances_within_range(
    &self,
    bit_start: u64,
    bit_end: u64,
  ) -> Vec<Arc<dyn VariableInstance>> {
    // create a function that filters instances by inst.get_start() >= bit_start && inst.get_end() <= bit_end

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
