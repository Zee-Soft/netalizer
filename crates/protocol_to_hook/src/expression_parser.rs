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
use std::sync::LazyLock;

use anyhow::{Result, anyhow};
use regex::Regex;

use crate::serde_decoding::ExpressionValue;
use binary_parser::{
  Expression, FunctionType, OperatorType, Tag, Token, VariableType, number_from_i64,
  number_from_str, number_from_u64, number_zero,
};

static TOKENIZER_RE: LazyLock<Regex> = LazyLock::new(|| {
  Regex::new(&format!(
    "({})",
    [
      r"0x[0-9a-fA-F]+",
      r"0b[01]+",
      r"0o[0-7]+",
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
      // Variable / state references must come BEFORE the bare `\^` operator,
      // otherwise `^.hdr_len` is greedily split into `^` (XOR) + `.` + `hdr_len`
      // by leftmost-first alternation, dropping the parent-scope qualifier.
      r"#[a-zA-Z_\d-]+",
      r"(?:\^\.)*[a-zA-Z_][a-zA-Z_\d\.]*(?::[a-zA-Z]+)?",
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
      r"%",
      r">",
      r"<",
    ]
    .join("|")
  ))
  .unwrap()
});

/// Compiles an optional expression, returning `Constant(0)` if `None`.
pub fn gen_expression_option(
  expression: &Option<ExpressionValue>,
  states: &HashMap<String, u64>,
  variable_tag: &str,
) -> Expression {
  expression
    .as_ref()
    .map_or(Expression::Constant(number_zero()), |f| {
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
    ExpressionValue::Float(float) => {
      Expression::Constant(number_from_str(&float.to_string()).unwrap_or_else(number_zero))
    }
    ExpressionValue::Integer(int) => Expression::Constant(number_from_u64(*int)),
    ExpressionValue::String(string) => expression_from_str(string.as_str(), states, variable_tag),
  }
}

pub fn validate_expression(
  expression: &ExpressionValue,
  states: &HashMap<String, u64>,
  variable_tag: &str,
) -> Result<()> {
  match expression {
    ExpressionValue::Float(_) | ExpressionValue::Integer(_) => Ok(()),
    ExpressionValue::String(string) => {
      validate_expression_from_str(string.as_str(), states, variable_tag)
    }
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
  let tokens = TOKENIZER_RE
    .find_iter(value)
    .map(|mat| mat.as_str())
    .collect::<Vec<&str>>();

  Expression::new(rec_expression(&tokens[..], states, variable_tag).0)
}

fn validate_expression_from_str(
  value: &str,
  states: &HashMap<String, u64>,
  variable_tag: &str,
) -> Result<()> {
  if value.trim().is_empty() {
    return Ok(());
  }

  let token_strings = tokenize_expression(value)?;
  let (tokens, consumed) = rec_expression_checked(&token_strings[..], states, variable_tag, false)?;

  if consumed != token_strings.len() {
    return Err(anyhow!("Invalid expression syntax"));
  }

  validate_expression_shape(&Expression::new(tokens))
}

fn tokenize_expression(value: &str) -> Result<Vec<&str>> {
  let mut tokens = Vec::new();
  let mut position = 0;

  for mat in TOKENIZER_RE.find_iter(value) {
    if !value[position..mat.start()]
      .chars()
      .all(char::is_whitespace)
    {
      return Err(anyhow!(
        "Invalid token near '{}'",
        value[position..mat.start()].trim()
      ));
    }

    tokens.push(mat.as_str());
    position = mat.end();
  }

  if !value[position..].chars().all(char::is_whitespace) {
    return Err(anyhow!("Invalid token near '{}'", value[position..].trim()));
  }

  Ok(tokens)
}

fn rec_expression_checked(
  vec: &[&str],
  states: &HashMap<String, u64>,
  variable_tag: &str,
  in_group: bool,
) -> Result<(Vec<Token>, usize)> {
  let mut index = 0;
  let mut tokens = vec![];
  while index < vec.len() {
    if vec[index].starts_with('(') {
      let (sub_tokens, size) =
        rec_expression_checked(&vec[index + 1..], states, variable_tag, true)?;
      tokens.push(Token::Tokens(sub_tokens));
      index += size + 1;
    } else if vec[index].starts_with(')') {
      if in_group {
        return Ok((tokens, index + 1));
      }

      return Err(anyhow!("Unexpected ')'"));
    } else {
      tokens.push(token_from_str(vec[index], states, variable_tag));
      index += 1;
    }
  }

  if in_group {
    return Err(anyhow!("Missing ')'"));
  }

  Ok((tokens, index))
}

fn validate_expression_shape(expression: &Expression) -> Result<()> {
  match expression {
    Expression::Constant(_) => Ok(()),
    Expression::Variable(tokens) => {
      let mut stack_depth = 0usize;

      for token in tokens {
        match token {
          Token::Constant(_) | Token::Variable { .. } | Token::State { .. } => {
            stack_depth += 1;
          }
          Token::Function(FunctionType::Max | FunctionType::Min) => {
            if stack_depth < 2 {
              return Err(anyhow!("Invalid expression syntax"));
            }

            stack_depth -= 1;
          }
          Token::Operator(OperatorType::Not) => {
            if stack_depth < 1 {
              return Err(anyhow!("Invalid expression syntax"));
            }
          }
          Token::Operator(OperatorType::Comma) => {}
          Token::Operator(_) => {
            if stack_depth < 2 {
              return Err(anyhow!("Invalid expression syntax"));
            }

            stack_depth -= 1;
          }
          Token::Tokens(_) | Token::ShuntingYard(_) => {
            return Err(anyhow!("Invalid expression syntax"));
          }
        }
      }

      if stack_depth == 1 {
        Ok(())
      } else {
        Err(anyhow!("Invalid expression syntax"))
      }
    }
  }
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
  (tokens, index)
}

/// Converts a single token string into a binary_parser Token.
/// Handles operators, functions, numeric literals (hex/bin/oct/dec),
/// state tag references (#name), and variable references (with caret/suffix support).
fn token_from_str(value: &str, states: &HashMap<String, u64>, variable_tag: &str) -> Token {
  fn parse_number_token(value: &str) -> Result<Token> {
    if let Some(value) = value.strip_prefix("0x") {
      return Ok(Token::Constant(number_from_i64(i64::from_str_radix(
        value, 16,
      )?)));
    }
    if let Some(value) = value.strip_prefix("0b") {
      return Ok(Token::Constant(number_from_i64(i64::from_str_radix(
        value, 2,
      )?)));
    }
    if let Some(value) = value.strip_prefix("0o") {
      return Ok(Token::Constant(number_from_i64(i64::from_str_radix(
        value, 8,
      )?)));
    }

    number_from_str(value)
      .map(Token::Constant)
      .ok_or_else(|| anyhow!("invalid numeric token: {value}"))
  }

  match value {
    "+" => Token::Operator(OperatorType::Add),
    "-" => Token::Operator(OperatorType::Subtract),
    "*" => Token::Operator(OperatorType::Multiply),
    "/" => Token::Operator(OperatorType::Divide),
    "%" => Token::Operator(OperatorType::Modulo),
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
      if let Ok(token) = parse_number_token(value) {
        return token;
      }

      // State tag reference: #Ethercat_CMD_APRD → look up numeric value in states map
      if let Some(value) = value.strip_prefix('#') {
        return Token::Constant(number_from_u64(*states.get(value).unwrap_or(&0)));
      }

      // Variable reference with optional :suffix (e.g. "eth.type", "var:length", "^.hdr_len:start")
      let mut split = value.split(':');
      let mut first = split.next().unwrap(); // Variable path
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
        let mut parts: Vec<&str> = variable_tag.split('.').collect();
        parts.truncate(parts.len().saturating_sub(pop_count));
        format!("{}.{}", parts.join("."), first)
      } else {
        first.to_string()
      };

      first = a.as_str();

      if second.is_empty() {
        Token::Variable {
          tag: Tag::get_tag(first),
          var_type: VariableType::Value,
        }
      } else {
        Token::Variable {
          tag: Tag::get_tag(first),
          var_type: match second {
            "start" => VariableType::Start,
            "end" => VariableType::End,
            "length" => VariableType::Length,
            _ => VariableType::Value,
          },
        }
      }
    }
  }
}

