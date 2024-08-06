use std::cell::RefCell;
use std::rc::Rc;

use crate::tags::Tag;

use crate::instance::Instance;
use crate::traits::Schema;
use crate::traits::SchemaInstance;
use crate::traits::State;
use crate::traits::Variable;
use crate::traits::VariableInstance;
use crate::Expression;
use crate::FunctionType;
use crate::OperatorType;
use crate::Token;

pub struct StaticSchemaBuilder {
  variables: Vec<Rc<dyn Variable>>,
  variables_included_in_length: Vec<Rc<dyn Variable>>,
  variables_hash: std::collections::HashMap<std::sync::Arc<Tag>, Rc<dyn Variable>>,
}

impl StaticSchemaBuilder {
  pub fn new() -> StaticSchemaBuilder {
    StaticSchemaBuilder {
      variables: Vec::new(),
      variables_included_in_length: Vec::new(),
      variables_hash: std::collections::HashMap::new(),
    }
  }

  pub fn from_next_segment_add_variable(
    schema: &StaticSchema,
    variable: Rc<dyn Variable>,
  ) -> StaticSchema {
    let mut variables_hash = schema.schema.variables_hash.clone();
    variable.get_tags().iter().for_each(|tag| {
      variables_hash.insert(tag.clone(), variable.clone());
    });

    let mut variables = schema.schema.variables.as_ref().clone();
    variables.push(variable.clone());

    StaticSchema {
      schema: Rc::new(StaticSchemaState {
        length_of_schema: schema.schema.length_of_schema.clone(),
        variables: Rc::new(variables),
        variables_hash,
      }),
    }
  }

  pub fn add_variable(
    mut self,
    variable: Rc<dyn Variable>,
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

  pub fn build(self) -> StaticSchema {
    StaticSchema {
      schema: Rc::new(StaticSchemaState {
        length_of_schema: Rc::new(calculate_length_expression_rec(
          &self.variables_included_in_length[..],
        )),
        variables: Rc::new(self.variables),
        variables_hash: self.variables_hash,
      }),
    }
  }
}

#[derive(Debug)]
struct StaticSchemaState {
  length_of_schema: Rc<Expression>,
  variables: Rc<Vec<Rc<dyn Variable>>>,
  variables_hash: std::collections::HashMap<std::sync::Arc<Tag>, Rc<dyn Variable>>,
}

#[derive(Debug)]
pub struct StaticSchema {
  schema: Rc<StaticSchemaState>,
}

pub fn calculate_length_expression_rec(variables: &[Rc<dyn Variable>]) -> Expression {
  if variables.len() == 0 {
    return Expression::Constant(0.0);
  } else if variables.len() == 1 {
    return Expression::new(vec![
      Token::Tokens(variables[0].get_length().get_tokens()),
      Token::Operator {
        operator_type: OperatorType::Add,
      },
      Token::Tokens(variables[0].get_start().get_tokens()),
    ]);
  } else if variables.len() == 2 {
    return Expression::new(vec![
      Token::Function {
        function_type: FunctionType::Max,
      },
      Token::Tokens(vec![
        Token::Tokens(calculate_length_expression_rec(&variables[0..1]).get_tokens()),
        Token::Tokens(calculate_length_expression_rec(&variables[1..2]).get_tokens()),
      ]),
    ]);
  } else {
    let half = variables.len() / 2;
    return Expression::new(vec![
      Token::Function {
        function_type: FunctionType::Max,
      },
      Token::Tokens(vec![
        Token::Tokens(calculate_length_expression_rec(&variables[..half]).get_tokens()),
        Token::Tokens(calculate_length_expression_rec(&variables[half..]).get_tokens()),
      ]),
    ]);
  }
}

impl Schema for StaticSchema {
  fn parse(&self, state: &Rc<RefCell<dyn State>>) -> Result<(), &'static str> {
    let current_location = state.borrow().get_buffer_position();
    state
      .borrow_mut()
      .add_schema_instance(Rc::new(RefCell::new(StaticSchemaInstance::new(
        &state,
        current_location,
        &self.schema,
      ))));

    let length = state
      .borrow()
      .solve(&self.schema.length_of_schema)
      .unwrap_or(0.0) as u64;
    state.borrow_mut().increment_buffer_position(length);

    Ok(())
  }

  fn get_instance(&self, state: &Rc<RefCell<dyn State>>) -> Rc<RefCell<dyn SchemaInstance>> {
    let current_location = state.borrow().get_buffer_position();

    Rc::new(RefCell::new(StaticSchemaInstance::new(
      &state,
      current_location,
      &self.schema,
    )))
  }
}

pub struct StaticSchemaInstance {
  state: Rc<RefCell<dyn State>>,
  location: u64,
  schema: Rc<StaticSchemaState>,
}

impl StaticSchemaInstance {
  fn new(
    state: &Rc<RefCell<dyn State>>,
    location: u64,
    schema: &Rc<StaticSchemaState>,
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
      .borrow()
      .solve(&self.schema.length_of_schema)
      .unwrap_or(0.0) as u64
  }

  fn get_variable_instance(&self, tag: &std::sync::Arc<Tag>) -> Option<Rc<dyn VariableInstance>> {
    self.schema.variables_hash.get(tag).and_then(|variable| {
      let start = self
        .state
        .borrow()
        .solve(&variable.get_start())
        .unwrap_or(0.0) as u64
        + self.location;
      Some(
        Rc::new(Instance::new(self.state.clone(), start, variable.clone()))
          as Rc<dyn VariableInstance>,
      )
    })
  }

  fn get_variable_instances(&self) -> Vec<Rc<dyn VariableInstance>> {
    self
      .schema
      .variables
      .iter()
      .map(|variable| {
        let start = self
          .state
          .borrow()
          .solve(&variable.get_start())
          .unwrap_or(0.0) as u64
          + self.location;
        Rc::new(Instance::new(self.state.clone(), start, variable.clone()))
          as Rc<dyn VariableInstance>
      })
      .collect()
  }

  fn get_variables(&self) -> Rc<Vec<Rc<dyn Variable>>> {
    self.schema.variables.clone()
  }
}
