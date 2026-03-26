mod reverse_polish;
mod shunting_yard;
mod token;

use crate::tags::Tag;
pub use token::FunctionType;
pub use token::Number;
pub use token::number_bitwise_and;
pub use token::number_bitwise_or;
pub use token::number_bitwise_xor;
pub use token::number_from_i64;
pub use token::number_from_str;
pub use token::number_from_u64;
pub use token::number_from_usize;
pub use token::number_is_zero;
pub use token::number_modulo;
pub use token::number_one;
pub use token::number_pow;
pub use token::number_shift_left;
pub use token::number_shift_right;
pub use token::number_to_f64;
pub use token::number_to_u64;
pub use token::number_zero;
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
      Expression::Constant(x) => Token::Constant(x.clone()),
      Expression::Variable(x) => Token::ShuntingYard(x.clone()),
    }
  }

  pub fn concat(self, operator_type: OperatorType, expression: &Self) -> Self {
    let ex = vec![
      self.get_tokens(),
      Token::Operator(operator_type),
      expression.get_tokens(),
    ];
    Expression::new(ex)
  }

  pub fn add_expression(self, expression: &Expression) -> Self {
    self.concat(OperatorType::Add, expression)
  }

  pub fn or(self, expression: &Expression) -> Self {
    self.concat(OperatorType::Or, expression)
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
