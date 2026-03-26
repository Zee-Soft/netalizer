use super::Token;
use super::reverse_polish::reverse_polish_compressor;
use super::token::OperatorType;

// https://en.wikipedia.org/wiki/Order_of_operations#Programming_languages
fn get_operator_precedence(token: &Token) -> u32 {
  match token {
    Token::Operator(operator_type) => match operator_type {
      OperatorType::Not => 2,
      OperatorType::Power => 2,

      OperatorType::Divide => 3,
      OperatorType::Multiply => 3,
      OperatorType::Modulo => 3,

      OperatorType::Add => 4,
      OperatorType::Subtract => 4,

      OperatorType::BitShiftLeft => 5,
      OperatorType::BitShiftRight => 5,

      OperatorType::GreaterThen => 6,
      OperatorType::GreaterThenEqualTo => 6,
      OperatorType::LessThen => 6,
      OperatorType::LessThenEqualTo => 6,

      OperatorType::Equal => 7,
      OperatorType::NotEqual => 7,

      OperatorType::BitwiseAnd => 8,

      OperatorType::BitwiseXor => 9,

      OperatorType::BitwiseOr => 10,

      OperatorType::And => 11,
      OperatorType::Or => 12,

      OperatorType::Comma => 15,
    },
    Token::Function { .. } => 1,
    _ => 0,
  }
}

fn is_left_associativity(operator: &OperatorType) -> bool {
  match operator {
    OperatorType::Or => true,
    OperatorType::And => true,

    OperatorType::Equal => true,
    OperatorType::NotEqual => true,

    OperatorType::GreaterThen => true,
    OperatorType::GreaterThenEqualTo => true,
    OperatorType::LessThen => true,
    OperatorType::LessThenEqualTo => true,

    OperatorType::Add => true,
    OperatorType::Subtract => true,
    OperatorType::Divide => true,
    OperatorType::Multiply => true,
    OperatorType::Modulo => true,

    OperatorType::BitShiftLeft => true,
    OperatorType::BitShiftRight => true,
    OperatorType::BitwiseAnd => true,
    OperatorType::BitwiseXor => true,
    OperatorType::BitwiseOr => true,

    OperatorType::Power => false,
    OperatorType::Not => false,

    OperatorType::Comma => true,
  }
}

fn is_ignored(operator: &OperatorType) -> bool {
  matches!(operator, OperatorType::Comma)
}

pub(super) fn solve_static_expression(tokens: &Vec<Token>) -> Option<Vec<Token>> {
  assert!(!tokens.is_empty());
  reverse_polish_compressor(tokens, |_, _| None, |_| None)
    .map(|x| x.iter().map(|x| Token::Constant(x.clone())).collect())
}

// returns output Reverse polish notation
pub(super) fn shunting_yard_rec(tokens: Vec<Token>) -> Vec<Token> {
  let mut operator_list: Vec<Token> = Vec::new();
  let mut operand_variable_list: Vec<Token> = Vec::new();

  for token in tokens {
    match token.clone() {
      Token::Operator(operator_type) => {
        'operatorLoop: loop {
          if let Some(prev_token) = operator_list.last() {
            let token_precedence = get_operator_precedence(&token);
            let previous_token_precedence = get_operator_precedence(prev_token);
            if (token_precedence > previous_token_precedence
              || (token_precedence == previous_token_precedence
                && is_left_associativity(&operator_type)))
              && !is_ignored(&operator_type)
            {
              operand_variable_list.push(operator_list.pop().unwrap());
              let val = solve_static_expression(&operand_variable_list);
              if let Some(x) = val {
                operand_variable_list = x;
              }

              continue 'operatorLoop;
            }
          }
          break;
        }
        if !is_ignored(&operator_type) {
          operator_list.push(token);
        }
      }
      Token::Function { .. } => operator_list.push(token),
      Token::Constant(_) => operand_variable_list.push(token),
      Token::Variable {
        tag: _,
        var_type: _,
      } => operand_variable_list.push(token),
      Token::State { tag: _ } => operand_variable_list.push(token),
      Token::Tokens(tokens) => operand_variable_list.append(&mut shunting_yard_rec(tokens)),
      Token::ShuntingYard(mut tokens) => operand_variable_list.append(&mut tokens),
    }
  }

  operator_list
    .iter()
    .rev()
    .for_each(|x| operand_variable_list.push(x.clone()));
  let val = solve_static_expression(&operand_variable_list);
  if let Some(x) = val {
    operand_variable_list = x;
  }
  operand_variable_list
}

#[cfg(test)]
mod tests {
  use crate::number_from_i64;
  use crate::number_from_u64;
  use crate::expression::token::FunctionType;

  use super::super::token::OperatorType;
  use super::Token;
  use super::shunting_yard_rec;
  #[test]
  fn multiple_then_subtract_token() {
    let val = shunting_yard_rec(vec![
      Token::Constant(number_from_u64(4)),
      Token::Operator(OperatorType::Subtract),
      Token::Constant(number_from_u64(4)),
      Token::Operator(OperatorType::Multiply),
      Token::Constant(number_from_u64(4)),
    ]);

    assert_eq!(val.len(), 1);
    println!("reached {:?}", val);
    assert_eq!(val, vec![Token::Constant(number_from_i64(-12))]);
  }

  #[test]
  fn multiple_then_and_token() {
    let val = shunting_yard_rec(vec![
      Token::Constant(number_from_u64(4)),
      Token::Operator(OperatorType::And),
      Token::Constant(number_from_u64(4)),
      Token::Operator(OperatorType::Multiply),
      Token::Constant(number_from_u64(4)),
    ]);

    assert_eq!(val.len(), 1);
    println!("reached {:?}", val);
    assert_eq!(val, vec![Token::Constant(number_from_u64(1))]);
  }

  #[test]
  fn function_token() {
    let val = shunting_yard_rec(vec![
      Token::Function(FunctionType::Min),
      Token::Tokens(vec![
        Token::Constant(number_from_u64(4)),
        Token::Constant(number_from_u64(2)),
      ]),
    ]);

    assert_eq!(val.len(), 1);
    println!("reached {:?}", val);
    assert_eq!(val, vec![Token::Constant(number_from_u64(2))]);
  }

  #[test]
  fn min_token() {
    let val = shunting_yard_rec(vec![
      Token::Constant(number_from_u64(4)),
      Token::Function(FunctionType::Min),
      Token::Constant(number_from_u64(2)),
    ]);

    assert_eq!(val.len(), 1);
    assert_eq!(val, vec![Token::Constant(number_from_u64(2))]);
    println!("reached {:?}", val);
    //assert!(matches!(val.last().unwrap().clone(), Token::Constant(64.0)));
  }
}
