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

#[derive(Clone, Debug, PartialEq)]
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
}

