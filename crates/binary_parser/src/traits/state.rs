use std::sync::Arc;
use std::sync::RwLock;
use std::collections::HashMap;

use super::SchemaInstance;
use super::VariableInstance;
use crate::Hook;
use crate::RuntimeContext;
use crate::buffer::Buffer;
use crate::expression::Expression;
use crate::expression::Number;
use crate::tags::Tag;

pub trait State: Send + Sync + ProcessedState + PreprocessedState {
  fn solve(&self, expression: &Arc<Expression>) -> Option<Number>;

  fn get_buffer_position(&self) -> u64;

  fn set_buffer_position(&mut self, increment: u64);
  fn increment_buffer_position(&mut self, increment: u64);
  fn decrement_buffer_position(&mut self, decrement: u64);

  fn get_hook(&self, tag: &Arc<Tag>) -> Option<Arc<Hook>>;

  fn get_runtime_context(&self) -> Option<Arc<dyn RuntimeContext>>;

  fn clean_state(&mut self);
}

pub trait PreprocessedState {
  fn get_state_value(&self, tag: &Arc<Tag>) -> Option<Number>;
  fn set_state_value(&mut self, tag: &Arc<Tag>, value: Number);
  fn get_state_values(&self) -> HashMap<Arc<Tag>, Number>;

  fn add_schema_instance(&mut self, inst: Arc<RwLock<dyn SchemaInstance>>);
  fn get_schema_instances(&self) -> Vec<Arc<RwLock<dyn SchemaInstance>>>;
}

pub trait ProcessedState: Send + Sync {
  fn get_buffer(&self) -> Arc<Buffer>;
  fn get_value_range(&self, bit_start: u64, bit_end: u64, big_endian: bool) -> Option<Number>;

  fn get_schema_instances(&self) -> Vec<Arc<RwLock<dyn SchemaInstance>>>;

  fn get_variable_instance(&self, tag: &Arc<Tag>) -> Option<Arc<dyn VariableInstance>>;
  fn get_variable_instance_within_range(
    &self,
    tag: &Arc<Tag>,
    bit_start: u64,
    bit_end: u64,
  ) -> Option<Arc<dyn VariableInstance>>;
  fn get_variable_instances(&self) -> Vec<Arc<dyn VariableInstance>>;
  fn get_variable_instances_within_range(
    &self,
    bit_start: u64,
    bit_end: u64,
  ) -> Vec<Arc<dyn VariableInstance>>;
}

use core::fmt::Debug;

impl Debug for dyn State {
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    write!(
      f,
      "State{{{:#?}}} ",
      PreprocessedState::get_schema_instances(self),
    )
  }
}
