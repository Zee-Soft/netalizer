mod serde_decoding;
// mod decoding;

use regex::Regex;

use std::{borrow::Borrow, collections::HashMap, rc::Rc};

use binary_parser::{
  Endianess, Expression, FunctionType, GroupVariable, NextSegment, OperatorType, RawVariable,
  StateEncoded, StaticSchema, StaticSchemaBuilder, Tag, Token, Variable, VariableType,
};
use serde_decoding::{Decoding, DecodingSchema, ExpressionValue, Field, ProtocolFile, VariableVal};

pub fn gen_protocol_from_yml(yml: String) -> Result<ProtocolFile, serde_yaml::Error> {
  let protocol: ProtocolFile = serde_yaml::from_str(&yml)?;
  Ok(protocol)
}

pub fn gen_schema_from_protocol(protocol: ProtocolFile) {
  let version = protocol.version;

  let template = protocol.template;
  let variables = protocol.variable.unwrap_or(HashMap::new());
  let decoding = protocol.decodings.unwrap_or(HashMap::new());
  let hooks = protocol.hooks.unwrap_or(Vec::new());
}

enum DecodingSchemaTypes {
  Single(Rc<DecodingSchema>),
  Multiple(Vec<Rc<DecodingSchema>>),
}

pub fn get_segment_recur(
  decoding: DecodingSchemaTypes,
  decodings_lookup: &HashMap<String, Rc<DecodingSchema>>,
  next_segment: Option<Rc<NextSegment>>,
) -> Option<Rc<NextSegment>> {
  let str_to_tag = |x: String| Tag::get_tag(&x);
  let str_ref_to_tag = |x: &String| Tag::get_tag(x);

  match decoding {
    DecodingSchemaTypes::Single(decoding) => match decoding.borrow() {
      DecodingSchema::Field(field) => match field {
        Field::Group(group) => {
          let end_group = NextSegment::GroupEnd { next_segment };

          let end_group_rc = Rc::new(end_group);
          let start_group = NextSegment::GroupStart {
            group: Rc::new(GroupVariable::new(
              Rc::new(
                group
                  .aliases
                  .map_or(vec![], |x| x.iter().map(str_ref_to_tag).collect()),
              ),
              group.tag.map_or_else(
                || group.name.map_or(Tag::get_tag(""), str_to_tag),
                str_to_tag,
              ),
              group
                .start
                .map_or(None, |x| Some(Rc::new(gen_expression(x)))),
            )),
            next_segment: get_segment_recur(
              DecodingSchemaTypes::Multiple(group.fields),
              decodings_lookup,
              Some(end_group_rc),
            )
            .unwrap_or(end_group_rc),
          };
          Some(end_group_rc)
        }
        Field::ElseIf(else_if) => else_if
          .expression
          .iter()
          .rev()
          .fold(next_segment, |acc, ex| {
            let decoding = match ex.decoding {
              Decoding::Name(name) => decodings_lookup.get(&name)?.clone(),
              Decoding::Inline(inline) => inline.clone(),
            };
            let decoding =
              get_segment_recur(DecodingSchemaTypes::Single(decoding), decodings_lookup, acc);

            match decoding {
              Some(next_segment) => Some(Rc::new(NextSegment::If {
                expression: Rc::new(gen_expression(ex.expression)),
                if_true_segment: next_segment,
                if_false_segment: acc,
              })),
              None => next_segment,
            }
          }),
        Field::Hook(hook) => Some(Rc::new(NextSegment::Hook {
          hook: hook.tag.map_or_else(
            || hook.name.map_or(Tag::get_tag(""), str_to_tag),
            str_to_tag,
          ),
          variable: Rc::new(RawVariable::new(
            Rc::new(
              hook
                .aliases
                .map_or(vec![], |x| x.iter().map(str_ref_to_tag).collect()),
            ),
            hook.tag.map_or_else(
              || hook.name.map_or(Tag::get_tag(""), str_to_tag),
              str_to_tag,
            ),
            Endianess::BigEndian,
            Rc::new(Expression::Constant(0.0)),
            Rc::new(gen_expression_option(hook.length)),
          )),
          next_segment: next_segment,
        })),
        Field::Switch(switch) => {
          let mut cases: std::collections::HashMap<i64, Option<Rc<NextSegment>>> =
            std::collections::HashMap::new();

          switch.cases.iter().for_each(|(key, val)| {
            cases.insert(
              key.clone(),
              get_segment_recur(
                DecodingSchemaTypes::Single(decoding),
                decodings_lookup,
                next_segment,
              ),
            );
          });
          Some(Rc::new(NextSegment::Switch {
            expression: Rc::new(gen_expression(switch.expression)),
            cases: cases,
            default: next_segment,
          }))
        }
      },
      DecodingSchema::Variable(variable) => Some(Rc::new(NextSegment::Schema {
        schema: StaticSchemaBuilder::new()
          .add_variable(Rc::new(RawVariable::new(
            Rc::new(
              variable
                .aliases
                .map_or(vec![], |x| x.iter().map(str_ref_to_tag).collect()),
            ),
            variable.tag.map_or_else(
              || variable.name.map_or(Tag::get_tag(""), str_to_tag),
              str_to_tag,
            ),
            if variable.endian.unwrap_or(String::from("big")) == "big" {
              Endianess::BigEndian
            } else {
              Endianess::LittleEndian
            },
            Rc::new(gen_expression_option(variable.start)),
            Rc::new(gen_expression_option(variable.length)),
          )))
          .build(),
        next_segment,
      })),
    },
    DecodingSchemaTypes::Multiple(decodings) => {
      let mut next_segment = next_segment.clone();
      let mut schema = StaticSchemaBuilder::new();

      for decoding in decodings.iter().rev() {
        next_segment = match decoding.borrow() {
          DecodingSchema::Field(field) => {
            if schema.get_number_of_variables() > 0 {
              next_segment = Some(Rc::new(NextSegment::Schema {
                schema: schema.build(),
                next_segment,
              }));
              schema = StaticSchemaBuilder::new();
            }
            get_segment_recur(
              DecodingSchemaTypes::Single(decoding.clone()),
              decodings_lookup,
              next_segment,
            )
          }

          DecodingSchema::Variable(variable) => {
            let enabled = Rc::new(gen_expression_option(variable.start))
            let start = Rc::new(gen_expression_option(variable.start));
            let length = Rc::new(gen_expression_option(variable.length));
            // if variable.length.
            let next_segment = Rc::new(NextSegment::Schema {
              schema: StaticSchemaBuilder::new()
                .add_variable(Rc::new(RawVariable::new(
                  Rc::new(
                    variable
                      .aliases
                      .map_or(vec![], |x| x.iter().map(str_ref_to_tag).collect()),
                  ),
                  variable.tag.map_or_else(
                    || variable.name.map_or(Tag::get_tag(""), str_to_tag),
                    str_to_tag,
                  ),
                  if variable.endian.unwrap_or(String::from("big")) == "big" {
                    Endianess::BigEndian
                  } else {
                    Endianess::LittleEndian
                  },
                  Rc::new(gen_expression_option(variable.start)),
                  Rc::new(gen_expression_option(variable.length)),
                )))
                .build(),
              next_segment,
            });

            next_segment
          }
        }
      }
      next_segment
    }
  }
}

