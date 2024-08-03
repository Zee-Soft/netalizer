use regex::Regex;

use crate::serde_decoding::ExpressionValue;
use binary_parser::{Expression, FunctionType, OperatorType, Tag, Token, VariableType};

pub fn gen_expression_option(expression: &Option<ExpressionValue>) -> Expression {
  expression
    .as_ref()
    .map_or(Expression::Constant(0.0), gen_expression)
}

pub fn gen_expression(expression: &ExpressionValue) -> Expression {
  match expression {
    ExpressionValue::Float(float) => Expression::Constant(float.clone()),
    ExpressionValue::Integer(int) => Expression::Constant(int.clone() as f64),
    ExpressionValue::String(string) => expression_from_str(string.as_str()),
  }
}

fn rec_expression(vec: &[&str]) -> (Vec<Token>, usize) {
  let mut index = 0;
  let mut tokens = vec![];
  while index < vec.len() {
    if vec[index].starts_with('(') {
      let (vec, size) = rec_expression(&vec[index + 1..]);
      tokens.push(Token::Tokens(vec));
      index += size + 1;
    } else if vec[index].starts_with(')') {
      return (tokens, index + 1);
    } else {
      tokens.push(token_from_str(vec[index]));
      index += 1;
    }
  }
  return (tokens, index);
}

fn expression_from_str(value: &str) -> Expression {
  let tokens = value
    .split_whitespace()
    .filter(|x| !x.is_empty())
    .collect::<Vec<&str>>();

  Expression::new(rec_expression(&tokens[..]).0)
}

fn token_from_str(value: &str) -> Token {
  match value {
    "+" => Token::Operator {
      operator_type: OperatorType::Add,
    },
    "-" => Token::Operator {
      operator_type: OperatorType::Subtract,
    },
    "*" => Token::Operator {
      operator_type: OperatorType::Multiply,
    },
    "/" => Token::Operator {
      operator_type: OperatorType::Divide,
    },
    "**" => Token::Operator {
      operator_type: OperatorType::Power,
    },
    "==" => Token::Operator {
      operator_type: OperatorType::Equal,
    },
    "!=" => Token::Operator {
      operator_type: OperatorType::NotEqual,
    },
    ">" => Token::Operator {
      operator_type: OperatorType::GreaterThen,
    },
    ">=" => Token::Operator {
      operator_type: OperatorType::GreaterThenEqualTo,
    },
    "<" => Token::Operator {
      operator_type: OperatorType::LessThen,
    },
    "<=" => Token::Operator {
      operator_type: OperatorType::LessThenEqualTo,
    },
    "&&" => Token::Operator {
      operator_type: OperatorType::And,
    },
    "!" => Token::Operator {
      operator_type: OperatorType::Not,
    },
    "||" => Token::Operator {
      operator_type: OperatorType::Or,
    },
    "&" => Token::Operator {
      operator_type: OperatorType::BitwiseAnd,
    },
    "|" => Token::Operator {
      operator_type: OperatorType::BitwiseOr,
    },
    "^" => Token::Operator {
      operator_type: OperatorType::BitwiseXor,
    },
    "<<" => Token::Operator {
      operator_type: OperatorType::BitShiftLeft,
    },
    ">>" => Token::Operator {
      operator_type: OperatorType::BitShiftRight,
    },
    "," => Token::Operator {
      operator_type: OperatorType::Comma,
    },
    "max" => Token::Function {
      function_type: FunctionType::Max,
    },
    "min" => Token::Function {
      function_type: FunctionType::Min,
    },
    _ => {
      let number = Regex::new(r"^\d+(\.\d+)?").unwrap();
      if number.is_match(value) {
        return Token::Constant(value.parse::<f64>().unwrap());
      }

      let hex = Regex::new(r"^0x[0-9a-fA-F]+").unwrap();
      if hex.is_match(value) {
        return Token::Constant(i64::from_str_radix(&value[2..], 16).unwrap() as f64);
      }

      let binary = Regex::new(r"^0b[01]+").unwrap();
      if binary.is_match(value) {
        return Token::Constant(i64::from_str_radix(&value[2..], 2).unwrap() as f64);
      }

      let octal = Regex::new(r"^0o[0-7]+").unwrap();
      if octal.is_match(value) {
        return Token::Constant(i64::from_str_radix(&value[2..], 8).unwrap() as f64);
      }

      if value.starts_with('#') {
        return Token::Constant(0.0);
      }

      let mut split = value.split(':');
      let first = split.next().unwrap();
      let second = split.next().unwrap();
      if second.is_empty() {
        return Token::Variable {
          tag: Tag::get_tag(first),
          var_type: VariableType::Value,
        };
      } else {
        return Token::Variable {
          tag: Tag::get_tag(first),
          var_type: match second {
            "start" => VariableType::Start,
            "end" => VariableType::End,
            "length" => VariableType::Length,
            _ => VariableType::Value,
          },
        };
      }
    }
  }
}
