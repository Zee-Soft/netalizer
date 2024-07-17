use serde::{Deserialize, Serialize};
use std::{collections::HashMap, rc::Rc};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProtocolFile {
  pub version: String,
  pub template: Option<TemplateVal>,
  pub variable: Option<HashMap<String, VariableVal>>,
  pub hooks: Option<Vec<HookLister>>,
  pub decodings: Option<HashMap<String, DecodingSchema>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum VariableVal {
  Integer(u64),
  Float(f64),
  Variable(Variable),
  String(String),
  StringList(Vec<String>),
  Field(Field),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum TemplateVal {
  String(String),
  StringList(Vec<String>),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HookLister {
  expression: String,
  location: String,
  decoding: Decoding,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Decoding {
  Name(String),
  Inline(Rc<DecodingSchema>),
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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Loop {
  DoWhile(ExpressionValue),
  ForLoop(ExpressionValue),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Group {
  pub name: Option<String>,
  pub short_name: Option<String>,
  pub long_name: Option<String>,
  pub tag: Option<String>,
  pub aliases: Option<Vec<String>>,
  pub start: Option<ExpressionValue>,
  pub fields: Vec<Rc<DecodingSchema>>,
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
  pub states: Option<Vec<States>>,
  pub start: Option<ExpressionValue>,
  pub enable: Option<ExpressionValue>,
  pub summary: Option<bool>,
  pub endian: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]

pub struct States {
  pub name: String,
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
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Switch {
  pub expression: ExpressionValue,
  pub cases: HashMap<i64, Rc<DecodingSchema>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ElseIf {
  pub expression: Vec<IfExpression>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IfExpression {
  pub expression: ExpressionValue,
  pub decoding: Decoding,
}
