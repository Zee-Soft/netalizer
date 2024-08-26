mod reverse_polish;
mod shunting_yard;
mod token;

use crate::tags::Tag;
pub use token::FunctionType;
pub use token::Number;
pub use token::OperatorType;
pub use token::Token;
pub use token::VariableType;

#[derive(Clone)]
pub enum Expression {
  Constant(Number),
  Variable(Vec<Token>),
}

use core::fmt::Debug;

impl Debug for Expression {
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    match self {
      Expression::Constant(x) => write!(f, "{}", x),
      Expression::Variable(x) => write!(f, "{:?}", x),
    }
  }
}

impl Expression {
  pub fn new(tokens: Vec<Token>) -> Expression {
    let reverse_polish_value = shunting_yard::shunting_yard_rec(tokens);

    let constant =
      reverse_polish::reverse_polish_solver(&reverse_polish_value, |_, _| None, |_| None);
    if let Some(x) = constant {
      Expression::Constant(x)
    } else {
      Expression::Variable(reverse_polish_value)
    }
  }

  pub fn solve<F, G>(&self, variable_callback: F, state_callback: G) -> Option<Number>
  where
    F: Fn(&std::sync::Arc<Tag>, &token::VariableType) -> Option<Number>,
    G: Fn(&std::sync::Arc<Tag>) -> Option<Number>,
  {
    match self {
      Expression::Constant(x) => Some(x.clone()),
      Expression::Variable(rpn) => {
        reverse_polish::reverse_polish_solver(rpn, variable_callback, state_callback)
      }
    }
  }

  pub fn get_tokens(&self) -> Token {
    match self {
      Expression::Constant(x) => Token::Constant(*x),
      Expression::Variable(x) => Token::ShuntingYard(x.clone()),
    }
  }

  pub fn concat(self, operator_type: OperatorType, expression: &Self) -> Self {
    match self {
      Expression::Variable(mut x) => match expression {
        Expression::Variable(y) => {
          x.push(Token::Operator { operator_type });
          x.extend(y.clone());
          Expression::Variable(x)
        }
        Expression::Constant(y) => {
          x.extend([
            Token::Operator { operator_type },
            Token::Constant(y.clone()),
          ]);
          Expression::Variable(x)
        }
      },
      Expression::Constant(x) => match expression {
        Expression::Variable(y) => {
          let mut data = vec![
            Token::Constant(x.clone()),
            Token::Operator { operator_type },
          ];
          data.extend(y.clone());
          Expression::Variable(data)
        }
        Expression::Constant(y) => Expression::Constant(x + y),
      },
    }
  }

  pub fn add(self, expression: &Expression) -> Self {
    self.concat(OperatorType::Add, expression)
  }

  pub fn subtract(self, expression: &Expression) -> Self {
    self.concat(OperatorType::Subtract, expression)
  }

  pub fn multiply(self, expression: &Expression) -> Self {
    self.concat(OperatorType::Multiply, expression)
  }

  pub fn divide(self, expression: &Expression) -> Self {
    self.concat(OperatorType::Divide, expression)
  }
}
