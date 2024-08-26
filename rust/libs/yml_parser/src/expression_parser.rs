use std::collections::HashMap;

use regex::Regex;

use crate::serde_decoding::ExpressionValue;
use binary_parser::{Expression, FunctionType, OperatorType, Tag, Token, VariableType};

pub fn gen_expression_option(
  expression: &Option<ExpressionValue>,
  states: &HashMap<String, u64>,
  variable_tag: &str,
) -> Expression {
  expression.as_ref().map_or(Expression::Constant(0.0), |f| {
    gen_expression(f, states, variable_tag)
  })
}

pub fn gen_expression(
  expression: &ExpressionValue,
  states: &HashMap<String, u64>,
  variable_tag: &str,
) -> Expression {
  match expression {
    ExpressionValue::Float(float) => Expression::Constant(float.clone()),
    ExpressionValue::Integer(int) => Expression::Constant(int.clone() as f64),
    ExpressionValue::String(string) => expression_from_str(string.as_str(), states, variable_tag),
  }
}

fn expression_from_str(
  value: &str,
  states: &HashMap<String, u64>,
  variable_tag: &str,
) -> Expression {
  let re = Regex::new(
    format!(
      "({})",
      [
        r"-?\d+(\.\d+)?",
        r"==",
        r"!=",
        r">=",
        r"<=",
        r"\*\*",
        r"&&",
        r"\|\|",
        r">>",
        r"<<",
        r"min",
        r"max",
        r",",
        r"\^",
        r"\|",
        r"&",
        r"!",
        r"\(",
        r"\)",
        r"\+",
        r"\-",
        r"\*",
        r"/",
        r">",
        r"<",
        r"#[a-zA-Z_\d-]+",
        r"0x[0-9a-fA-F]+",
        r"0b[01]+",
        r"0o[0-7]+",
        r"(?:\^\.)*[a-zA-Z\.]+(?::[a-zA-Z]+)?",
      ]
      .join("|")
    )
    .as_str(),
  )
  .unwrap();

  let tokens = re
    .find_iter(value)
    .map(|mat| mat.as_str())
    .collect::<Vec<&str>>();

  Expression::new(rec_expression(&tokens[..], states, variable_tag).0)
}

fn rec_expression(
  vec: &[&str],
  states: &HashMap<String, u64>,
  variable_tag: &str,
) -> (Vec<Token>, usize) {
  let mut index = 0;
  let mut tokens = vec![];
  while index < vec.len() {
    if vec[index].starts_with('(') {
      let (vec, size) = rec_expression(&vec[index + 1..], states, variable_tag);
      tokens.push(Token::Tokens(vec));
      index += size + 1;
    } else if vec[index].starts_with(')') {
      return (tokens, index + 1);
    } else {
      tokens.push(token_from_str(vec[index], states, variable_tag));
      index += 1;
    }
  }
  return (tokens, index);
}

fn token_from_str(value: &str, states: &HashMap<String, u64>, variable_tag: &str) -> Token {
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
      let number = Regex::new(r"^-?\d+(\.\d+)?").unwrap();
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
        return Token::Constant(states.get(&value[1..]).unwrap_or(&0).clone() as f64);
      }

      let mut split = value.split(':');
      let mut first = split.next().unwrap();
      let second = split.next().unwrap();

      let mut pop_count = 0;
      loop {
        if first.starts_with("^.") {
          first = &first[2..];
          pop_count += 1;
        } else {
          break;
        }
      }

      let a = if pop_count > 0 {
        let tag = variable_tag
          .split(".")
          .take(variable_tag.split(".").count() - pop_count)
          .collect::<Vec<&str>>();

        format!("{}.{}", tag.join("."), first)
      } else {
        first.to_string()
      };

      first = a.as_str();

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
