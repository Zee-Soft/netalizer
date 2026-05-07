use std::{collections::HashMap, sync::{Arc, RwLock}};

use crate::{
  Buffer, Expression, Hook, NextSegment, Tag, Variable, VariableInstance, VariableType,
  expression::Number,
  instance::Instance,
  traits::{PreprocessedState, ProcessedState, SchemaInstance, State},
  RuntimeContext,
};

use super::group_variable::GroupVariableSchema;

pub struct VariableSchemaInstance {
  group_instances_stack: Vec<Arc<RwLock<GroupVariableSchema>>>,
  instances: Vec<Arc<RwLock<dyn SchemaInstance>>>,
  state: Arc<RwLock<dyn State>>,
}

impl VariableSchemaInstance {
  pub fn new(state: &Arc<RwLock<dyn State>>) -> Arc<RwLock<VariableSchemaInstance>> {
    // let schema_group = Arc::new(RwLock::new(GroupVariableSchema::new(state, group_variable)));
    let inst = Arc::new(RwLock::new(VariableSchemaInstance {
      group_instances_stack: vec![],
      instances: vec![],
      state: state.clone(),
    }));

    state.write().unwrap().add_schema_instance(inst.clone());
    inst
  }

  pub fn push_group_instance(&mut self, group_variable: &Arc<dyn Variable>) {
    let inst = Arc::new(RwLock::new(GroupVariableSchema::new(
      &self.state,
      group_variable,
    )));
    self.instances.push(inst.clone());
    self.group_instances_stack.push(inst.clone());
  }

  pub fn pop_group_instance(&mut self) {
    if let Some(f) = self.group_instances_stack.pop() {
      f.write()
        .unwrap()
        .set_end_location(self.state.read().unwrap().get_buffer_position());
    }
  }

  pub fn push_hook_instance(&mut self, variable: &Arc<dyn Variable>, start: u64, length: u64) {
    let buffer = self.state.read().unwrap().get_buffer();
    let instance = Arc::new(Instance::new(buffer, start, length, variable.clone()))
      as Arc<dyn VariableInstance>;
    let schema = Arc::new(RwLock::new(HookVariableSchemaInstance::new(instance, variable)));
    self.instances.push(schema);
  }

  fn solve_next_segment(
    &self,
    next_segment: &Arc<NextSegment>,
    expression_tag: &Arc<Tag>,
    tag_type: &VariableType,
  ) -> Option<Number> {
    match next_segment.as_ref() {
      NextSegment::Schema { schema, .. } => schema
        .get_instance(&self.state)
        .read()
        .unwrap()
        .get_variable_instance(expression_tag)
        .and_then(|s| s.get_variable_value(tag_type)),
      NextSegment::GroupStart { group, .. } => {
        if group.is_using_tag(expression_tag) {
          GroupVariableSchema::new(&self.state, group).get_variable_value(tag_type)
        } else {
          None
        }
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

struct HookVariableSchemaInstance {
  instance: Arc<dyn VariableInstance>,
  variables: Arc<Vec<Arc<dyn Variable>>>,
}

impl HookVariableSchemaInstance {
  fn new(
    instance: Arc<dyn VariableInstance>,
    variable: &Arc<dyn Variable>,
  ) -> HookVariableSchemaInstance {
    HookVariableSchemaInstance {
      instance,
      variables: Arc::new(vec![variable.clone()]),
    }
  }
}

impl SchemaInstance for HookVariableSchemaInstance {
  fn get_start(&self) -> u64 {
    self.instance.get_start()
  }

  fn get_end(&self) -> u64 {
    self.instance.get_end()
  }

  fn get_length(&self) -> u64 {
    self.instance.get_length()
  }

  fn get_variable_instance(&self, tag: &Arc<Tag>) -> Option<Arc<dyn VariableInstance>> {
    if self.instance.get_variable().is_using_tag(tag) {
      Some(self.instance.clone())
    } else {
      None
    }
  }

  fn get_variable_instances(&self) -> Vec<Arc<dyn VariableInstance>> {
    vec![self.instance.clone()]
  }

  fn get_variables(&self) -> Arc<Vec<Arc<dyn Variable>>> {
    self.variables.clone()
  }
}

impl SchemaInstance for VariableSchemaInstance {
  fn get_start(&self) -> u64 {
    self
      .instances
      .first()
      .map(|f| f.read().unwrap().get_start())
      .unwrap_or_default()
  }

  fn get_end(&self) -> u64 {
    self
      .instances
      .last()
      .map(|f| f.read().unwrap().get_end())
      .unwrap_or_default()
  }

  fn get_length(&self) -> u64 {
    self.get_end() - self.get_start()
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
      .flat_map(|f| f.read().unwrap().get_variable_instances())
      .collect::<Vec<Arc<dyn VariableInstance>>>()
      .clone()
  }

  fn get_variables(&self) -> Arc<Vec<Arc<dyn Variable>>> {
    Arc::new(vec![])
  }
}

impl PreprocessedState for VariableSchemaInstance {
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

impl State for VariableSchemaInstance {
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

impl ProcessedState for VariableSchemaInstance {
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
        Some(inst)
      } else {
        None
      }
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
