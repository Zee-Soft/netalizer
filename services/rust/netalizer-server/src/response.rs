use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct SignalNodeDto {
    /// Display name for this node segment.
    #[schema(example = "src")]
    pub name: String,
    /// Full dotted signal path from the decoded message root.
    #[schema(example = "ipv4.src")]
    pub path: String,
    /// Decoded scalar value when this node is a leaf or carries a direct value.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<SignalValueDto>,
    #[schema(no_recursion)]
    /// Nested decoded child signals under this node.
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
    /// Message identifier used when returning matching ids from expression evaluation.
    #[schema(example = "msg-42")]
    pub id: String,
    /// Flat signal map made available to the expression evaluator for this message.
    pub flattened_signals: std::collections::BTreeMap<String, SignalValueDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EvaluateExpressionRequestDto {
    /// Boolean-like expression evaluated against each message's flattened signal map.
    #[schema(example = "tcp.dst_port == 443 && ipv4.ttl > 1")]
    pub expression: String,
    /// Messages to evaluate. Only the supplied messages participate in matching.
    pub messages: Vec<ExpressionFilterMessageDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EvaluateExpressionResponseDto {
    /// Number of input messages whose flattened signals satisfied the expression.
    #[schema(example = 3)]
    pub matched_count: usize,
    /// Ids of the messages that matched the expression, in the same logical message id space used by the client.
    pub matching_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EvaluateSignalRequestDto {
    /// Expression evaluated for each included message to compute the signal value.
    #[schema(example = "udp.length * 8")]
    pub value_expression: String,
    /// Boolean-like expression used to decide whether a message participates in the signal.
    #[schema(example = "dhcp || udp.dstport == 67")]
    pub include_expression: String,
    /// Messages to evaluate. Only the supplied messages participate in matching.
    pub messages: Vec<ExpressionFilterMessageDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EvaluateSignalPointDto {
    /// Message identifier used by the client to associate the returned point with an existing decoded message.
    #[schema(example = "msg-42")]
    pub message_id: String,
    /// Signal value produced by evaluating `valueExpression` for this message.
    pub value: SignalValueDto,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EvaluateSignalResponseDto {
    /// Number of returned signal points.
    #[schema(example = 3)]
    pub matched_count: usize,
    /// Points returned in the same logical message id space used by the client.
    pub points: Vec<EvaluateSignalPointDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EvaluateCaptureSignalRequestDto {
    /// Expression evaluated for each included persisted message to compute the signal value.
    #[schema(example = "udp.length * 8")]
    pub value_expression: String,
    /// Boolean-like expression used to decide whether a persisted message participates in the signal.
    #[schema(example = "dhcp || udp.dstport == 67")]
    pub include_expression: String,
    /// Optional replay cursor expressed as elapsed milliseconds from the first valid message timestamp
    /// in the capture. When supplied, only messages at or before that replay cutoff participate.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replay_elapsed_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EvaluateCaptureSignalPointDto {
    /// Message identifier used by the client to associate the returned point with an existing decoded message.
    #[schema(example = "msg-42")]
    pub message_id: String,
    /// Zero-based message index within the decoded capture.
    #[schema(example = 42)]
    pub index: usize,
    /// Timestamp associated with the message that produced the point.
    #[schema(example = "2026-03-23T09:14:52.123456789+00:00")]
    pub timestamp: String,
    /// Signal value produced by evaluating `valueExpression` for this message.
    pub value: SignalValueDto,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct EvaluateCaptureSignalResponseDto {
    /// Number of returned signal points.
    #[schema(example = 3)]
    pub matched_count: usize,
    /// Timestamped points returned for the persisted capture.
    pub points: Vec<EvaluateCaptureSignalPointDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ParsedMessageDto {
    /// Stable message id inside the capture response.
    #[schema(example = "msg-0")]
    pub id: String,
    /// Zero-based message index within the decoded capture.
    #[schema(example = 0)]
    pub index: usize,
    /// Timestamp associated with the frame as parsed from the capture.
    #[schema(example = "2026-03-23T09:14:52.123456789+00:00")]
    pub timestamp: String,
    /// Best-effort top-level protocol inferred from decoded tags.
    #[schema(example = "TCP")]
    pub protocol: String,
    /// Raw frame size in bytes.
    #[schema(example = 98)]
    pub size_bytes: usize,
    /// Hex dump of the raw frame bytes for detail inspection.
    #[schema(example = "01 00 00 00 00 67 e0 ef 2c 00 12 d6 87 03 00 ff ff ff ff")]
    pub raw_hex: String,
    /// Hierarchical signal tree preserved in parser order for UI rendering and local flattening.
    pub signal_tree: Vec<SignalNodeDto>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProtocolSummaryDto {
    /// Protocol name as displayed in summary charts and filters.
    #[schema(example = "TCP")]
    pub name: String,
    /// Number of messages in the current response scope attributed to this protocol.
    #[schema(example = 24)]
    pub count: usize,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ParsedCaptureDto {
    /// Transient capture identifier for stateless parse results.
    #[schema(example = "sample.pcap-24576")]
    pub id: String,
    /// Original uploaded file name.
    #[schema(example = "sample.pcap")]
    pub file_name: String,
    /// Uploaded file size in bytes.
    #[schema(example = 24576)]
    pub file_size: usize,
    /// Server-side ingestion timestamp for this parse response.
    #[schema(example = "2026-03-23T09:15:02.000000000+00:00")]
    pub ingested_at: String,
    /// Shared formatting hints for flattened signals across this capture response.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty", default)]
    pub signal_formats: std::collections::BTreeMap<String, String>,
    /// All decoded messages in the capture. This response is intended for smaller or stateless parsing flows.
    pub messages: Vec<ParsedMessageDto>,
    /// Protocol counts aggregated across the returned messages.
    pub protocols: Vec<ProtocolSummaryDto>,
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum PermissionLevelDto {
    Read,
    Write,
    Admin,
}

impl PermissionLevelDto {
    pub fn as_db_value(&self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::Write => "write",
            Self::Admin => "admin",
        }
    }

    pub fn from_db_value(value: &str) -> Option<Self> {
        match value {
            "read" => Some(Self::Read),
            "write" => Some(Self::Write),
            "admin" => Some(Self::Admin),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AccessPolicyDto {
    /// Whether the granted principal can view the target resource.
    #[schema(example = true)]
    pub can_view: bool,
    /// Whether the granted principal can create child records or related uploads under the target resource.
    #[schema(example = false)]
    pub can_create: bool,
    /// Whether the granted principal can edit the target resource or related data.
    #[schema(example = false)]
    pub can_edit: bool,
    /// Whether the granted principal can delete the target resource.
    #[schema(example = false)]
    pub can_delete: bool,
}

impl AccessPolicyDto {
    pub fn normalized(&self) -> Self {
        let can_view = self.can_view || self.can_create || self.can_edit || self.can_delete;
        Self {
            can_view,
            can_create: self.can_create,
            can_edit: self.can_edit,
            can_delete: self.can_delete,
        }
    }

    pub fn is_empty(&self) -> bool {
        !self.can_view && !self.can_create && !self.can_edit && !self.can_delete
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum GroupRoleDto {
    Owner,
    Admin,
    Member,
}

impl GroupRoleDto {
    pub fn as_db_value(&self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Admin => "admin",
            Self::Member => "member",
        }
    }

    pub fn from_db_value(value: &str) -> Option<Self> {
        match value {
            "owner" => Some(Self::Owner),
            "admin" => Some(Self::Admin),
            "member" => Some(Self::Member),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct VehiclePlatformRecordDto {
    #[schema(example = "20f6a030-c353-45ca-8dfa-f35fa8351dc5")]
    pub id: String,
    #[schema(example = "Prototype Platform v2")]
    pub name: String,
    #[schema(example = "prototype-platform-v2")]
    pub slug: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[schema(example = "2026-03-23T11:44:18.000000000+00:00")]
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct VehicleRecordDto {
    #[schema(example = "966b2aaf-61d6-49f0-bd89-c71cb1e0ab31")]
    pub id: String,
    #[schema(example = "1123d6e3-981b-4e53-af19-b3ae95db52c7")]
    pub fleet_id: String,
    #[schema(example = "20f6a030-c353-45ca-8dfa-f35fa8351dc5")]
    pub platform_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub platform_version_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub platform_version_number: Option<i32>,
    #[schema(example = "Prototype Platform")]
    pub name: String,
    #[schema(example = "prototype-platform")]
    pub slug: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[schema(example = "2026-03-23T11:44:18.000000000+00:00")]
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct FleetRecordDto {
    #[schema(example = "1123d6e3-981b-4e53-af19-b3ae95db52c7")]
    pub id: String,
    #[schema(example = "Validation Fleet")]
    pub name: String,
    #[schema(example = "validation-fleet")]
    pub slug: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[schema(example = "2026-03-23T11:44:18.000000000+00:00")]
    pub created_at: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub vehicles: Vec<VehicleRecordDto>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct VehicleContextResponseDto {
    pub fleets: Vec<FleetRecordDto>,
    pub platforms: Vec<VehiclePlatformRecordDto>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ScopedUserAccessDto {
    /// External auth subject for the granted user.
    #[schema(example = "5ac0f3db-bad0-4e60-a2eb-5e899ce5296f")]
    pub subject: String,
    /// Optional e-mail stored for the granted user when known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    /// Optional username or login associated with the granted user.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preferred_username: Option<String>,
    /// Optional display name shown in access management views.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    /// Explicit action permissions the user currently has on the selected fleet or vehicle.
    pub permissions: AccessPolicyDto,
    /// Timestamp when the grant was created or last updated.
    #[schema(example = "2026-03-23T11:47:02.000000000+00:00")]
    pub granted_at: String,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GrantScopedUserAccessRequestDto {
    /// External auth subject for the user receiving access.
    #[schema(example = "5ac0f3db-bad0-4e60-a2eb-5e899ce5296f")]
    pub subject: String,
    /// Optional e-mail used to seed or refresh the stored user profile.
    #[schema(example = "user@example.com")]
    #[serde(default)]
    pub email: Option<String>,
    /// Optional login or preferred username stored for later display.
    #[schema(example = "jdoe")]
    #[serde(default)]
    pub preferred_username: Option<String>,
    /// Optional display name shown in access management views.
    #[schema(example = "Jane Doe")]
    #[serde(default)]
    pub display_name: Option<String>,
    /// Explicit action permissions to grant on the selected fleet or vehicle.
    pub permissions: AccessPolicyDto,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CaptureRecordDto {
    /// Persistent capture id used for subsequent read, paging, and sharing operations.
    #[schema(example = "20f6a030-c353-45ca-8dfa-f35fa8351dc5")]
    pub id: String,
    /// External auth subject that owns the uploaded capture.
    #[schema(example = "5ac0f3db-bad0-4e60-a2eb-5e899ce5296f")]
    pub owner_subject: String,
    /// Optional human-readable owner name derived from the authenticated identity provider profile.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner_display_name: Option<String>,
    /// Original capture filename stored with the record.
    #[schema(example = "capture-session-01.pcapng")]
    pub file_name: String,
    /// Detected or supplied content type for the uploaded capture object.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
    /// Raw capture file size in bytes.
    #[schema(example = 24576)]
    pub file_size: i64,
    /// SHA-256 checksum of the uploaded raw capture used for integrity and de-duplication workflows.
    #[schema(example = "f84c62df6f8fc8dbbda6f2f6f8c6dd42c9a5d4af6eb8ee85f8d554ad71138b28")]
    pub checksum_sha256: String,
    /// Timestamp when the capture record was persisted.
    #[schema(example = "2026-03-23T11:44:18.000000000+00:00")]
    pub uploaded_at: String,
    /// Total number of decoded messages available for this capture.
    #[schema(example = 18342)]
    pub total_message_count: i64,
    /// Number of cached decoded sectors/pages currently materialized for this capture.
    #[schema(example = 74)]
    pub decoded_sector_count: i32,
    /// Whether the capture stores raw frame/message data (`message`) or pre-decoded
    /// signal samples (`signal`). Signal-based captures bypass the message decoder.
    #[schema(example = "message")]
    pub capture_kind: String,
    /// Optional fleet resolved from the selected vehicle when the capture was ingested.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fleet_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fleet_name: Option<String>,
    /// Optional vehicle that the capture was attached to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vehicle_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vehicle_name: Option<String>,
    /// Optional vehicle type resolved from the attached vehicle.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub platform_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub platform_name: Option<String>,
    /// Effective permission of the current caller with respect to this capture.
    #[schema(example = "owner")]
    pub effective_permission: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProtocolDatabaseRecordDto {
    #[schema(example = "20f6a030-c353-45ca-8dfa-f35fa8351dc5")]
    pub id: String,
    #[schema(example = "5ac0f3db-bad0-4e60-a2eb-5e899ce5296f")]
    pub owner_subject: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner_display_name: Option<String>,
    #[schema(example = "vehicle-powertrain.dbc")]
    pub name: String,
    /// Original uploaded filename (preserved separately from the user-facing `name`).
    #[schema(example = "vehicle-powertrain.dbc")]
    pub file_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
    #[schema(example = 48192)]
    pub file_size: i64,
    #[schema(example = "b0f52a8e7f3fb14a7ebd44b32f0f6c3d5097f68c22f91d3f6d8cb4db14b86f44")]
    pub checksum_sha256: String,
    #[schema(example = "andf")]
    pub file_kind: String,
    #[schema(example = "20f6a030-c353-45ca-8dfa-f35fa8351dc5")]
    pub platform_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub platform_name: Option<String>,
    #[schema(example = "f00b1234-c353-45ca-8dfa-f35fa8351dc5")]
    pub platform_version_id: String,
    #[schema(example = 1)]
    pub platform_version_number: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub platform_version_label: Option<String>,
    #[schema(example = "2026-03-25T09:15:02.000000000+00:00")]
    pub uploaded_at: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct VehiclePlatformVersionRecordDto {
    #[schema(example = "f00b1234-c353-45ca-8dfa-f35fa8351dc5")]
    pub id: String,
    #[schema(example = "20f6a030-c353-45ca-8dfa-f35fa8351dc5")]
    pub platform_id: String,
    #[schema(example = 1)]
    pub version_number: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[schema(example = "2026-03-23T11:44:18.000000000+00:00")]
    pub created_at: String,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreatePlatformVersionRequestDto {
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdatePlatformVersionRequestDto {
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCaptureRequestDto {
    /// New owning vehicle id, or `null` to mark the capture unassigned.
    /// Field must be present (use `null` to clear).
    #[schema(example = "20f6a030-c353-45ca-8dfa-f35fa8351dc5")]
    pub vehicle_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GlobalProtocolRecordDto {
    pub id: String,
    pub name: String,
    pub slug: String,
    pub file_kind: String,
    pub file_size: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
    pub checksum_sha256: String,
    pub storage_key: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UploadGlobalProtocolResponseDto {
    pub protocol: GlobalProtocolRecordDto,
}

#[derive(Debug, ToSchema)]
pub struct UploadGlobalProtocolRequestDto {
    #[schema(value_type = String, format = Binary)]
    #[allow(dead_code)]
    pub file: String,
    #[allow(dead_code)]
    pub name: Option<String>,
    #[allow(dead_code)]
    pub slug: Option<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UploadProtocolDatabaseResponseDto {
    pub database: ProtocolDatabaseRecordDto,
}

#[derive(Debug, ToSchema)]
pub struct UploadProtocolDatabaseRequestDto {
    #[schema(value_type = String, format = Binary)]
    #[allow(dead_code)]
    pub file: String,
    #[allow(dead_code)]
    pub platform_id: String,
    #[allow(dead_code)]
    pub platform_version_id: Option<String>,
    /// Optional user-facing display name. Defaults to the uploaded filename's stem when omitted.
    #[allow(dead_code)]
    pub name: Option<String>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UploadCaptureResponseDto {
    /// Persistent capture metadata created by the upload.
    pub capture: CaptureRecordDto,
    /// First page of decoded messages returned immediately so the client can render without an extra round trip.
    pub first_page: ParsedCaptureMessagesPageDto,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct MessagePageFiltersDto {
    /// Free-text query applied server-side when building the current page, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
    /// Protocol filter applied server-side when building the current page, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub protocol: Option<String>,
    /// Source endpoint values applied server-side when building the current page.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub source: Vec<String>,
    /// Destination endpoint values applied server-side when building the current page.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub destination: Vec<String>,
    /// Expression filter applied server-side when building the current page, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expression: Option<String>,
    /// Optional replay cursor expressed as elapsed milliseconds from the first valid message timestamp
    /// in the capture. When supplied, only messages at or before that replay cutoff are visible.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replay_elapsed_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ParsedCaptureMessagesPageDto {
    /// Persistent capture id the page belongs to.
    #[schema(example = "20f6a030-c353-45ca-8dfa-f35fa8351dc5")]
    pub capture_id: String,
    /// Original uploaded filename for the capture.
    #[schema(example = "capture-session-01.pcapng")]
    pub file_name: String,
    /// Raw capture file size in bytes.
    #[schema(example = 24576)]
    pub file_size: i64,
    /// Timestamp when the persisted capture was ingested.
    #[schema(example = "2026-03-23T11:44:18.000000000+00:00")]
    pub ingested_at: String,
    /// Total number of decoded messages in the capture, regardless of the current filters.
    #[schema(example = 18342)]
    pub total_messages: usize,
    /// Number of messages matching the current server-side filter set.
    #[schema(example = 401)]
    pub total_matching_messages: usize,
    /// Number of cached decode sectors/pages tracked for this capture.
    #[schema(example = 74)]
    pub total_sectors: usize,
    /// Zero-based offset used to start this page within the filtered result set.
    #[schema(example = 0)]
    pub offset: usize,
    /// Maximum number of messages requested for this page.
    #[schema(example = 100)]
    pub limit: usize,
    /// Offset to request for the next page, omitted when the current page reaches the end of the filtered result set.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<usize>,
    /// Filter values the server actually applied when building this page.
    pub filters: MessagePageFiltersDto,
    /// Protocol histogram for the capture scope returned alongside the page.
    pub protocols: Vec<ProtocolSummaryDto>,
    /// Shared formatting hints for flattened signals across this capture response.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty", default)]
    pub signal_formats: std::collections::BTreeMap<String, String>,
    /// Decoded messages contained in this page window.
    pub messages: Vec<ParsedMessageDto>,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GroupMemberDto {
    /// External auth subject for the group member.
    #[schema(example = "5ac0f3db-bad0-4e60-a2eb-5e899ce5296f")]
    pub subject: String,
    /// Optional e-mail stored for the member when known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    /// Optional username/preferred login name for the member.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preferred_username: Option<String>,
    /// Optional display name shown in collaboration views.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    /// Role this user has inside the group.
    pub role: GroupRoleDto,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GroupDto {
    /// Persistent group id.
    #[schema(example = "1123d6e3-981b-4e53-af19-b3ae95db52c7")]
    pub id: String,
    /// Human-readable group name.
    #[schema(example = "Powertrain Team")]
    pub name: String,
    /// Stable slug used for naming and future lookup use cases.
    #[schema(example = "powertrain-team")]
    pub slug: String,
    /// Optional free-form description for the group.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Current caller's membership role within this group.
    pub membership_role: GroupRoleDto,
    /// Current member list for the group.
    pub members: Vec<GroupMemberDto>,
    /// Timestamp when the group was created.
    #[schema(example = "2026-03-23T11:45:02.000000000+00:00")]
    pub created_at: String,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateGroupRequestDto {
    /// Human-readable group name shown in collaboration UIs.
    #[schema(example = "Powertrain Team")]
    pub name: String,
    /// Optional stable slug to use instead of deriving one from the group name.
    #[schema(example = "powertrain-team")]
    #[serde(default)]
    pub slug: Option<String>,
    /// Optional free-form description explaining the purpose or membership of the group.
    #[schema(example = "Engine and drivetrain engineers reviewing shared captures.")]
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AddGroupMemberRequestDto {
    /// External auth subject for the user being added to the group.
    #[schema(example = "5ac0f3db-bad0-4e60-a2eb-5e899ce5296f")]
    pub subject: String,
    /// Optional e-mail used to seed or refresh the stored user profile.
    #[schema(example = "user@example.com")]
    #[serde(default)]
    pub email: Option<String>,
    /// Optional login or preferred username stored for later display.
    #[schema(example = "jdoe")]
    #[serde(default)]
    pub preferred_username: Option<String>,
    /// Optional display name shown in group membership views.
    #[schema(example = "Jane Doe")]
    #[serde(default)]
    pub display_name: Option<String>,
    /// Role to grant to the member within the target group.
    pub role: GroupRoleDto,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TeamMemberDto {
    /// External auth subject for the team member.
    #[schema(example = "5ac0f3db-bad0-4e60-a2eb-5e899ce5296f")]
    pub subject: String,
    /// Optional e-mail stored for the member when known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
    /// Optional username or preferred login associated with the member.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preferred_username: Option<String>,
    /// Optional display name shown in collaboration views.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    /// Role this user has inside the team.
    pub role: GroupRoleDto,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TeamDto {
    /// Persistent team id.
    #[schema(example = "1123d6e3-981b-4e53-af19-b3ae95db52c7")]
    pub id: String,
    /// Human-readable team name.
    #[schema(example = "Powertrain Team")]
    pub name: String,
    /// Stable slug used for naming and lookup.
    #[schema(example = "powertrain-team")]
    pub slug: String,
    /// Optional free-form description for the team.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Current caller's membership role within this team.
    pub membership_role: GroupRoleDto,
    /// Current team members.
    pub members: Vec<TeamMemberDto>,
    /// Timestamp when the team was created.
    #[schema(example = "2026-03-23T11:45:02.000000000+00:00")]
    pub created_at: String,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateTeamRequestDto {
    /// Human-readable team name shown in collaboration UIs.
    #[schema(example = "Powertrain Team")]
    pub name: String,
    /// Optional stable slug to use instead of deriving one from the team name.
    #[schema(example = "powertrain-team")]
    #[serde(default)]
    pub slug: Option<String>,
    /// Optional free-form description explaining the purpose of the team.
    #[schema(example = "Engine and drivetrain engineers reviewing fleet data.")]
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AddTeamMemberRequestDto {
    /// External auth subject for the user being added to the team.
    #[schema(example = "5ac0f3db-bad0-4e60-a2eb-5e899ce5296f")]
    pub subject: String,
    /// Optional e-mail used to seed or refresh the stored user profile.
    #[schema(example = "user@example.com")]
    #[serde(default)]
    pub email: Option<String>,
    /// Optional login or preferred username stored for later display.
    #[schema(example = "jdoe")]
    #[serde(default)]
    pub preferred_username: Option<String>,
    /// Optional display name shown in team membership views.
    #[schema(example = "Jane Doe")]
    #[serde(default)]
    pub display_name: Option<String>,
    /// Role to grant to the member within the target team.
    pub role: GroupRoleDto,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ScopedTeamAccessDto {
    /// Persistent team id receiving access.
    #[schema(example = "1123d6e3-981b-4e53-af19-b3ae95db52c7")]
    pub id: String,
    /// Human-readable team name.
    #[schema(example = "Powertrain Team")]
    pub name: String,
    /// Stable team slug.
    #[schema(example = "powertrain-team")]
    pub slug: String,
    /// Optional team description.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Explicit action permissions the team currently has on the selected fleet or vehicle.
    pub permissions: AccessPolicyDto,
    /// Timestamp when the grant was created or last updated.
    #[schema(example = "2026-03-23T11:47:02.000000000+00:00")]
    pub granted_at: String,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GrantScopedTeamAccessRequestDto {
    /// Persistent team id receiving access.
    #[schema(example = "1123d6e3-981b-4e53-af19-b3ae95db52c7")]
    pub team_id: String,
    /// Explicit action permissions to grant on the selected fleet or vehicle.
    pub permissions: AccessPolicyDto,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ShareCaptureWithGroupRequestDto {
    /// Target group id that should receive the capture grant.
    #[schema(example = "1123d6e3-981b-4e53-af19-b3ae95db52c7")]
    pub group_id: String,
    /// Permission level the target group should receive for the shared capture.
    pub permission: PermissionLevelDto,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CaptureGroupGrantDto {
    /// Capture id the grant applies to.
    #[schema(example = "20f6a030-c353-45ca-8dfa-f35fa8351dc5")]
    pub capture_id: String,
    /// Group id receiving the grant.
    #[schema(example = "1123d6e3-981b-4e53-af19-b3ae95db52c7")]
    pub group_id: String,
    /// Resolved group name included for immediate UI display.
    #[schema(example = "Powertrain Team")]
    pub group_name: String,
    /// Permission level granted to the group for this capture.
    pub permission: PermissionLevelDto,
    /// Timestamp when the grant was created or last updated.
    #[schema(example = "2026-03-23T11:47:02.000000000+00:00")]
    pub granted_at: String,
}

#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ErrorResponseDto {
    /// Human-readable error message describing why the request failed.
    #[schema(example = "multipart field `file` is required")]
    pub error: String,
}

#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HealthResponseDto {
    /// Whether the service considers itself healthy enough to respond.
    #[schema(example = true)]
    pub ok: bool,
    /// Service identifier returned by the health endpoint.
    #[schema(example = "netalizer_server")]
    pub service: String,
}

#[derive(Debug, ToSchema)]
pub struct ParseCaptureRequestDto {
    /// Binary packet capture file included in a multipart form upload.
    #[schema(value_type = String, format = Binary)]
    #[allow(dead_code)]
    pub file: String,
    /// Optional vehicle the capture should be attached to. Determines protocol overlays used during decode.
    #[allow(dead_code)]
    pub vehicle_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateFleetRequestDto {
    #[schema(example = "Validation Fleet")]
    pub name: String,
    #[schema(example = "validation-fleet")]
    pub slug: String,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateVehicleRequestDto {
    #[schema(example = "1123d6e3-981b-4e53-af19-b3ae95db52c7")]
    pub fleet_id: String,
    #[schema(example = "20f6a030-c353-45ca-8dfa-f35fa8351dc5")]
    pub platform_id: String,
    #[serde(default)]
    pub platform_version_id: Option<String>,
    #[schema(example = "Prototype Platform")]
    pub name: String,
    #[schema(example = "prototype-platform")]
    pub slug: String,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreatePlatformRequestDto {
    #[schema(example = "Prototype Platform v2")]
    pub name: String,
    #[schema(example = "prototype-platform-v2")]
    pub slug: String,
    #[serde(default)]
    pub description: Option<String>,
}

// ────────────────────────────────────────────────────────────────────────
// Devices
// ────────────────────────────────────────────────────────────────────────

/// Per-interface live status reported by a Netalizer Device's heartbeat or
/// observed bus traffic. Surfaced inside [`DeviceLiveStateDto`] so the UI
/// can render which channels are flowing without a separate API call.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DeviceLiveInterfaceDto {
    #[schema(example = "can")]
    pub kind: String,
    #[schema(example = "can0")]
    pub iface: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub network: Option<u8>,
    #[schema(example = "2026-05-09T17:14:02.000000000+00:00")]
    pub last_seen: String,
    #[schema(example = 12345)]
    pub frame_count: u64,
}

/// Live status for a Netalizer Device, populated from the in-memory
/// [`live_source`] registry (heartbeats + bus traffic). `null` on the
/// parent record means the device has not been heard from yet.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DeviceLiveStateDto {
    #[schema(example = "2026-05-09T17:14:02.000000000+00:00")]
    pub last_seen: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(example = "0.1.0")]
    pub agent_version: Option<String>,
    #[serde(default)]
    pub interfaces: Vec<DeviceLiveInterfaceDto>,
}

/// One persistent Netalizer Device record. Combines the registered metadata
/// (name, vehicle assignment) with the most recent live status when the
/// device has been heard from on NATS.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DeviceRecordDto {
    /// Persistent UUID for the device record.
    #[schema(example = "8b8b32cb-2e02-4d27-9e9c-7b2d3a6c1dc1")]
    pub id: String,
    /// Stable identifier the device's agent publishes on NATS subjects
    /// (the agent's `--device-id` flag).
    #[schema(example = "lab-pi-1")]
    pub agent_id: String,
    #[schema(example = "Lab Pi #1")]
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Optional vehicle this device is currently wired to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vehicle_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vehicle_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fleet_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fleet_name: Option<String>,
    #[schema(example = "2026-05-09T17:14:02.000000000+00:00")]
    pub created_at: String,
    #[schema(example = "2026-05-09T17:14:02.000000000+00:00")]
    pub updated_at: String,
    /// Optional live snapshot when the device has been observed since
    /// the server started. `null` for devices that are merely registered.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub live: Option<DeviceLiveStateDto>,
}

#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateDeviceRequestDto {
    /// Stable identifier the device's agent publishes under (matches the
    /// agent's `--device-id`). Must be globally unique.
    #[schema(example = "lab-pi-1")]
    pub agent_id: String,
    #[schema(example = "Lab Pi #1")]
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    /// Optional vehicle to assign the device to at creation time.
    #[serde(default)]
    pub vehicle_id: Option<String>,
}

/// Update a device's display metadata. Only `name` and `description` are
/// editable here; vehicle assignment uses the dedicated
/// `PUT /devices/{id}/vehicle` endpoint to keep its semantics explicit.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDeviceRequestDto {
    #[schema(example = "Lab Pi #1")]
    pub name: String,
    /// Pass `null` or an empty string to clear the description.
    #[serde(default)]
    pub description: Option<String>,
}

/// Assign or clear a device's vehicle. `vehicleId == null` removes the
/// assignment.
#[derive(Debug, Clone, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AssignDeviceVehicleRequestDto {
    #[serde(default)]
    pub vehicle_id: Option<String>,
}
