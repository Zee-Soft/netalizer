use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SignalNodeDto {
    pub id: String,
    pub name: String,
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<SignalValueDto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
    #[schema(no_recursion)]
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub children: Vec<SignalNodeDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(untagged)]
pub enum SignalValueDto {
    Number(f64),
    Text(String),
    Bool(bool),
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ExpressionFilterMessageDto {
    pub id: String,
    pub flattened_signals: std::collections::BTreeMap<String, SignalValueDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EvaluateExpressionRequestDto {
    pub expression: String,
    pub messages: Vec<ExpressionFilterMessageDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EvaluateExpressionResponseDto {
    pub matched_count: usize,
    pub matching_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ParsedMessageDto {
    pub id: String,
    pub index: usize,
    pub timestamp: String,
    pub protocol: String,
    pub summary: String,
    pub size_bytes: usize,
    pub raw_hex: String,
    pub flattened_signals: std::collections::BTreeMap<String, SignalValueDto>,
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty", default)]
    pub signal_formats: std::collections::BTreeMap<String, String>,
    pub signal_tree: Vec<SignalNodeDto>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProtocolSummaryDto {
    pub name: String,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ParsedCaptureDto {
    pub id: String,
    pub file_name: String,
    pub file_size: usize,
    pub ingested_at: String,
    pub messages: Vec<ParsedMessageDto>,
    pub protocols: Vec<ProtocolSummaryDto>,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ErrorResponseDto {
    pub error: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HealthResponseDto {
    pub ok: bool,
    pub service: String,
}

#[derive(Debug, ToSchema)]
pub struct ParseCaptureRequestDto {
    #[schema(value_type = String, format = Binary)]
    #[allow(dead_code)]
    pub file: String,
}
