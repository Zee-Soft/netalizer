use std::sync::Arc;
use std::sync::RwLock;

use crate::tags::Tag;

use crate::Expression;
use crate::FunctionType;
use crate::OperatorType;
use crate::Token;
use crate::number_to_u64;
use crate::number_zero;
use crate::instance::Instance;
use crate::traits::Schema;
use crate::traits::SchemaInitializer;
use crate::traits::SchemaInstance;
use crate::traits::State;
use crate::traits::Variable;
use crate::traits::VariableInstance;

use anyhow::Result;
use log::trace;

pub struct StaticSchemaBuilder {
  variables: Vec<Arc<dyn Variable>>,
  variable_included_in_length: Vec<bool>,
  variables_included_in_length: Vec<Arc<dyn Variable>>,
  variables_hash: std::collections::HashMap<Arc<Tag>, Arc<dyn Variable>>,
}

impl Default for StaticSchemaBuilder {
  fn default() -> Self {
    Self::new()
  }
}

impl StaticSchemaBuilder {
  pub fn new() -> StaticSchemaBuilder {
    StaticSchemaBuilder {
      variables: Vec::new(),
      variable_included_in_length: Vec::new(),
      variables_included_in_length: Vec::new(),
      variables_hash: std::collections::HashMap::new(),
    }
  }

  pub fn add_variable(
    mut self,
    variable: Arc<dyn Variable>,
    change_buffer_position: bool,
  ) -> StaticSchemaBuilder {
    variable.get_tags().iter().for_each(|tag| {
      self.variables_hash.insert(tag.clone(), variable.clone());
    });
    self.variables.push(variable.clone());
    self.variable_included_in_length.push(change_buffer_position);

    if change_buffer_position {
      self.variables_included_in_length.push(variable);
    }
    self
  }

  pub fn get_number_of_variables(&self) -> usize {
    self.variables.len()
  }

  pub fn build(self) -> StaticSchemeInitializer {
    let length_expr = Self::calculate_length_expression_rec(&self.variables_included_in_length[..]);
    let pre_computed_length = Arc::new(length_expr)
      .solve(|_, _| None, |_| None)
      .and_then(|v| number_to_u64(&v));

    let layout: Vec<VariableLayout> = self
      .variables
      .iter()
      .zip(self.variable_included_in_length.iter())
      .map(|(variable, included_in_length)| {
        let pre_start = variable
          .get_start()
          .solve(|_, _| None, |_| None)
          .and_then(|v| number_to_u64(&v));
        let pre_length = variable
          .get_length()
          .solve(|_, _| None, |_| None)
          .and_then(|v| number_to_u64(&v));
        VariableLayout {
          variable: variable.clone(),
          pre_start,
          pre_length,
          included_in_length: *included_in_length,
        }
      })
      .collect();

    let tag_to_index: std::collections::HashMap<Arc<Tag>, usize> = self
      .variables
      .iter()
      .enumerate()
      .flat_map(|(idx, variable)| {
        let tags = variable.get_tags();
        tags
          .iter()
          .map(move |tag| (tag.clone(), idx))
          .collect::<Vec<_>>()
      })
      .collect();

    StaticSchemeInitializer {
      schema: Arc::new(StaticSchemaState {
        length_of_schema: Arc::new(Self::calculate_length_expression_rec(
          &self.variables_included_in_length[..],
        )),
        pre_computed_length,
        variables: Arc::new(self.variables),
        layout,
        tag_to_index,
      }),
    }
  }

  pub fn calculate_length_expression_rec(variables: &[Arc<dyn Variable>]) -> Expression {
    if variables.is_empty() {
      Expression::Constant(number_zero())
    } else if variables.len() == 1 {
      let var = variables.first().unwrap();
      Expression::new(vec![
        var.get_length().get_tokens(),
        Token::Operator(OperatorType::Add),
        var.get_start().get_tokens(),
      ])
    } else if variables.len() == 2 {
      Expression::new(vec![
        Token::Function(FunctionType::Max),
        Token::Tokens(vec![
          Self::calculate_length_expression_rec(&variables[0..1]).get_tokens(),
          Self::calculate_length_expression_rec(&variables[1..2]).get_tokens(),
        ]),
      ])
    } else {
      let half = variables.len() / 2;
      Expression::new(vec![
        Token::Function(FunctionType::Max),
        Token::Tokens(vec![
          Self::calculate_length_expression_rec(&variables[..half]).get_tokens(),
          Self::calculate_length_expression_rec(&variables[half..]).get_tokens(),
        ]),
      ])
    }
  }
}

pub struct StaticSchemeInitializer {
  schema: Arc<StaticSchemaState>,
}

impl SchemaInitializer for StaticSchemeInitializer {
  fn init(&self) -> Arc<dyn Schema> {
    Arc::new(StaticSchema {
      schema: self.schema.clone(),
    })
  }
}

struct VariableLayout {
  variable: Arc<dyn Variable>,
  pre_start: Option<u64>,
  pre_length: Option<u64>,
  included_in_length: bool,
}

impl Debug for VariableLayout {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("VariableLayout")
      .field("pre_start", &self.pre_start)
      .field("pre_length", &self.pre_length)
      .field("included_in_length", &self.included_in_length)
      .finish()
  }
}

