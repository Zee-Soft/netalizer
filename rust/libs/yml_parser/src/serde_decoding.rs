use serde::{Deserialize, Serialize};
use serde_yaml::Value;
use std::{collections::HashMap, sync::Arc};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProtocolFile {
  pub version: String,
  pub template: Option<Vec<TemplateVal>>,
  pub hooks: Arc<Option<Vec<HookLister>>>,
  pub decoding: Option<Decoding>,
  pub parameters: Option<Vec<String>>,
  pub variables: Option<HashMap<String, Arc<DecodingSchema>>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProtocolFileParameters {
  pub parameters: Option<Vec<String>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TemplateVal {
  pub file: String,
  pub parameters: Option<HashMap<String, Value>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HookLister {
  pub expression: ExpressionValue,
  pub location: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Decoding {
  Name(String),
  Inline(Arc<DecodingSchema>),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum DecodingSchema {
  Field(Field),
  Variable(Variable),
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
  pub endian: Option<String>,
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
pub struct Hook {
  pub name: Option<String>,
  pub short_name: Option<String>,
  pub long_name: Option<String>,
  pub tag: Option<String>,
  pub aliases: Option<Vec<String>>,
  pub length: Option<ExpressionValue>,
  pub enable: Option<ExpressionValue>,
  pub fields: Vec<Arc<DecodingSchema>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Switch {
  pub expression: ExpressionValue,
  pub cases: HashMap<i64, Arc<DecodingSchema>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ElseIf {
  pub expressions: Vec<IfExpression>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IfExpression {
  pub expression: ExpressionValue,
  pub decoding: Arc<DecodingSchema>,
}

pub fn gen_protocol_from_yml(yml: &String) -> Result<ProtocolFile, serde_yaml::Error> {
  let protocol: ProtocolFile = serde_yaml::from_str(&yml)?;
  Ok(protocol)
}

pub fn gen_protocol_parameters_from_yml(
  yml: &String,
) -> Result<ProtocolFileParameters, serde_yaml::Error> {
  let protocol: ProtocolFileParameters = serde_yaml::from_str(&yml)?;
  Ok(protocol)
}
