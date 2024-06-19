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

struct StaticSchemaState {
  change_buffer_position: bool,
  length_of_schema: std::rc::Rc<Expression>,
  variables: std::rc::Rc<Vec<std::rc::Rc<dyn Variable>>>,
  variables_hash: std::collections::HashMap<std::sync::Arc<Tag>, std::rc::Rc<dyn Variable>>,
}

pub struct StaticSchema {
  schema: std::rc::Rc<StaticSchemaState>,
}

pub fn calculate_length_expression_rec(variables: &[std::rc::Rc<dyn Variable>]) -> Expression {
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

impl StaticSchema {
  pub fn new(
    variables: std::rc::Rc<Vec<std::rc::Rc<dyn Variable>>>,
    change_buffer_position: bool,
  ) -> StaticSchema {
    let mut variables_hash = std::collections::HashMap::new();

    variables.iter().for_each(|variable| {
      variable.get_tags().iter().for_each(|tag| {
        variables_hash.insert(tag.clone(), variable.clone());
      })
    });

    StaticSchema {
      schema: std::rc::Rc::new(StaticSchemaState {
        change_buffer_position,
        length_of_schema: if change_buffer_position == true {
          std::rc::Rc::new(calculate_length_expression_rec(&variables[..]))
        } else {
          std::rc::Rc::new(Expression::Constant(0.0))
        },
        variables,
        variables_hash,
      }),
    }
  }
}

impl Schema for StaticSchema {
  fn parse(&self, state: std::rc::Rc<std::cell::RefCell<dyn State>>) -> Result<(), &'static str> {
    let current_location = state.borrow().get_buffer_position();
    state
      .borrow_mut()
      .add_schema_instance(std::rc::Rc::new(StaticSchemaInstance::new(
        state.clone(),
        current_location,
        self.schema.clone(),
      )));

    if self.schema.change_buffer_position == true {
      let length = state
        .borrow()
        .solve(&self.schema.length_of_schema, None)
        .unwrap_or(0.0) as u64;
      state.borrow_mut().increment_buffer_position(length);
    }
    Ok(())
  }

  fn get_instance(&self, state: std::rc::Rc<std::cell::RefCell<dyn State>>) -> std::rc::Rc<dyn SchemaInstance> {
    let current_location = state.borrow().get_buffer_position();

    std::rc::Rc::new(StaticSchemaInstance::new(
      state.clone(),
      current_location,
      self.schema.clone(),
    ))
  }
  
}

pub struct StaticSchemaInstance {
  state: std::rc::Rc<std::cell::RefCell<dyn State>>,
  location: u64,
  schema: std::rc::Rc<StaticSchemaState>,
}

impl StaticSchemaInstance {
  fn new(
    state: std::rc::Rc<std::cell::RefCell<dyn State>>,
    location: u64,
    schema: std::rc::Rc<StaticSchemaState>,
  ) -> StaticSchemaInstance {
    StaticSchemaInstance {
      state,
      location,
      schema,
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
      .solve(&self.schema.length_of_schema, None)
      .unwrap_or(0.0) as u64
  }

  fn get_variable_instance(
    &self,
    tag: &std::sync::Arc<Tag>,
  ) -> Option<std::rc::Rc<dyn VariableInstance>> {
    self.schema.variables_hash.get(tag).and_then(|variable| {
      let start = self
        .state
        .borrow()
        .solve(&variable.get_start(), None)
        .unwrap_or(0.0) as u64
        + self.location;
      Some(
        std::rc::Rc::new(Instance::new(self.state.clone(), start, variable.clone()))
          as std::rc::Rc<dyn VariableInstance>,
      )
    })
  }

  fn get_variable_instances(&self) -> Vec<std::rc::Rc<dyn VariableInstance>> {
    self
      .schema
      .variables
      .iter()
      .map(|variable| {
        let start = self
          .state
          .borrow()
          .solve(&variable.get_start(), None)
          .unwrap_or(0.0) as u64
          + self.location;
        std::rc::Rc::new(Instance::new(self.state.clone(), start, variable.clone()))
          as std::rc::Rc<dyn VariableInstance>
      })
      .collect()
  }

  fn get_variables(&self) -> std::rc::Rc<Vec<std::rc::Rc<dyn Variable>>> {
    self.schema.variables.clone()
  }
}
