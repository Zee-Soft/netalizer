use crate::tags::Tag;

pub type Number = f64;

// pub enum Number {
//   Float(f64),
//   Integer(i64),
// }

#[derive(Clone, Debug, PartialEq)]
pub enum OperatorType {
  Equal,
  NotEqual,
  GreaterThen,
  GreaterThenEqualTo,
  LessThen,
  LessThenEqualTo,

  And,
  Not,
  Or,

  Add,
  Divide,
  Multiply,
  Power,
  Subtract,

  BitwiseAnd,
  BitwiseOr,
  BitwiseXor,

  BitShiftLeft,
  BitShiftRight,

  Comma,
}

#[derive(Clone, Debug, PartialEq)]
pub enum FunctionType {
  Max,
  Min,
}

#[derive(Clone, Debug, PartialEq)]
pub enum VariableType {
  Value,
  Start,
  End,
  Length,
}

#[derive(Clone, PartialEq)]
pub enum Token {
  Constant(Number),
  Operator {
    operator_type: OperatorType,
  },
  Function {
    function_type: FunctionType,
  },
  Variable {
    tag: std::sync::Arc<Tag>,
    var_type: VariableType,
  },
  State {
    tag: std::sync::Arc<Tag>,
  },
  Tokens(Vec<Token>),
  ShuntingYard(Vec<Token>),
}

use core::fmt::Debug;

impl Debug for Token {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self {
      Token::Constant(x) => write!(f, "{}", x),
      Token::Operator { operator_type } => write!(f, "{:?}", operator_type),
      Token::Function { function_type } => write!(f, "{:?}", function_type),
      Token::Variable { tag, var_type } => write!(f, "{:?}:{:?}", tag, var_type),
      Token::State { tag } => write!(f, "S({:?})", tag),
      Token::Tokens(x) => write!(f, "T({:?})", x),
      Token::ShuntingYard(x) => write!(f, "SY({:?})", x),
    }
  }
}
