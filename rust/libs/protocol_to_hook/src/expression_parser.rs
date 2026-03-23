//! Compiles ANDF expression strings into `binary_parser::Expression` objects.
//!
//! Expressions appear in YAML as `expression`, `length`, `start`, `enable`, etc.
//! They support arithmetic, comparison, logical, and bitwise operators, as well as
//! field references (`eth.type`), caret notation (`^.hdr_len`), state tag constants
//! (`#Ethercat_CMD_APRD`), and property suffixes (`:length`, `:start`, `:end`).
//!
//! ## Pipeline
//!
//! ```text
//! ExpressionValue → match type → if String → regex tokenize → recursive descent → Expression
//!                               if Int/Float → Constant
//! ```

use std::collections::HashMap;

use regex::Regex;

use crate::serde_decoding::ExpressionValue;
use binary_parser::{Expression, FunctionType, OperatorType, Tag, Token, VariableType};

/// Compiles an optional expression, returning `Constant(0.0)` if `None`.
pub fn gen_expression_option(
  expression: &Option<ExpressionValue>,
  states: &HashMap<String, u64>,
  variable_tag: &str,
) -> Expression {
  expression.as_ref().map_or(Expression::Constant(0.0), |f| {
    gen_expression(f, states, variable_tag)
  })
}

/// Compiles an ExpressionValue into an executable Expression.
/// - Integer/Float → Constant
/// - String → tokenize and parse into RPN token array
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

/// Tokenizes and parses a string expression into an Expression.
///
/// Steps:
/// 1. Regex extracts all tokens from the string (operators, literals, variable refs)
/// 2. `rec_expression` handles parenthesized sub-expressions recursively
/// 3. Each token string is converted to a binary_parser Token
///
/// The regex patterns are ordered by priority: hex/binary/octal before decimal
/// to prevent `0x800` from being tokenized as `0`, `x`, `800`.
fn expression_from_str(
  value: &str,
  states: &HashMap<String, u64>,
  variable_tag: &str,
) -> Expression {
  let re = Regex::new(
    format!(
      "({})",
      [
        r"0x[0-9a-fA-F]+",  // Hex literals (must be before decimal)
        r"0b[01]+",          // Binary literals
        r"0o[0-7]+",         // Octal literals
        r"-?\d+(\.\d+)?",   // Decimal integers and floats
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
        r"#[a-zA-Z_\d-]+",                                   // State tag refs (#Ethercat_CMD_APRD)
        r"(?:\^\.)*[a-zA-Z_][a-zA-Z_\d\.]*(?::[a-zA-Z]+)?",  // Variable refs (eth.type, ^.hdr_len, var:length)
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

/// Recursive descent parser for parenthesized expressions.
/// Returns the token list and how many input tokens were consumed.
/// When `(` is encountered, recurses into a sub-expression wrapped in `Token::Tokens`.
fn rec_expression(
  vec: &[&str],
  states: &HashMap<String, u64>,
  variable_tag: &str,
) -> (Vec<Token>, usize) {
  let mut index = 0;
  let mut tokens = vec![];
  while index < vec.len() {
    if vec[index].starts_with('(') {
      // Recurse into parenthesized sub-expression
      let (vec, size) = rec_expression(&vec[index + 1..], states, variable_tag);
      tokens.push(Token::Tokens(vec));
      index += size + 1;
    } else if vec[index].starts_with(')') {
      // End of sub-expression — return to caller
      return (tokens, index + 1);
    } else {
      tokens.push(token_from_str(vec[index], states, variable_tag));
      index += 1;
    }
  }
  return (tokens, index);
}

/// Converts a single token string into a binary_parser Token.
/// Handles operators, functions, numeric literals (hex/bin/oct/dec),
/// state tag references (#name), and variable references (with caret/suffix support).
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

      let number = Regex::new(r"^-?\d+(\.\d+)?").unwrap();
      if number.is_match(value) {
        return Token::Constant(value.parse::<f64>().unwrap());
      }

      // State tag reference: #Ethercat_CMD_APRD → look up numeric value in states map
      if value.starts_with('#') {
        return Token::Constant(states.get(&value[1..]).unwrap_or(&0).clone() as f64);
      }

      // Variable reference with optional :suffix (e.g. "eth.type", "var:length", "^.hdr_len:start")
      let mut split = value.split(':');
      let mut first = split.next().unwrap();    // Variable path
      let second = split.next().unwrap_or("value"); // Property suffix (default: value)

      // Resolve caret notation: each ^. pops one segment from the current tag path.
      // Example: tag_path="ipv4.flags", "^.hdr_len" → pop "flags" → "ipv4.hdr_len"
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
