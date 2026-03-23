use std::sync::Arc;
use std::sync::RwLock;

use crate::tags::Tag;

use crate::instance::Instance;
use crate::traits::Schema;
use crate::traits::SchemaInitializer;
use crate::traits::SchemaInstance;
use crate::traits::State;
use crate::traits::Variable;
use crate::traits::VariableInstance;
use crate::Expression;
use crate::FunctionType;
use crate::OperatorType;
use crate::Token;

use anyhow::Result;
use log::trace;

pub struct StaticSchemaBuilder {
  variables: Vec<Arc<dyn Variable>>,
  variables_included_in_length: Vec<Arc<dyn Variable>>,
  variables_hash: std::collections::HashMap<Arc<Tag>, Arc<dyn Variable>>,
}

impl StaticSchemaBuilder {
  pub fn new() -> StaticSchemaBuilder {
    StaticSchemaBuilder {
      variables: Vec::new(),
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

    if change_buffer_position == true {
      self.variables_included_in_length.push(variable);
    }
    self
  }

  pub fn get_number_of_variables(&self) -> usize {
    self.variables.len()
  }

  pub fn build(self) -> StaticSchemeInitializer {
    let length = Self::calculate_length_expression_rec(&self.variables_included_in_length[..]);
    StaticSchemeInitializer {
      schema: Arc::new(StaticSchemaState {
        length_of_schema: Arc::new(length),
        variables: Arc::new(self.variables),
        variables_hash: self.variables_hash,
      }),
    }
  }

  pub fn calculate_length_expression_rec(variables: &[Arc<dyn Variable>]) -> Expression {
    if variables.len() == 0 {
      return Expression::Constant(0.0);
    } else if variables.len() == 1 {
      let var = variables.first().unwrap();
      return Expression::new(vec![
        var.get_length().get_tokens(),
        Token::Operator(OperatorType::Add),
        var.get_start().get_tokens(),
      ]);
    } else if variables.len() == 2 {
      return Expression::new(vec![
        Token::Function(FunctionType::Max),
        Token::Tokens(vec![
          Self::calculate_length_expression_rec(&variables[0..1]).get_tokens(),
          Self::calculate_length_expression_rec(&variables[1..2]).get_tokens(),
        ]),
      ]);
    } else {
      let half = variables.len() / 2;
      return Expression::new(vec![
        Token::Function(FunctionType::Max),
        Token::Tokens(vec![
          Self::calculate_length_expression_rec(&variables[..half]).get_tokens(),
          Self::calculate_length_expression_rec(&variables[half..]).get_tokens(),
        ]),
      ]);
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

#[derive(Debug)]
struct StaticSchemaState {
  length_of_schema: Arc<Expression>,
  variables: Arc<Vec<Arc<dyn Variable>>>,
  variables_hash: std::collections::HashMap<Arc<Tag>, Arc<dyn Variable>>,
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
  fn parse(&self, state: &Arc<RwLock<dyn State>>, _hooks: &Arc<RwLock<crate::Hooks>>) -> Result<()> {
    let current_location = state.read().unwrap().get_buffer_position();
    trace!("[StaticSchema] parsing at bit {} ({} variables): [{}]",
      current_location, self.schema.variables.len(),
      self.schema.variables.iter().map(|v| format!("{:?}(start={:?},len={:?})", v.get_tags(), v.get_start(), v.get_length())).collect::<Vec<_>>().join(", "));
    state
      .write()
      .unwrap()
      .add_schema_instance(Arc::new(RwLock::new(StaticSchemaInstance::new(
        &state,
        current_location,
        &self.schema,
      ))));

    let length = state
      .read()
      .unwrap()
      .solve(&self.schema.length_of_schema)
      .unwrap_or(0.0) as u64;

    trace!("[StaticSchema] length={} bits, advancing to bit {}", length, current_location + length);
    state.write().unwrap().increment_buffer_position(length);
    Ok(())
  }

  fn get_instance(&self, state: &Arc<RwLock<dyn State>>) -> Arc<RwLock<dyn SchemaInstance>> {
    let current_location = state.read().unwrap().get_buffer_position();

    Arc::new(RwLock::new(StaticSchemaInstance::new(
      &state,
      current_location,
      &self.schema,
    )))
  }
}

pub struct StaticSchemaInstance {
  state: Arc<RwLock<dyn State>>,
  location: u64,
  schema: Arc<StaticSchemaState>,
}

impl StaticSchemaInstance {
  fn new(
    state: &Arc<RwLock<dyn State>>,
    location: u64,
    schema: &Arc<StaticSchemaState>,
  ) -> StaticSchemaInstance {
    StaticSchemaInstance {
      state: state.clone(),
      location,
      schema: schema.clone(),
    }
  }
}

impl SchemaInstance for StaticSchemaInstance {
  fn get_start(&self) -> u64 {
    self.location
  }

  fn get_end(&self) -> u64 {
    self.location + self.get_length()
  }

  fn get_length(&self) -> u64 {
    self
      .state
      .read()
      .unwrap()
      .solve(&self.schema.length_of_schema)
      .unwrap_or(0.0) as u64
  }

  fn get_variable_instance(&self, tag: &Arc<Tag>) -> Option<Arc<dyn VariableInstance>> {
    self.schema.variables_hash.get(tag).and_then(|variable| {
      let start = self
        .state
        .read()
        .unwrap()
        .solve(&variable.get_start())
        .unwrap_or(0.0) as u64
        + self.location;
      Some(
        Arc::new(Instance::new(self.state.clone(), start, variable.clone()))
          as Arc<dyn VariableInstance>,
      )
    })
  }

  fn get_variable_instances(&self) -> Vec<Arc<dyn VariableInstance>> {
    self
      .schema
      .variables
      .iter()
      .map(|variable| {
        let start = self
          .state
          .read()
          .unwrap()
          .solve(&variable.get_start())
          .unwrap_or(0.0) as u64
          + self.location;

        Arc::new(Instance::new(self.state.clone(), start, variable.clone()))
          as Arc<dyn VariableInstance>
      })
      .collect()
  }

  fn get_variables(&self) -> Arc<Vec<Arc<dyn Variable>>> {
    self.schema.variables.clone()
  }
}
