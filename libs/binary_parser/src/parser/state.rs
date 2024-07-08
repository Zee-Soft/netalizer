use crate::buffer::Buffer;
use crate::expression::Expression;
use crate::expression::Number;
use crate::expression::VariableType;
use crate::hooks::Hooks;
use crate::tags::Tag;
use crate::traits::SchemaInstance;
use crate::traits::State;
use crate::traits::VariableInstance;
use crate::Hook;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub struct ParseState {
  buffer: Rc<Buffer>,
  buffer_position: u64,
  hooks: Rc<std::cell::RefCell<Hooks>>,
  instances: Vec<Rc<RefCell<dyn SchemaInstance>>>,
  state: HashMap<std::sync::Arc<Tag>, Number>,
}

impl ParseState {
  pub fn new(buffer: Rc<Buffer>, hooks: Rc<std::cell::RefCell<Hooks>>) -> ParseState {
    ParseState {
      buffer,
      buffer_position: 0,
      hooks,
      instances: Vec::new(),
      state: HashMap::new(),
    }
  }
}

impl State for ParseState {
  fn solve(
    &self,
    expression: &Rc<Expression>,
    temp_variables: Option<Rc<RefCell<dyn SchemaInstance>>>,
  ) -> Option<Number> {
    expression.solve(
      |expression_tag, tag_type| {
        self
          .get_variable_value(expression_tag, tag_type)
          .or_else(|| {
            temp_variables.clone().map_or(None, |v| {
              v.borrow().get_variable_instance(expression_tag)
                .clone()
                .map(|inst| match tag_type {
                  VariableType::Value => inst.get_value(),
                  VariableType::Start => Some(inst.get_start() as Number),
                  VariableType::End => Some(inst.get_end() as Number),
                  VariableType::Length => Some(inst.get_length() as Number),
                })?
            })
          })
      },
      |expression_tag| self.get_state_value(expression_tag),
    )
  }

  fn get_buffer(&self) -> Rc<Buffer> {
    self.buffer.clone()
  }

  fn get_buffer_position(&self) -> u64 {
    self.buffer_position
  }

  fn get_hook(&self, tag: &std::sync::Arc<Tag>) -> Option<Rc<Hook>> {
    self.hooks.borrow().get_schema(tag, self)
  }

  fn get_hooks(&self) -> Rc<std::cell::RefCell<Hooks>> {
    self.hooks.clone()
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

  fn add_schema_instance(&mut self, inst: Rc<RefCell<dyn SchemaInstance>>) {
    self.instances.push(inst);
  }

  fn get_variable_instance(&self, tag: &std::sync::Arc<Tag>) -> Option<Rc<dyn VariableInstance>> {
    Some(
      self
        .instances
        .iter()
        .rfind(|inst| inst.borrow().has_child(tag))?
        .borrow()
        .get_variable_instance(tag)?,
    )
  }

  fn get_variable_instances(&self) -> Vec<Rc<dyn VariableInstance>> {
    self
      .instances
      .iter()
      .flat_map(|inst| inst.borrow().get_variable_instances())
      .collect()
  }

  fn get_value_range(&self, bit_start: u64, bit_end: u64, big_endian: bool) -> Option<u64> {
    self.buffer.get_value_range(bit_start, bit_end, big_endian)
  }

  fn get_variable_value(
    &self,
    tag: &std::sync::Arc<Tag>,
    tag_type: &VariableType,
  ) -> Option<Number> {
    self
      .get_variable_instance(tag)
      .clone()
      .map(|inst| match tag_type {
        VariableType::Value => inst.get_value(),
        VariableType::Start => Some(inst.get_start() as Number),
        VariableType::End => Some(inst.get_end() as Number),
        VariableType::Length => Some(inst.get_length() as Number),
      })?
  }

  fn get_variable_instance_within_range(
    &self,
    tag: &std::sync::Arc<Tag>,
    bit_start: u64,
    bit_end: u64,
  ) -> Option<Rc<dyn VariableInstance>> {
    self
      .instances
      .iter()
      .rfind(|inst| {
        if inst.borrow().has_child(tag) {
          inst.borrow().get_start() >= bit_start && inst.borrow().get_end() <= bit_end
        } else {
          false
        }
      })?
      .borrow()
      .get_variable_instance(tag)
  }

  fn get_variable_instances_within_range(
    &self,
    bit_start: u64,
    bit_end: u64,
  ) -> Vec<Rc<dyn VariableInstance>> {
    // create a function that filters instances by inst.get_start() >= bit_start && inst.get_end() <= bit_end

    self
      .instances
      .iter()
      .filter(|inst| inst.borrow().get_start() >= bit_start && inst.borrow().get_end() <= bit_end)
      .flat_map(|inst| inst.borrow().get_variable_instances())
      .collect()
  }

  fn get_state_value(&self, tag: &std::sync::Arc<Tag>) -> Option<Number> {
    self.state.get(tag).copied()
  }

  fn set_state_value(&mut self, tag: &std::sync::Arc<Tag>, value: Number) {
    self.state.insert(tag.clone(), value);
  }
}
