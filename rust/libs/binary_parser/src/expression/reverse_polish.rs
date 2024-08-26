use super::token::{OperatorType, VariableType};
use super::Number;
use super::Token;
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
    return Some(stack.last()?.clone());
  } else {
    return None;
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
  let mut stack: Vec<Number> = Vec::new();
  stack.reserve((tokens.len() / 2) + 1);

  for token in tokens {
    match token {
      Token::Operator { operator_type } => {
        let rhs = stack.pop();
        let lhs = stack.pop();
        match operator_type {
          OperatorType::Add => stack.push(lhs? + rhs?),
          OperatorType::Subtract => stack.push(lhs? - rhs?),
          OperatorType::Divide => stack.push(lhs? / rhs?),
          OperatorType::Multiply => stack.push(lhs? * rhs?),
          OperatorType::Power => stack.push(Number::powf(lhs?, rhs?)),

          OperatorType::Equal => stack.push(if lhs? == rhs? { 1.0 } else { 0.0 }),
          OperatorType::NotEqual => stack.push(if lhs? != rhs? { 1.0 } else { 0.0 }),

          OperatorType::GreaterThen => stack.push(if lhs? > rhs? { 1.0 } else { 0.0 }),
          OperatorType::GreaterThenEqualTo => stack.push(if lhs? >= rhs? { 1.0 } else { 0.0 }),
          OperatorType::LessThen => stack.push(if lhs? < rhs? { 1.0 } else { 0.0 }),
          OperatorType::LessThenEqualTo => stack.push(if lhs? <= rhs? { 1.0 } else { 0.0 }),

          OperatorType::Or => stack.push(if lhs? != 0.0 || rhs? != 0.0 { 1.0 } else { 0.0 }),
          OperatorType::And => stack.push(if lhs? != 0.0 && rhs? != 0.0 { 1.0 } else { 0.0 }),
          OperatorType::Not => {
            stack.push(lhs?);
            stack.push(if rhs? == 0.0 { 1.0 } else { 0.0 })
          }

          OperatorType::BitwiseAnd => stack.push(((lhs? as u64) & (rhs? as u64)) as f64),
          OperatorType::BitwiseOr => stack.push(((lhs? as u64) | (rhs? as u64)) as f64),
          OperatorType::BitwiseXor => stack.push(((lhs? as u64) ^ (rhs? as u64)) as f64),

          OperatorType::BitShiftLeft => stack.push(((lhs? as u64) << (rhs? as u64)) as f64),
          OperatorType::BitShiftRight => stack.push(((lhs? as u64) >> (rhs? as u64)) as f64),

          OperatorType::Comma => {}
        }
      }
      Token::Function { function_type } => match function_type {
        FunctionType::Max => {
          let val1 = stack.pop();
          let val2 = stack.pop();
          stack.push(val1?.max(val2?))
        }
        FunctionType::Min => {
          let val1 = stack.pop();
          let val2 = stack.pop();
          stack.push(val1?.min(val2?))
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
      _ => assert!(false),
    }
  }

  Some(stack)
}

#[cfg(test)]
mod tests {
  use super::super::token::{OperatorType, VariableType};
  use super::reverse_polish_solver;
  use super::Token;
  use crate::tags::Tag;
  use crate::FunctionType;
  #[test]
  fn one_const_token() {
    assert_eq!(
      reverse_polish_solver(
        &vec![Token::Constant(64.0)],
        |_, _| Some(1.0),
        |_| Some(1.0)
      ),
      Some(64.0)
    );
  }

  #[test]
  fn multiple_then_subtract_token() {
    assert_eq!(
      reverse_polish_solver(
        &vec![
          Token::Constant(4.0),
          Token::Constant(4.0),
          Token::Constant(4.0),
          Token::Operator {
            operator_type: OperatorType::Multiply
          },
          Token::Operator {
            operator_type: OperatorType::Subtract
          },
        ],
        |_, _| Some(1.0),
        |_| Some(1.0)
      ),
      Some(-12.0)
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
        |_, _| Some(64.0),
        |_| Some(1.0)
      ),
      Some(64.0)
    );
  }

  #[test]
  fn adding_two_const_token() {
    assert_eq!(
      reverse_polish_solver(
        &vec![
          Token::Constant(64.0),
          Token::Constant(64.0),
          Token::Operator {
            operator_type: OperatorType::Add
          }
        ],
        |_, _| Some(1.0),
        |_| Some(1.0)
      ),
      Some(128.0)
    );
  }

  #[test]
  fn adding_two_variable_token() {
    let tokens = vec![
      Token::Variable {
        tag: Tag::get_tag("parser.main"),
        var_type: VariableType::Length,
      },
      Token::Constant(8.0),
      Token::Constant(1.0),
      Token::Constant(26.0),
      Token::Constant(0.0),
      Token::Operator {
        operator_type: OperatorType::Subtract,
      },
      Token::Constant(8.0),
      Token::Function {
        function_type: FunctionType::Max,
      },
      Token::Operator {
        operator_type: OperatorType::Add,
      },
      Token::Constant(128.0),
      Token::Function {
        function_type: FunctionType::Max,
      },
    ];
    let val = reverse_polish_solver(&tokens, |_, _| Some(1360.0), |_| Some(1.0));
    assert_eq!(val, Some(128.0));
  }
}
