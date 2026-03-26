use super::Number;
use super::Token;
use super::{number_bitwise_and, number_bitwise_or, number_bitwise_xor, number_is_zero, number_modulo, number_one, number_pow, number_shift_left, number_shift_right, number_zero};
use super::token::{OperatorType, VariableType};
use crate::expression::token::FunctionType;
use crate::tags::Tag;

// assumes that Tokens are valid RPN
pub(super) fn reverse_polish_solver<F, G>(
  tokens: &Vec<Token>,
  variable_callback: F,
  state_callback: G,
) -> Option<Number>
where
  F: Fn(&std::sync::Arc<Tag>, &VariableType) -> Option<Number>,
  G: Fn(&std::sync::Arc<Tag>) -> Option<Number>,
{
  let stack = reverse_polish_compressor(tokens, variable_callback, state_callback)?;
  if stack.len() == 1 {
    stack.last().cloned()
  } else {
    None
  }
}

// assumes that Tokens are valid RPN
pub(super) fn reverse_polish_compressor<F, G>(
  tokens: &Vec<Token>,
  variable_callback: F,
  state_callback: G,
) -> Option<Vec<Number>>
where
  F: Fn(&std::sync::Arc<Tag>, &VariableType) -> Option<Number>,
  G: Fn(&std::sync::Arc<Tag>) -> Option<Number>,
{
  let mut stack: Vec<Number> = Vec::with_capacity((tokens.len() / 2) + 1);

  for token in tokens {
    match token {
      Token::Operator(operator_type) => {
        let rhs = stack.pop();
        let lhs = stack.pop();
        match operator_type {
          OperatorType::Add => stack.push(lhs? + rhs?),
          OperatorType::Subtract => stack.push(lhs? - rhs?),
          OperatorType::Divide => stack.push(lhs? / rhs?),
          OperatorType::Multiply => stack.push(lhs? * rhs?),
          OperatorType::Power => stack.push(number_pow(&lhs?, &rhs?)?),

          OperatorType::Equal => stack.push(if lhs? == rhs? { number_one() } else { number_zero() }),
          OperatorType::NotEqual => stack.push(if lhs? != rhs? { number_one() } else { number_zero() }),

          OperatorType::GreaterThen => stack.push(if lhs? > rhs? { number_one() } else { number_zero() }),
          OperatorType::GreaterThenEqualTo => stack.push(if lhs? >= rhs? { number_one() } else { number_zero() }),
          OperatorType::LessThen => stack.push(if lhs? < rhs? { number_one() } else { number_zero() }),
          OperatorType::LessThenEqualTo => stack.push(if lhs? <= rhs? { number_one() } else { number_zero() }),

          OperatorType::Or => stack.push(if !number_is_zero(&lhs?) || !number_is_zero(&rhs?) { number_one() } else { number_zero() }),
          OperatorType::And => stack.push(if !number_is_zero(&lhs?) && !number_is_zero(&rhs?) { number_one() } else { number_zero() }),
          OperatorType::Not => {
            stack.push(lhs?);
            stack.push(if number_is_zero(&rhs?) { number_one() } else { number_zero() })
          }

          OperatorType::BitwiseAnd => stack.push(number_bitwise_and(&lhs?, &rhs?)?),
          OperatorType::BitwiseOr => stack.push(number_bitwise_or(&lhs?, &rhs?)?),
          OperatorType::BitwiseXor => stack.push(number_bitwise_xor(&lhs?, &rhs?)?),

          OperatorType::BitShiftLeft => stack.push(number_shift_left(&lhs?, &rhs?)?),
          OperatorType::BitShiftRight => stack.push(number_shift_right(&lhs?, &rhs?)?),

          OperatorType::Modulo => stack.push(number_modulo(&lhs?, &rhs?)?),

          OperatorType::Comma => {}
        }
      }
      Token::Function(function_type) => match function_type {
        FunctionType::Max => {
          let val1 = stack.pop();
          let val2 = stack.pop();
          stack.push(std::cmp::max(val1?, val2?))
        }
        FunctionType::Min => {
          let val1 = stack.pop();
          let val2 = stack.pop();
          stack.push(std::cmp::min(val1?, val2?))
        }
      },
      Token::Constant(value) => stack.push(value.clone()),
      Token::Variable { tag, var_type } => match variable_callback(tag, var_type) {
        Some(val) => stack.push(val),
        None => return None,
      },
      Token::State { tag } => match state_callback(tag) {
        Some(val) => stack.push(val),
        None => return None,
      },
      _ => unreachable!("invalid token in reverse polish expression"),
    }
  }

  Some(stack)
}

#[cfg(test)]
mod tests {
  use super::super::token::{OperatorType, VariableType};
  use super::Token;
  use super::reverse_polish_solver;
  use crate::FunctionType;
  use crate::tags::Tag;
  #[test]
  fn one_const_token() {
    assert_eq!(
      reverse_polish_solver(
        &vec![Token::Constant(crate::number_from_u64(64))],
        |_, _| Some(crate::number_one()),
        |_| Some(crate::number_one())
      ),
      Some(crate::number_from_u64(64))
    );
  }

  #[test]
  fn multiple_then_subtract_token() {
    assert_eq!(
      reverse_polish_solver(
        &vec![
          Token::Constant(crate::number_from_u64(4)),
          Token::Constant(crate::number_from_u64(4)),
          Token::Constant(crate::number_from_u64(4)),
          Token::Operator(OperatorType::Multiply),
          Token::Operator(OperatorType::Subtract),
        ],
        |_, _| Some(crate::number_one()),
        |_| Some(crate::number_one())
      ),
      Some(crate::number_from_i64(-12))
    );
  }

  #[test]
  fn one_variable_token() {
    assert_eq!(
      reverse_polish_solver(
        &vec![Token::Variable {
          tag: Tag::get_tag(&String::from("test")),
          var_type: VariableType::Value
        }],
        |_, _| Some(crate::number_from_u64(64)),
        |_| Some(crate::number_one())
      ),
      Some(crate::number_from_u64(64))
    );
  }

  #[test]
  fn adding_two_const_token() {
    assert_eq!(
      reverse_polish_solver(
        &vec![
          Token::Constant(crate::number_from_u64(64)),
          Token::Constant(crate::number_from_u64(64)),
          Token::Operator(OperatorType::Add),
        ],
        |_, _| Some(crate::number_one()),
        |_| Some(crate::number_one())
      ),
      Some(crate::number_from_u64(128))
    );
  }

  #[test]
  fn adding_two_variable_token() {
    let tokens = vec![
      Token::Constant(crate::number_from_u64(1)),
      Token::Constant(crate::number_from_u64(26)),
      Token::Constant(crate::number_zero()),
      Token::Operator(OperatorType::Subtract),
      Token::Constant(crate::number_from_u64(8)),
      Token::Function(FunctionType::Max),
      Token::Operator(OperatorType::Add),
      Token::Constant(crate::number_from_u64(128)),
      Token::Function(FunctionType::Max),
    ];
    let val = reverse_polish_solver(&tokens, |_, _| Some(crate::number_from_u64(1360)), |_| Some(crate::number_one()));
    assert_eq!(val, Some(crate::number_from_u64(128)));
  }
}
