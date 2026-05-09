use protocol_to_hook::{DecodingSchema, ExpressionValue};
use serde::{Deserialize, Serialize};
use serde_yaml::Value;
use std::{collections::HashMap, sync::Arc};

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Protocol {
  pub version: String,
  /// Optional human-readable display name for this protocol/database.
  /// When present, callers (such as the upload pipeline) may use it as the
  /// default user-facing name instead of the source filename.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub name: Option<String>,
  pub template: Option<Vec<TemplateVal>>,
  pub hooks: Arc<Option<Vec<HookLister>>>,
  pub derived_messages: Arc<Option<Vec<DerivedMessageLister>>>,
  pub parameters: Option<Vec<String>>,
  pub decodings: Option<HashMap<String, Arc<DecodingSchema>>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProtocolFileParameters {
  pub parameters: Option<Vec<String>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HookLister {
  pub expression: ExpressionValue,
  pub location: String,
  pub decoding: Decoding,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DerivedMessageLister {
  pub expression: ExpressionValue,
  pub location: String,
  pub init: String,
  pub lua: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Decoding {
  Name(String),
  Inline(Arc<DecodingSchema>),
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TemplateVal {
  pub file: String,
  pub parameters: Option<HashMap<String, Value>>,
}
