mod reverse_polish;
mod shunting_yard;
mod token;

use regex::Regex;
use std::sync::LazyLock;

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
use std::collections::HashMap;

impl Debug for Expression {
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    match self {
      Expression::Constant(x) => write!(f, "{}", x),
      Expression::Variable(x) => write!(f, "{:?}", x),
    }
  }
}

static EXPRESSION_RE: LazyLock<Regex> = LazyLock::new(|| {
  Regex::new(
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
  .unwrap()
});

static NUMBER_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^-?\d+(\.\d+)?").unwrap());
static HEX_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^0x[0-9a-fA-F]+").unwrap());
static BINARY_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^0b[01]+").unwrap());
static OCTAL_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^0o[0-7]+").unwrap());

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

  pub fn from(value: &str, states: &HashMap<String, u64>, variable_tag: &str) -> Expression {
    let tokens = EXPRESSION_RE
      .find_iter(value)
      .map(|mat| mat.as_str())
      .collect::<Vec<&str>>();

    Expression::new(Self::rec_expression(&tokens[..], states, variable_tag).0)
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
        let (vec, size) = Self::rec_expression(&vec[index + 1..], states, variable_tag);
        tokens.push(Token::Tokens(vec));
        index += size + 1;
      } else if vec[index].starts_with(')') {
        return (tokens, index + 1);
      } else {
        tokens.push(Self::token_from_str(vec[index], states, variable_tag));
        index += 1;
      }
    }
    return (tokens, index);
  }

  fn token_from_str(value: &str, states: &HashMap<String, u64>, variable_tag: &str) -> Token {
    match value {
      "+" => Token::Operator(OperatorType::Add),
      "-" => Token::Operator(OperatorType::Subtract),
      "*" => Token::Operator(OperatorType::Multiply),
      "/" => Token::Operator(OperatorType::Divide),
      "**" => Token::Operator(OperatorType::Power),
      "==" => Token::Operator(OperatorType::Equal),
      "!=" => Token::Operator(OperatorType::NotEqual),
      ">" => Token::Operator(OperatorType::GreaterThen),
      ">=" => Token::Operator(OperatorType::GreaterThenEqualTo),
      "<" => Token::Operator(OperatorType::LessThen),
      "<=" => Token::Operator(OperatorType::LessThenEqualTo),
      "&&" => Token::Operator(OperatorType::And),
      "!" => Token::Operator(OperatorType::Not),
      "||" => Token::Operator(OperatorType::Or),
      "&" => Token::Operator(OperatorType::BitwiseAnd),
      "|" => Token::Operator(OperatorType::BitwiseOr),
      "^" => Token::Operator(OperatorType::BitwiseXor),
      "<<" => Token::Operator(OperatorType::BitShiftLeft),
      ">>" => Token::Operator(OperatorType::BitShiftRight),
      "," => Token::Operator(OperatorType::Comma),
      "max" => Token::Function(FunctionType::Max),
      "min" => Token::Function(FunctionType::Min),
      _ => {
        if NUMBER_RE.is_match(value) {
          return Token::Constant(value.parse::<f64>().unwrap());
        }

        if HEX_RE.is_match(value) {
          return Token::Constant(i64::from_str_radix(&value[2..], 16).unwrap() as f64);
        }

        if BINARY_RE.is_match(value) {
          return Token::Constant(i64::from_str_radix(&value[2..], 2).unwrap() as f64);
        }

        if OCTAL_RE.is_match(value) {
          return Token::Constant(i64::from_str_radix(&value[2..], 8).unwrap() as f64);
        }

        if value.starts_with('#') {
          return Token::Constant(states.get(&value[1..]).unwrap_or(&0).clone() as f64);
        }

        let mut split = value.split(':');
        let mut first = split.next().unwrap();
        let second = split.next().unwrap_or("value");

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
    let ex = vec![
      self.get_tokens(),
      Token::Operator(operator_type),
      expression.get_tokens(),
    ];
    Expression::new(ex)
  }

  pub fn add(self, expression: &Expression) -> Self {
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
