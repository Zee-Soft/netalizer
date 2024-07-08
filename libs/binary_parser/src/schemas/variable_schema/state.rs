use std::{cell::RefCell, rc::Rc};

use crate::{
  expression::Number,
  hooks::Hooks,
  traits::{SchemaInstance, State},
  Buffer, Expression, Hook, Tag, Variable, VariableInstance,
};

use super::group_variable::{GroupVariable, GroupVariableInstance};

pub struct VariableSchemaInstance {
  group_instances: Vec<Rc<RefCell<GroupVariableInstance>>>,
  group_instances_stack: Vec<Rc<RefCell<GroupVariableInstance>>>,
  instances: Vec<Rc<RefCell<dyn SchemaInstance>>>,
  state: Rc<RefCell<dyn State>>,
}

impl VariableSchemaInstance {
  pub fn new(
    state: &Rc<RefCell<dyn State>>,
    group_variable: &Rc<GroupVariable>,
  ) -> Rc<RefCell<VariableSchemaInstance>> {
    let schema_group = Rc::new(RefCell::new(GroupVariableInstance::new(
      state.clone(),
      group_variable.clone(),
    )));
    let inst = Rc::new(RefCell::new(VariableSchemaInstance {
      group_instances: vec![schema_group.clone()],
      group_instances_stack: vec![schema_group],
      instances: vec![],
      state: state.clone(),
    }));

    state.borrow_mut().add_schema_instance(inst.clone());
    return inst;
  }

  pub fn push_group_instance(&mut self, group_variable: &Rc<GroupVariable>) {
    let inst = Rc::new(RefCell::new(GroupVariableInstance::new(
      self.state.clone(),
      group_variable.clone(),
    )));
    self.group_instances.push(inst.clone());
    self.group_instances_stack.push(inst.clone());
  }

  pub fn pop_group_instance(&mut self) {
    let item = self.group_instances_stack.pop();
    item.map(|f| {
      f.borrow_mut()
        .set_end_location(self.state.borrow().get_buffer_position())
    });
  }
}

impl SchemaInstance for VariableSchemaInstance {
  fn get_start(&self) -> u64 {
    self.group_instances[0].borrow().get_start()
  }

  fn get_end(&self) -> u64 {
    self.group_instances[0].borrow().get_end()
  }

  fn get_length(&self) -> u64 {
    self.get_end() - self.get_start()
  }

  fn get_variable_instance(
    &self,
    tag: &std::sync::Arc<Tag>,
  ) -> Option<Rc<dyn VariableInstance>> {
    Some(
      self
        .instances
        .iter()
        .rfind(|inst| inst.borrow().has_child(tag))
        .map_or_else(
          || {
            self
              .group_instances
              .iter()
              .rfind(|i| i.borrow().get_variable().is_using_tag(tag))
              .map_or(None, |f| {
                Some(Rc::new(f.borrow().clone()) as Rc<dyn VariableInstance>)
              })
          },
          |f| f.borrow().get_variable_instance(tag),
        )?,
    )
  }

  fn get_variable_instances(&self) -> Vec<Rc<dyn VariableInstance>> {
    let start = self.get_start();
    let end = self.get_end();

    if start == end {
      vec![]
    } else {
      self
        .state
        .borrow()
        .get_variable_instances_within_range(start, end)
    }
  }

  fn get_variables(&self) -> Rc<Vec<Rc<dyn Variable>>> {
    Rc::new(vec![])
  }
}

impl State for VariableSchemaInstance {
  fn solve(
    &self,
    expression: &Rc<Expression>,
    temp_variables: Option<Rc<RefCell<dyn SchemaInstance>>>,
  ) -> Option<Number> {
    self.state.borrow().solve(expression, temp_variables)
  }

  fn get_buffer(&self) -> Rc<Buffer> {
    self.state.borrow().get_buffer()
  }

  fn get_buffer_position(&self) -> u64 {
    self.state.borrow().get_buffer_position()
  }

  fn get_hook(&self, tag: &std::sync::Arc<Tag>) -> Option<Rc<Hook>> {
    self.state.borrow().get_hook(tag)
  }

  fn get_hooks(&self) -> Rc<RefCell<Hooks>> {
    self.state.borrow().get_hooks()
  }

  fn set_buffer_position(&mut self, increment: u64) {
    self.state.borrow_mut().set_buffer_position(increment)
  }

  fn increment_buffer_position(&mut self, increment: u64) {
    self.state.borrow_mut().increment_buffer_position(increment)
  }

  fn decrement_buffer_position(&mut self, decrement: u64) {
    self.state.borrow_mut().decrement_buffer_position(decrement)
  }

  fn get_state_value(&self, tag: &std::sync::Arc<Tag>) -> Option<Number> {
    self.state.borrow().get_state_value(tag)
  }

  fn set_state_value(&mut self, tag: &std::sync::Arc<Tag>, value: Number) {
    self.state.borrow_mut().set_state_value(tag, value)
  }

  fn get_value_range(&self, bit_start: u64, bit_end: u64, big_endian: bool) -> Option<u64> {
    self
      .state
      .borrow()
      .get_value_range(bit_start, bit_end, big_endian)
  }

  fn add_schema_instance(&mut self, inst: Rc<RefCell<dyn SchemaInstance>>) {
    self.instances.push(inst)
  }

  fn get_variable_instance(
    &self,
    tag: &std::sync::Arc<Tag>,
  ) -> Option<Rc<dyn VariableInstance>> {
    self.state.borrow().get_variable_instance(tag)
  }

  fn get_variable_instance_within_range(
    &self,
    tag: &std::sync::Arc<Tag>,
    bit_start: u64,
    bit_end: u64,
  ) -> Option<Rc<dyn VariableInstance>> {
    self
      .state
      .borrow()
      .get_variable_instance_within_range(tag, bit_start, bit_end)
  }

  fn get_variable_instances(&self) -> Vec<Rc<dyn VariableInstance>> {
    self.state.borrow().get_variable_instances()
  }

  fn get_variable_instances_within_range(
    &self,
    bit_start: u64,
    bit_end: u64,
  ) -> Vec<Rc<dyn VariableInstance>> {
    self
      .state
      .borrow()
      .get_variable_instances_within_range(bit_start, bit_end)
  }

  fn get_variable_value(
    &self,
    tag: &std::sync::Arc<Tag>,
    tag_type: &crate::VariableType,
  ) -> Option<crate::expression::Number> {
    self.state.borrow().get_variable_value(tag, tag_type)
  }
}
