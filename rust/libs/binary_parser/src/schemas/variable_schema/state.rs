use std::sync::{Arc, RwLock};

use crate::{
  expression::Number,
  hooks::Hooks,
  traits::{Schema, SchemaInstance, State},
  Buffer, Expression, Hook, NextSegment, Tag, Variable, VariableInstance, VariableType,
};

use super::group_variable::GroupVariableInstance;

pub struct VariableSchemaInstance {
  group_instances: Vec<Arc<RwLock<GroupVariableInstance>>>,
  group_instances_stack: Vec<Arc<RwLock<GroupVariableInstance>>>,
  instances: Vec<Arc<RwLock<dyn SchemaInstance>>>,
  state: Arc<RwLock<dyn State>>,
}

impl VariableSchemaInstance {
  pub fn new(
    state: &Arc<RwLock<dyn State>>,
    group_variable: &Arc<dyn Variable>,
  ) -> Arc<RwLock<VariableSchemaInstance>> {
    let schema_group = Arc::new(RwLock::new(GroupVariableInstance::new(
      state,
      group_variable,
    )));
    let inst = Arc::new(RwLock::new(VariableSchemaInstance {
      group_instances: vec![schema_group.clone()],
      group_instances_stack: vec![schema_group],
      instances: vec![],
      state: state.clone(),
    }));

    state.write().unwrap().add_schema_instance(inst.clone());
    return inst;
  }

  pub fn push_group_instance(&mut self, group_variable: &Arc<dyn Variable>) {
    let inst = Arc::new(RwLock::new(GroupVariableInstance::new(
      &self.state,
      group_variable,
    )));
    self.group_instances.push(inst.clone());
    self.group_instances_stack.push(inst.clone());
  }

  pub fn pop_group_instance(&mut self) {
    let item = self.group_instances_stack.pop();
    item.map(|f| {
      f.write()
        .unwrap()
        .set_end_location(self.state.read().unwrap().get_buffer_position())
    });
  }

  fn solve_next_segment(
    &self,
    next_segment: &Arc<NextSegment>,
    expression_tag: &Arc<Tag>,
    tag_type: &VariableType,
  ) -> Option<Number> {
    match next_segment.as_ref() {
      NextSegment::Schema {
        schema,
        next_segment,
      } => schema
        .get_instance(&self.state)
        .read()
        .unwrap()
        .get_variable_instance(expression_tag)
        .and_then(|s| s.get_variable_value(tag_type))
        .or_else(|| {
          next_segment
            .clone()
            .and_then(|x| self.solve_next_segment(&x, expression_tag, tag_type))
        }),
      NextSegment::GroupStart {
        group,
        next_segment,
      } => {
        if group.is_using_tag(expression_tag) {
          return GroupVariableInstance::new(&self.state, group).get_variable_value(tag_type);
        }
        self.solve_next_segment(next_segment, expression_tag, tag_type)
      }
      _ => None,
    }
  }

  pub fn solve_with_segment(
    &self,
    expression: &Arc<Expression>,
    segment: &Arc<NextSegment>,
  ) -> Option<Number> {
    expression.solve(
      |expression_tag, tag_type| {
        SchemaInstance::get_variable_instance(self, expression_tag)
          .and_then(|i| i.get_variable_value(tag_type))
          .or_else(|| self.solve_next_segment(segment, expression_tag, tag_type))
      },
      |expression_tag| self.get_state_value(expression_tag),
    )
  }
}

impl SchemaInstance for VariableSchemaInstance {
  fn get_start(&self) -> u64 {
    self.group_instances[0].read().unwrap().get_start()
  }

  fn get_end(&self) -> u64 {
    self.group_instances[0].read().unwrap().get_end()
  }

  fn get_length(&self) -> u64 {
    self.get_end() - self.get_start()
  }

  fn get_variable_instance(&self, tag: &std::sync::Arc<Tag>) -> Option<Arc<dyn VariableInstance>> {
    Some(
      self
        .instances
        .iter()
        .rfind(|inst| inst.read().unwrap().has_child(tag))
        .map_or_else(
          || {
            self
              .group_instances
              .iter()
              .rfind(|i| i.read().unwrap().get_variable().is_using_tag(tag))
              .map_or(None, |f| {
                Some(Arc::new(f.read().unwrap().clone()) as Arc<dyn VariableInstance>)
              })
          },
          |f| f.read().unwrap().get_variable_instance(tag),
        )?,
    )
  }

  fn get_variable_instances(&self) -> Vec<Arc<dyn VariableInstance>> {
    let start = self.get_start();
    let end = self.get_end();

    if start == end {
      vec![]
    } else {
      self
        .state
        .read()
        .unwrap()
        .get_variable_instances_within_range(start, end)
    }
  }

  fn get_variables(&self) -> Arc<Vec<Arc<dyn Variable>>> {
    Arc::new(vec![])
  }
}

impl State for VariableSchemaInstance {
  fn solve(&self, expression: &Arc<Expression>) -> Option<Number> {
    self.state.read().unwrap().solve(expression)
  }

  fn get_buffer(&self) -> Arc<Buffer> {
    self.state.read().unwrap().get_buffer()
  }

  fn get_buffer_position(&self) -> u64 {
    self.state.read().unwrap().get_buffer_position()
  }

  fn get_hook(&self, tag: &std::sync::Arc<Tag>) -> Option<Arc<Hook>> {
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

  fn get_state_value(&self, tag: &std::sync::Arc<Tag>) -> Option<Number> {
    self.state.read().unwrap().get_state_value(tag)
  }

  fn set_state_value(&mut self, tag: &std::sync::Arc<Tag>, value: Number) {
    self.state.write().unwrap().set_state_value(tag, value)
  }

  fn get_value_range(&self, bit_start: u64, bit_end: u64, big_endian: bool) -> Option<u64> {
    self
      .state
      .read()
      .unwrap()
      .get_value_range(bit_start, bit_end, big_endian)
  }

  fn add_schema_instance(&mut self, inst: Arc<RwLock<dyn SchemaInstance>>) {
    self.instances.push(inst)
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
    self
      .state
      .read()
      .unwrap()
      .get_variable_instance_within_range(tag, bit_start, bit_end)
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
      .state
      .read()
      .unwrap()
      .get_variable_instances_within_range(bit_start, bit_end)
  }
}
