use core::{fmt, str};
use serde::{
  de::{Error, MapAccess, Visitor},
  Deserialize, Deserializer, Serialize,
};
use std::{collections::HashMap, sync::Arc};

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Protocol {
  pub hooks: Vec<HookLister>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HookLister {
  pub expression: ExpressionValue,
  pub location: String,
  pub decoding: Arc<DecodingSchema>,
}

#[derive(Clone, Debug, Serialize)]
pub enum DecodingSchema {
  Field(Field),
  Variable(Variable),
}

impl<'de> Deserialize<'de> for DecodingSchema {
  fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
  where
    D: Deserializer<'de>,
  {
    struct DecodingSchemaVisitor;

    impl<'de> Visitor<'de> for DecodingSchemaVisitor {
      type Value = DecodingSchema;

      fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str("a map representing either a Field or a Variable")
      }

      fn visit_map<A>(self, mut map: A) -> Result<DecodingSchema, A::Error>
      where
        A: MapAccess<'de>,
      {
        let mut name: Option<String> = None;
        let mut short_name: Option<String> = None;
        let mut long_name: Option<String> = None;
        let mut tag: Option<String> = None;
        let mut aliases: Option<Vec<String>> = None;
        let mut extend: Option<String> = None;
        let mut format: Option<String> = None;
        let mut length: Option<ExpressionValue> = None;
        let mut value: Option<ExpressionValue> = None;
        let mut states: Option<Vec<State>> = None;
        let mut start: Option<ExpressionValue> = None;
        let mut enable: Option<ExpressionValue> = None;
        let mut summary: Option<bool> = None;
        let mut endian: Option<Endianess> = None;
        let mut variable_type: Option<VariableType> = None;

        let mut field_type: Option<String> = None;

        let mut fields: Option<Vec<Arc<DecodingSchema>>> = None;
        let mut recursion: Option<Loop> = None;

        let mut expressions: Option<Vec<IfExpression>> = None;

        let mut default_fields: Option<Vec<Arc<DecodingSchema>>> = None;
        let mut parameters: Option<Vec<String>> = None;

        let mut expression: Option<ExpressionValue> = None;
        let mut cases: Option<HashMap<String, Arc<DecodingSchema>>> = None;

        while let Some(key) = map.next_key::<String>()? {
          match key.as_str() {
            "name" => name = map.next_value()?,
            "short_name" => short_name = map.next_value()?,
            "long_name" => long_name = map.next_value()?,
            "tag" => tag = map.next_value()?,
            "aliases" => aliases = map.next_value()?,
            "extend" => extend = map.next_value()?,
            "format" => format = map.next_value()?,
            "length" => length = map.next_value()?,
            "value" => value = map.next_value()?,
            "states" => states = map.next_value()?,
            "start" => start = map.next_value()?,
            "enable" => enable = map.next_value()?,
            "summary" => summary = map.next_value()?,
            "endian" => endian = map.next_value()?,
            "variable_type" => variable_type = map.next_value()?,
            "type" => field_type = map.next_value()?,
            "fields" => fields = map.next_value()?,
            "recursion" => recursion = map.next_value()?,
            "expressions" => expressions = map.next_value()?,
            "parameters" => parameters = map.next_value()?,
            "default_fields" => default_fields = map.next_value()?,
            "expression" => expression = map.next_value()?,
            "cases" => cases = map.next_value()?,

            value => tracing::warn!("variable \"{}\" ignored", value),
          }
        }

        if let Some(val) = field_type {
          match val.as_str() {
            "else-if" => {
              if let Some(expressions) = expressions {
                return Ok(DecodingSchema::Field(Field::ElseIf(ElseIf { expressions })));
              } else {
                return Err(A::Error::custom(
                  "expressions is a required field for else-if",
                ));
              }
            }
            "group" => {
              if let Some(fields) = fields {
                return Ok(DecodingSchema::Field(Field::Group(Group {
                  name,
                  short_name,
                  long_name,
                  tag,
                  extend,
                  aliases,
                  start,
                  fields,
                  enable,
                  recursion,
                })));
              } else {
                return Err(A::Error::custom("fields is a required field for group"));
              }
            }
            "hook" => {
              return Ok(DecodingSchema::Field(Field::Hook(Hook {
                name,
                short_name,
                long_name,
                tag,
                aliases,
                length,
                enable,
                default_fields,
                parameters,
              })));
            }
            "switch" => {
              if let Some(cases) = cases {
                if let Some(expression) = expression {
                  return Ok(DecodingSchema::Field(Field::Switch(Switch {
                    expression,
                    cases,
                  })));
                }
              }
              return Err(A::Error::custom(
                "casses and expression is a required field for switch",
              ));
            }

            typ => return Err(A::Error::custom(format!("unsuported type {}", typ))),
          }
        } else {
          if let Some(fields) = fields {
            return Ok(DecodingSchema::Field(Field::Group(Group {
              name,
              short_name,
              long_name,
              tag,
              extend,
              aliases,
              start,
              fields,
              enable,
              recursion,
            })));
          } else {
            return Ok(DecodingSchema::Variable(Variable {
              name,
              short_name,
              long_name,
              tag,
              aliases,
              extend,
              format,
              length,
              value,
              states,
              start,
              enable,
              summary,
              endian,
              variable_type,
            }));
          }
        }
      }
    }

    deserializer.deserialize_map(DecodingSchemaVisitor)
  }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Field {
  Group(Group),
  ElseIf(ElseIf),
  Hook(Hook),
  Switch(Switch),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Variable {
  pub name: Option<String>,
  pub short_name: Option<String>,
  pub long_name: Option<String>,
  pub tag: Option<String>,
  pub aliases: Option<Vec<String>>,
  pub extend: Option<String>,
  pub format: Option<String>,
  pub length: Option<ExpressionValue>,
  pub value: Option<ExpressionValue>,
  pub states: Option<Vec<State>>,
  pub start: Option<ExpressionValue>,
  pub enable: Option<ExpressionValue>,
  pub summary: Option<bool>,
  pub endian: Option<Endianess>,
  pub variable_type: Option<VariableType>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum VariableType {
  Raw,
  ThreePack {
    first: ThreePackVariable,
    second: ThreePackVariable,
    third: ThreePackVariable,
  },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ThreePackVariable {
  pub name: Option<String>,
  pub short_name: Option<String>,
  pub long_name: Option<String>,
  pub tag: Option<String>,
  pub aliases: Option<Vec<String>>,
  pub extend: Option<String>,
  pub format: Option<String>,
  pub states: Option<Vec<State>>,
  pub enable: Option<ExpressionValue>,
  pub summary: Option<bool>,
  pub endian: Option<Endianess>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Group {
  pub name: Option<String>,
  pub short_name: Option<String>,
  pub long_name: Option<String>,
  pub tag: Option<String>,
  pub extend: Option<String>,
  pub aliases: Option<Vec<String>>,
  pub start: Option<ExpressionValue>,
  pub fields: Vec<Arc<DecodingSchema>>,
  pub enable: Option<ExpressionValue>,
  pub recursion: Option<Loop>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ElseIf {
  pub expressions: Vec<IfExpression>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Hook {
  pub name: Option<String>,
  pub short_name: Option<String>,
  pub long_name: Option<String>,
  pub tag: Option<String>,
  pub aliases: Option<Vec<String>>,
  pub length: Option<ExpressionValue>,
  pub enable: Option<ExpressionValue>,
  pub default_fields: Option<Vec<Arc<DecodingSchema>>>,
  pub parameters: Option<Vec<String>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Switch {
  pub expression: ExpressionValue,
  pub cases: HashMap<String, Arc<DecodingSchema>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ThreePack {
  pub first: Option<Arc<DecodingSchema>>,
  pub second: Option<Arc<DecodingSchema>>,
  pub third: Option<Arc<DecodingSchema>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
  pub name: String,
  pub tag: Option<String>,
  pub description: Option<String>,
  pub value: Option<u64>,
  pub start: Option<u64>,
  pub end: Option<u64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IfExpression {
  pub expression: ExpressionValue,
  pub decoding: Arc<DecodingSchema>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Endianess {
  Little,
  Big,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ExpressionValue {
  String(String),
  Integer(u64),
  Float(f64),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoopState {
  pub key: Arc<String>,
  pub initial: Arc<ExpressionValue>,
  pub increment: Arc<ExpressionValue>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Loop {
  While {
    expression: ExpressionValue,
  },
  DoWhile {
    expression: ExpressionValue,
  },
  For {
    states: Vec<LoopState>,
    expression: ExpressionValue,
  },
  Count {
    expression: ExpressionValue,
  },
}
