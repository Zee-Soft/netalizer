use crate::tags::Tag;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{One, Signed, ToPrimitive, Zero};

pub type Number = BigRational;

pub fn number_zero() -> Number {
  Number::zero()
}

pub fn number_one() -> Number {
  Number::one()
}

pub fn number_from_u64(value: u64) -> Number {
  Number::from_integer(BigInt::from(value))
}

pub fn number_from_i64(value: i64) -> Number {
  Number::from_integer(BigInt::from(value))
}

pub fn number_from_usize(value: usize) -> Number {
  Number::from_integer(BigInt::from(value))
}

pub fn number_from_str(value: &str) -> Option<Number> {
  if let Some((sign, rest)) = value.split_once('-')
    && sign.is_empty()
  {
    return number_from_str(rest).map(|number| -number);
  }

  if let Some((whole, frac)) = value.split_once('.') {
    let digits = format!("{whole}{frac}");
    let numerator = BigInt::parse_bytes(digits.as_bytes(), 10)?;
    let denominator = BigInt::from(10u64).pow(frac.len() as u32);
    return Some(BigRational::new(numerator, denominator));
  }

  BigInt::parse_bytes(value.as_bytes(), 10).map(Number::from_integer)
}

pub fn number_to_u64(value: &Number) -> Option<u64> {
  if value.is_integer() {
    value.to_integer().to_u64()
  } else {
    None
  }
}

pub fn number_to_f64(value: &Number) -> Option<f64> {
  value.to_f64()
}

pub fn number_is_zero(value: &Number) -> bool {
  value.is_zero()
}

pub fn number_pow(lhs: &Number, rhs: &Number) -> Option<Number> {
  if !rhs.is_integer() {
    return None;
  }

  let exponent = rhs.to_integer();
  let abs_exponent = exponent.abs().to_u32()?;
  let mut result = number_one();
  let mut base = lhs.clone();
  let mut power = abs_exponent;

  while power > 0 {
    if power & 1 == 1 {
      result *= base.clone();
    }
    power >>= 1;
    if power > 0 {
      base = base.clone() * base;
    }
  }

  if exponent < BigInt::zero() {
    if number_is_zero(&result) {
      None
    } else {
      Some(number_one() / result)
    }
  } else {
    Some(result)
  }
}

pub fn number_bitwise_and(lhs: &Number, rhs: &Number) -> Option<Number> {
  Some(Number::from_integer(lhs.to_integer() & rhs.to_integer())).filter(|_| {
    lhs.is_integer() && rhs.is_integer()
  })
}

pub fn number_bitwise_or(lhs: &Number, rhs: &Number) -> Option<Number> {
  Some(Number::from_integer(lhs.to_integer() | rhs.to_integer())).filter(|_| {
    lhs.is_integer() && rhs.is_integer()
  })
}

pub fn number_bitwise_xor(lhs: &Number, rhs: &Number) -> Option<Number> {
  Some(Number::from_integer(lhs.to_integer() ^ rhs.to_integer())).filter(|_| {
    lhs.is_integer() && rhs.is_integer()
  })
}

pub fn number_shift_left(lhs: &Number, rhs: &Number) -> Option<Number> {
  if !lhs.is_integer() || !rhs.is_integer() {
    return None;
  }
  Some(Number::from_integer(lhs.to_integer() << rhs.to_integer().to_usize()?))
}

pub fn number_shift_right(lhs: &Number, rhs: &Number) -> Option<Number> {
  if !lhs.is_integer() || !rhs.is_integer() {
    return None;
  }
  Some(Number::from_integer(lhs.to_integer() >> rhs.to_integer().to_usize()?))
}

pub fn number_modulo(lhs: &Number, rhs: &Number) -> Option<Number> {
  if !lhs.is_integer() || !rhs.is_integer() || number_is_zero(rhs) {
    return None;
  }
  Some(Number::from_integer(lhs.to_integer() % rhs.to_integer()))
}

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

  Modulo,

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
  Operator(OperatorType),
  Function(FunctionType),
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
      Token::Operator(operator_type) => write!(f, "{:?}", operator_type),
      Token::Function(function_type) => write!(f, "{:?}", function_type),
      Token::Variable { tag, var_type } => write!(f, "{:?}:{:?}", tag, var_type),
      Token::State { tag } => write!(f, "S({:?})", tag),
      Token::Tokens(x) => write!(f, "T({:?})", x),
      Token::ShuntingYard(x) => write!(f, "SY({:?})", x),
    }
  }
}