#[derive(Debug)]
struct StaticSchemaState {
  length_of_schema: Arc<Expression>,
  pre_computed_length: Option<u64>,
  variables: Arc<Vec<Arc<dyn Variable>>>,
  layout: Vec<VariableLayout>,
  tag_to_index: std::collections::HashMap<Arc<Tag>, usize>,
}

pub struct StaticSchema {
  schema: Arc<StaticSchemaState>,
}

use std::fmt::Debug;

impl Debug for StaticSchema {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(
      f,
      "StaticSchema {{\n\tlength_of_schema: {:#?},\n\tvariables: {:#?}\n}}",
      self.schema.length_of_schema, self.schema.variables
    )
  }
}

impl StaticSchema {
  pub fn get_variables(&self) -> Arc<Vec<Arc<dyn Variable>>> {
    self.schema.variables.clone()
  }

  pub fn get_length_of_schema(&self) -> Arc<Expression> {
    self.schema.length_of_schema.clone()
  }
}

impl Schema for StaticSchema {
  fn parse(&self, state: &Arc<RwLock<dyn State>>, _hooks: &Arc<crate::Hooks>) -> Result<()> {
    let current_location = state.read().unwrap().get_buffer_position();
    trace!(
      "[StaticSchema] parsing at bit {} ({} variables): [{}]",
      current_location,
      self.schema.variables.len(),
      self
        .schema
        .variables
        .iter()
        .map(|v| format!(
          "{:?}(start={:?},len={:?})",
          v.get_tags(),
          v.get_start(),
          v.get_length()
        ))
        .collect::<Vec<_>>()
        .join(", ")
    );

    let instance = Arc::new(RwLock::new(StaticSchemaInstance::new(
      state,
      current_location,
      &self.schema,
    )));
    state.write().unwrap().add_schema_instance(instance.clone());

    let length = instance.read().unwrap().get_length();

    trace!(
      "[StaticSchema] length={} bits, advancing to bit {}",
      length,
      current_location + length
    );
    state.write().unwrap().increment_buffer_position(length);
    Ok(())
  }

  fn get_instance(&self, state: &Arc<RwLock<dyn State>>) -> Arc<RwLock<dyn SchemaInstance>> {
    let current_location = state.read().unwrap().get_buffer_position();

    Arc::new(RwLock::new(StaticSchemaInstance::new(
      state,
      current_location,
      &self.schema,
    )))
  }
}

pub struct StaticSchemaInstance {
  location: u64,
  length: u64,
  instances: Vec<Arc<dyn VariableInstance>>,
  instances_hash: std::collections::HashMap<Arc<Tag>, Arc<dyn VariableInstance>>,
  variables: Arc<Vec<Arc<dyn Variable>>>,
}

impl StaticSchemaInstance {
  fn new(
    state: &Arc<RwLock<dyn State>>,
    location: u64,
    schema: &Arc<StaticSchemaState>,
  ) -> StaticSchemaInstance {
    let state_read = state.read().unwrap();
    let buffer = state_read.get_buffer();

    let instances: Vec<Arc<dyn VariableInstance>> = schema
      .layout
      .iter()
      .map(|lay| {
        let start = lay
          .pre_start
          .unwrap_or_else(|| {
            state_read
              .solve(&lay.variable.get_start())
              .and_then(|value| number_to_u64(&value))
              .unwrap_or(0)
          })
          + location;
        let var_length = lay
          .pre_length
          .unwrap_or_else(|| {
            state_read
              .solve(&lay.variable.get_length())
              .and_then(|value| number_to_u64(&value))
              .unwrap_or(0)
          });
        Arc::new(Instance::new(
          buffer.clone(),
          start,
          var_length,
          lay.variable.clone(),
        )) as Arc<dyn VariableInstance>
      })
      .collect();

    let instances_hash = schema
      .tag_to_index
      .iter()
      .map(|(tag, &idx)| (tag.clone(), instances[idx].clone()))
      .collect();

    let length = schema.pre_computed_length.unwrap_or_else(|| {
      schema
        .layout
        .iter()
        .zip(instances.iter())
        .filter(|(layout, _)| layout.included_in_length)
        .map(|(_, instance)| instance.get_end().saturating_sub(location))
        .max()
        .unwrap_or(0)
    });

    drop(state_read);

    StaticSchemaInstance {
      location,
      length,
      instances,
      instances_hash,
      variables: schema.variables.clone(),
    }
  }
}

impl SchemaInstance for StaticSchemaInstance {
  fn get_start(&self) -> u64 {
    self.location
  }

  fn get_end(&self) -> u64 {
    self.location + self.length
  }

  fn get_length(&self) -> u64 {
    self.length
  }

  fn get_variable_instance(&self, tag: &Arc<Tag>) -> Option<Arc<dyn VariableInstance>> {
    self.instances_hash.get(tag).cloned()
  }

  fn get_variable_instances(&self) -> Vec<Arc<dyn VariableInstance>> {
    self.instances.clone()
  }

  fn get_variables(&self) -> Arc<Vec<Arc<dyn Variable>>> {
    self.variables.clone()
  }
}