#[cfg(test)]
mod tests {
  use std::collections::HashMap;

  use super::*;

  #[test]
  fn validation_rejects_trailing_operator() {
    assert!(
      validate_expression(
        &ExpressionValue::String("udp.dst_port == &&".to_string()),
        &HashMap::new(),
        ""
      )
      .is_err()
    );
  }

  #[test]
  fn validation_rejects_unknown_token() {
    assert!(
      validate_expression(
        &ExpressionValue::String("udp.dst_port ? 1".to_string()),
        &HashMap::new(),
        ""
      )
      .is_err()
    );
  }

  #[test]
  fn validation_rejects_unbalanced_parentheses() {
    assert!(
      validate_expression(
        &ExpressionValue::String("(udp.dst_port == 1".to_string()),
        &HashMap::new(),
        ""
      )
      .is_err()
    );
  }

  #[test]
  fn validation_accepts_valid_logical_expression() {
    assert!(
      validate_expression(
        &ExpressionValue::String("udp.dst_port == 1 && !tcp.flags.syn".to_string()),
        &HashMap::new(),
        ""
      )
      .is_ok()
    );
  }

  /// Regression: `^.hdr_len` MUST be tokenized as a single parent-scope variable
  /// reference and resolve to `<parent>.hdr_len`. A previous regex ordering bug
  /// caused leftmost-first alternation to match the bare `\^` (BitwiseXor) operator
  /// first, splitting `^.hdr_len` into `^` + `hdr_len` and dropping the parent
  /// qualifier — silently breaking length expressions like
  /// `eth.payload:length - ^.hdr_len * 4 * 8` for IPv4 (and any other parent-scope
  /// length resolution).
  #[test]
  fn caret_parent_scope_resolves_to_parent_qualified_tag() {
    let expr = gen_expression(
      &ExpressionValue::String("^.hdr_len".to_string()),
      &HashMap::new(),
      "ipv4.payload",
    );

    // Pretend we're solving with hdr_len=5. The variable callback should be
    // invoked for the FULL "ipv4.hdr_len" tag, not for bare "hdr_len".
    let requested = std::cell::RefCell::new(Vec::<String>::new());
    let result = expr.solve(
      |tag, _| {
        requested.borrow_mut().push(tag.get_name().to_string());
        Some(number_from_u64(5))
      },
      |_| None,
    );

    assert_eq!(
      requested.into_inner(),
      vec!["ipv4.hdr_len".to_string()],
      "^.hdr_len from variable_tag=ipv4.payload must resolve to ipv4.hdr_len"
    );
    assert!(result.is_some());
  }

  /// Regression: composite length expression as used by IPv4 Payload —
  /// `eth.payload:length - ^.hdr_len * 4 * 8` — must resolve at runtime when
  /// both `eth.payload:length` and `<parent>.hdr_len` are available.
  #[test]
  fn ipv4_payload_length_expression_resolves() {
    let expr = gen_expression(
      &ExpressionValue::String("eth.payload:length - ^.hdr_len * 4 * 8".to_string()),
      &HashMap::new(),
      "ipv4.payload",
    );

    let result = expr.solve(
      |tag, var_type| match (tag.get_name(), var_type) {
        ("eth.payload", VariableType::Length) => Some(number_from_u64(2312)),
        ("ipv4.hdr_len", VariableType::Value) => Some(number_from_u64(5)),
        _ => None,
      },
      |_| None,
    );

    // 2312 - 5*4*8 = 2312 - 160 = 2152
    assert_eq!(result, Some(number_from_u64(2152)));
  }
}
