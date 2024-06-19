use super::SchemaInstance;
use super::VariableInstance;
use crate::buffer::Buffer;
use crate::expression::Expression;
use crate::expression::Number;
use crate::expression::VariableType;
use crate::hooks::Hooks;
use crate::tags::Tag;
use crate::Hook;

pub trait State {
  fn solve(&self, expression: &std::rc::Rc<Expression>, temp_variables: Option<std::rc::Rc<dyn SchemaInstance>>) -> Option<Number>;
  fn get_buffer(&self) -> std::rc::Rc<Buffer>;
  fn get_buffer_position(&self) -> u64;
  fn get_hook(&self, tag: &std::sync::Arc<Tag>) -> Option<std::rc::Rc<Hook>>;
  fn get_hooks(&self) -> std::rc::Rc<std::cell::RefCell<Hooks>>;
  fn set_buffer_position(&mut self, increment: u64);
  fn increment_buffer_position(&mut self, increment: u64);
  fn decrement_buffer_position(&mut self, decrement: u64);
  fn get_state_value(&self, tag: &std::sync::Arc<Tag>) -> Option<Number>;
  fn set_state_value(&mut self, tag: &std::sync::Arc<Tag>, value: Number);
  fn get_value_range(&self, bit_start: u64, bit_end: u64, big_endian: bool) -> Option<u64>;
  fn add_schema_instance(&mut self, inst: std::rc::Rc<dyn SchemaInstance>);
  fn get_variable_instance(
    &self,
    tag: &std::sync::Arc<Tag>,
  ) -> Option<std::rc::Rc<dyn VariableInstance>>;
  fn get_variable_instances(&self) -> Vec<std::rc::Rc<dyn VariableInstance>>;
  fn get_variable_value(
    &self,
    tag: &std::sync::Arc<Tag>,
    tag_type: &VariableType,
  ) -> Option<Number>;
}