pub fn gen_expression_option(expression: Option<ExpressionValue>) -> Expression {
  expression.map_or(Expression::Constant(0.0), |expression| match expression {
    ExpressionValue::Float(float) => Expression::Constant(float),
    ExpressionValue::Integer(int) => Expression::Constant(int as f64),
    ExpressionValue::String(string) => expression_from_str(string.as_str()),
  })
}

pub fn gen_expression(expression: ExpressionValue) -> Expression {
  match expression {
    ExpressionValue::Float(float) => Expression::Constant(float),
    ExpressionValue::Integer(int) => Expression::Constant(int as f64),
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
    "^" => Token::Operator {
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
        return Token::Constant(value.parse::<Number>().unwrap());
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

#[cfg(test)]
mod tests {
  use crate::gen_protocol_from_yml;
  use std::{fs, path::Path};

  #[test]
  fn it_works() -> Result<(), Box<dyn std::error::Error>> {
    let paths = fs::read_dir(Path::new("files")).unwrap();

    for path in paths {
      let path = path.unwrap().path().clone();
      if path.is_dir() {
        continue;
      }
      println!("reading file: {:#?}", path);
      let yml = fs::read_to_string(path.to_str().unwrap())?;

      let protocol = gen_protocol_from_yml(yml)?;

      // println!("DISPLAY THE PROTOCOL {:#?}", protocol);
    }

    Ok(())
  }
}
