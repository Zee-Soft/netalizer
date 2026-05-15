pub(crate) mod auth;
pub(crate) mod builtins;
pub(crate) mod config;
pub(crate) mod live_source;
pub(crate) mod repository;
pub(crate) mod response;
pub(crate) mod source;
pub(crate) mod storage;

use std::{
    collections::BTreeMap,
    collections::HashMap,
    io::Write,
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::{Context, Result};
use auth::{AuthService, AuthenticatedToken};
use axum::{
    Json, Router,
    extract::{
        DefaultBodyLimit, Multipart, Path as AxumPath, Query, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::get,
};
use binary_parser::{
    Buffer, Number, ProcessedState, number_from_str, number_is_zero, number_one, number_to_f64,
    number_zero,
};
use chrono::Duration;
use config::AppConfig;
use indexmap::IndexMap;
use message_parser::MessageParser;
use protocol_to_hook::{ExpressionValue, gen_expression, validate_expression};
use repository::{
    CaptureDecodeSectorWrite, DbCapture, DbCaptureDecodeSector, DbDevice, DbFleet,
    DbGlobalProtocol, DbGroupMember, DbGroupMembership, DbProtocolDatabase, DbScopedTeamAccess,
    DbScopedUserAccess, DbUser, DbVehicle, DbVehiclePlatform, DbVehiclePlatformVersion, Repository,
    ScopedAccessPolicy,
};
use response::{
    AccessPolicyDto, AddGroupMemberRequestDto, AddTeamMemberRequestDto,
    AssignDeviceVehicleRequestDto, CaptureGroupGrantDto, CaptureRecordDto, CreateDeviceRequestDto,
    CreateFleetRequestDto, CreateGroupRequestDto, CreatePlatformRequestDto,
    CreatePlatformVersionRequestDto, CreateTeamRequestDto, CreateVehicleRequestDto,
    DeviceLiveInterfaceDto, DeviceLiveStateDto, DeviceRecordDto, ErrorResponseDto,
    EvaluateCaptureSignalPointDto, EvaluateCaptureSignalRequestDto,
    EvaluateCaptureSignalResponseDto, EvaluateExpressionRequestDto, EvaluateExpressionResponseDto,
    EvaluateSignalPointDto, EvaluateSignalRequestDto, EvaluateSignalResponseDto,
    ExpressionFilterMessageDto, FleetRecordDto, GlobalProtocolRecordDto,
    GrantScopedTeamAccessRequestDto, GrantScopedUserAccessRequestDto, GroupDto, GroupMemberDto,
    GroupRoleDto, HealthResponseDto, MessagePageFiltersDto, ParseCaptureRequestDto,
    ParsedCaptureDto, ParsedCaptureMessagesPageDto, ParsedMessageDto, PermissionLevelDto,
    ProtocolDatabaseRecordDto, ProtocolSummaryDto, ScopedTeamAccessDto, ScopedUserAccessDto,
    ShareCaptureWithGroupRequestDto, SignalNodeDto, SignalValueDto, TeamDto, TeamMemberDto,
    UpdateCaptureRequestDto, UpdateDeviceRequestDto, UpdatePlatformVersionRequestDto,
    UploadCaptureResponseDto, UploadGlobalProtocolRequestDto, UploadGlobalProtocolResponseDto,
    UploadProtocolDatabaseRequestDto, UploadProtocolDatabaseResponseDto, VehicleContextResponseDto,
    VehiclePlatformRecordDto, VehiclePlatformVersionRecordDto, VehicleRecordDto,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use source::parse_capture_frames;
use storage::CaptureStorage;
use tempfile::Builder as TempFileBuilder;
use tower_http::cors::CorsLayer;
use utoipa::OpenApi;
use utoipa_scalar::Scalar;
use uuid::Uuid;

#[derive(Clone)]
struct AppState {
    protocol_root: Arc<PathBuf>,
    /// Optional secondary protocol root with DBC files. Loaded recursively
    /// after `protocol_root` when building the per-request message parser.
    dbc_root: Option<Arc<PathBuf>>,
    /// Read-only catalog of built-in platforms, one per `*.dbc` directly
    /// inside `dbc_root`. Surfaced through the regular `/platforms` API so
    /// the frontend treats them uniformly with user-created platforms.
    builtin_platforms: Arc<builtins::BuiltinCatalog>,
    repository: Arc<Repository>,
    storage: Arc<CaptureStorage>,
    auth: Arc<AuthService>,
    decode_sector_size: usize,
    dev_auth_subject: Option<String>,
    live_source: live_source::LiveSource,
}

#[derive(OpenApi)]
#[openapi(
    paths(
        health,
        evaluate_expression,
        evaluate_signal,
        evaluate_capture_signal,
        upload_capture,
        list_databases,
        upload_database,
        list_vehicle_context,
        create_fleet,
        list_fleet_user_access,
        grant_fleet_user_access,
        list_fleet_team_access,
        grant_fleet_team_access,
        create_vehicle,
        list_vehicle_user_access,
        grant_vehicle_user_access,
        list_vehicle_team_access,
        grant_vehicle_team_access,
        create_vehicle_platform,
        list_vehicle_platforms,
        list_vehicle_platform_user_access,
        grant_vehicle_platform_user_access,
        list_vehicle_platform_team_access,
        grant_vehicle_platform_team_access,
        list_platform_versions,
        get_latest_platform_version,
        create_platform_version,
        duplicate_platform_version,
        update_platform_version,
        list_global_protocols,
        upload_global_protocol,
        delete_global_protocol,
        get_global_protocol_content,
        delete_protocol_database,
        list_captures,
        delete_capture,
        update_capture,
        parse_saved_capture,
        list_capture_messages,
        create_group,
        list_groups,
        add_group_member,
        create_team,
        list_teams,
        add_team_member,
        share_capture_with_group
    ),
    components(schemas(
        HealthResponseDto,
        ErrorResponseDto,
        ParseCaptureRequestDto,
        UploadProtocolDatabaseRequestDto,
        CreateFleetRequestDto,
        CreateVehicleRequestDto,
        CreatePlatformRequestDto,
        ParsedCaptureDto,
        ParsedMessageDto,
        ProtocolSummaryDto,
        SignalNodeDto,
        SignalValueDto,
        ExpressionFilterMessageDto,
        EvaluateExpressionRequestDto,
        EvaluateExpressionResponseDto,
        EvaluateCaptureSignalPointDto,
        EvaluateCaptureSignalRequestDto,
        EvaluateCaptureSignalResponseDto,
        EvaluateSignalPointDto,
        EvaluateSignalRequestDto,
        EvaluateSignalResponseDto,
        AccessPolicyDto,
        PermissionLevelDto,
        GroupRoleDto,
        CaptureRecordDto,
        ProtocolDatabaseRecordDto,
        FleetRecordDto,
        VehicleRecordDto,
        VehiclePlatformRecordDto,
        VehiclePlatformVersionRecordDto,
        CreatePlatformVersionRequestDto,
        UpdatePlatformVersionRequestDto,
        UpdateCaptureRequestDto,
        GlobalProtocolRecordDto,
        UploadGlobalProtocolRequestDto,
        UploadGlobalProtocolResponseDto,
        VehicleContextResponseDto,
        ScopedUserAccessDto,
        UploadCaptureResponseDto,
        UploadProtocolDatabaseResponseDto,
        MessagePageFiltersDto,
        ParsedCaptureMessagesPageDto,
        GroupMemberDto,
        GroupDto,
        CreateGroupRequestDto,
        AddGroupMemberRequestDto,
        TeamMemberDto,
        TeamDto,
        CreateTeamRequestDto,
        AddTeamMemberRequestDto,
        GrantScopedUserAccessRequestDto,
        GrantScopedTeamAccessRequestDto,
        ScopedTeamAccessDto,
        ShareCaptureWithGroupRequestDto,
        CaptureGroupGrantDto,
        DeviceRecordDto,
        DeviceLiveStateDto,
        DeviceLiveInterfaceDto,
        CreateDeviceRequestDto,
        UpdateDeviceRequestDto,
        AssignDeviceVehicleRequestDto
    )),
    tags(
        (
            name = "netalizer_server",
            description = "Endpoints for ingesting packet captures, decoding packets into flattened and hierarchical signal views, evaluating expressions, and managing persisted capture ownership and group sharing."
        )
    )
)]
pub(crate) struct ApiDoc;

#[derive(Debug, Clone)]
struct CurrentUser {
    record: DbUser,
}

struct UploadedFile {
    file_name: String,
    content_type: Option<String>,
    bytes: Vec<u8>,
}

struct UploadedMultipartPayload {
    file: UploadedFile,
    fields: HashMap<String, String>,
}

#[derive(Debug, Clone, Copy, Default)]
struct VehicleScopeContext {
    vehicle_id: Option<Uuid>,
    platform_id: Option<Uuid>,
}

impl VehicleScopeContext {
    fn from_vehicle(vehicle: &DbVehicle) -> Self {
        Self {
            vehicle_id: Some(vehicle.id),
            platform_id: Some(vehicle.platform_id),
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CaptureMessagesQuery {
    offset: Option<usize>,
    limit: Option<usize>,
    query: Option<String>,
    protocol: Option<String>,
    source: Option<String>,
    destination: Option<String>,
    expression: Option<String>,
    replay_elapsed_ms: Option<u64>,
}

#[derive(Debug, Clone)]
struct NormalizedCaptureMessagesQuery {
    offset: usize,
    limit: usize,
    query: Option<String>,
    protocol: Option<String>,
    source: Vec<String>,
    destination: Vec<String>,
    expression: Option<String>,
    replay_elapsed_ms: Option<u64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AnalysisSocketAuthQuery {
    access_token: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AnalysisSocketFiltersInput {
    query: Option<String>,
    protocol: Option<String>,
    #[serde(default)]
    source: Vec<String>,
    #[serde(default)]
    destination: Vec<String>,
    expression: Option<String>,
    replay_elapsed_ms: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AnalysisSocketSignalDefinitionInput {
    signal_id: String,
    name: String,
    value_expression: String,
    #[serde(default)]
    include_expression: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum AnalysisSocketClientMessage {
    /// Replace the active filter set. Server resets viewport state and emits a
    /// `cachePurged` event so the grid drops its current Infinite Row Model
    /// cache and re-asks for blocks.
    SetFilters {
        #[serde(default)]
        action_id: Option<String>,
        #[serde(default)]
        filters: AnalysisSocketFiltersInput,
    },
    /// Declare the row range the client is viewing. Server stores the
    /// viewport on the session and replies with a `block` covering it.
    /// Modeled on ag-grid's Viewport / Server-Side Row Model semantics:
    /// the client owns the viewport bounds, the server owns the data.
    SetViewport {
        #[serde(default)]
        action_id: Option<String>,
        start_row: usize,
        end_row: usize,
    },
    /// Subscribe to a derived-signal series. Server pushes a `signalSeries`
    /// event for each definition and re-pushes when underlying state changes.
    SubscribeSignals {
        #[serde(default)]
        action_id: Option<String>,
        subscription_id: String,
        #[serde(default)]
        definitions: Vec<AnalysisSocketSignalDefinitionInput>,
    },
    UnsubscribeSignals {
        #[serde(default)]
        action_id: Option<String>,
        subscription_id: String,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
enum AnalysisSocketErrorScope {
    Session,
    Messages,
    Signals,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct AnalysisSocketSignalSeries {
    signal_id: String,
    name: String,
    matched_count: usize,
    points: Vec<EvaluateCaptureSignalPointDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum AnalysisSocketServerMessage {
    /// Response to `setViewport`. `last_row` is `Some` when the server knows
    /// the total matching count and the block reaches the end of the dataset.
    Block {
        #[serde(skip_serializing_if = "Option::is_none")]
        action_id: Option<String>,
        start_row: usize,
        end_row: usize,
        rows: Vec<ParsedMessageDto>,
        #[serde(skip_serializing_if = "Option::is_none")]
        last_row: Option<usize>,
        protocols: Vec<ProtocolSummaryDto>,
        total_matching: usize,
    },
    /// Tells the client to purge its Infinite Row Model cache and re-fetch.
    /// Emitted after `setFilters` and after live data invalidates the cache.
    CachePurged {
        #[serde(skip_serializing_if = "Option::is_none")]
        action_id: Option<String>,
        total_matching: usize,
        protocols: Vec<ProtocolSummaryDto>,
    },
    /// Live dataset transaction: batched add / update / remove operations.
    /// Modeled on ag-grid's `applyTransaction` API.
    ///
    /// - `add`: rows appended to the end of the dataset (Wireshark-style live
    ///   tail). The client must grow its row count to `total_matching`.
    /// - `update`: in-place row mutations the client applies via
    ///   `getRowNode(id).setData(row)`.
    /// - `remove`: ids of rows that no longer exist. Because the Infinite Row
    ///   Model cannot punch holes, the client purges its cache when this
    ///   array is non-empty.
    ///
    /// `total_matching` is always provided so the client can keep its grid
    /// row count in sync. `last_row` is `Some` once the dataset is sealed
    /// (e.g. the capture finished ingesting).
    #[allow(dead_code)]
    Transaction {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        add: Vec<ParsedMessageDto>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        update: Vec<ParsedMessageDto>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        remove: Vec<String>,
        total_matching: usize,
        #[serde(skip_serializing_if = "Option::is_none")]
        last_row: Option<usize>,
    },
    /// Snapshot of a derived-signal subscription.
    SignalSeries {
        #[serde(skip_serializing_if = "Option::is_none")]
        action_id: Option<String>,
        subscription_id: String,
        series: AnalysisSocketSignalSeries,
    },
    Error {
        #[serde(skip_serializing_if = "Option::is_none")]
        action_id: Option<String>,
        scope: AnalysisSocketErrorScope,
        message: String,
    },
}

#[derive(Debug, Clone, Default)]
struct DecodedCapture {
    messages: Vec<ParsedMessageDto>,
    protocols: Vec<ProtocolSummaryDto>,
    signal_formats: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct StoredDecodedSector {
    messages: Vec<ParsedMessageDto>,
    #[serde(default)]
    signal_formats: BTreeMap<String, String>,
}

const DEFAULT_MESSAGE_PAGE_SIZE: usize = 100;
const MAX_MESSAGE_PAGE_SIZE: usize = 500;
const MAX_FULL_CAPTURE_MESSAGES: usize = 2_000;

type ApiResult<T> = Result<T, (StatusCode, Json<ErrorResponseDto>)>;

#[tokio::main]
async fn main() -> Result<()> {
    env_logger::init();

    let config = AppConfig::from_env()?;
    let repository = Arc::new(Repository::connect(&config.database_url).await?);
    let storage = Arc::new(CaptureStorage::new(&config.s3)?);
    let auth = Arc::new(AuthService::new(config.keycloak));
    let live_source =
        live_source::LiveSource::start(config.nats_url.as_deref(), &config.nats_subject_prefix)
            .await
            .context("failed to start live source")?;

    // Eagerly validate protocol/DBC roots at boot so operators see a
    // concrete count (and any parse warnings) before traffic arrives,
    // instead of finding out via per-request decode failures.
    log::info!(
        "Protocol root: {} (exists: {})",
        config.protocol_root.display(),
        config.protocol_root.exists()
    );
    if let Some(dbc_root) = config.dbc_root.as_deref() {
        log::info!(
            "DBC root: {} (exists: {})",
            dbc_root.display(),
            dbc_root.exists()
        );
    } else {
        log::info!("DBC root: (not configured)");
    }
    if let Err(error) =
        build_message_parser(config.protocol_root.as_path(), config.dbc_root.as_deref())
    {
        log::warn!("Initial protocol load failed: {error:#}");
    }

    let builtin_platforms = Arc::new(builtins::BuiltinCatalog::from_root(
        config.dbc_root.as_deref(),
    ));
    log::info!(
        "Built-in platforms discovered: {}",
        builtin_platforms.len()
    );

    let state = AppState {
        protocol_root: Arc::new(config.protocol_root.clone()),
        dbc_root: config.dbc_root.clone().map(Arc::new),
        builtin_platforms,
        repository,
        storage,
        auth,
        decode_sector_size: config.decode_sector_size,
        dev_auth_subject: config.dev_auth_subject,
        live_source,
    };

    let app = Router::new()
        .route("/health", get(health))
        .route("/docs", get(scalar_docs))
        .route("/openapi.json", get(openapi_json))
        .route(
            "/evaluate-expression",
            axum::routing::post(evaluate_expression),
        )
        .route("/evaluate-signal", axum::routing::post(evaluate_signal))
        .route(
            "/captures/:capture_id/signals/evaluate",
            axum::routing::post(evaluate_capture_signal),
        )
        .route("/databases", get(list_databases).post(upload_database))
        .route(
            "/databases/:database_id",
            axum::routing::delete(delete_protocol_database).put(update_protocol_database),
        )
        .route("/databases/:database_id/content", get(get_database_content))
        .route("/vehicle-context", get(list_vehicle_context))
        .route("/fleets", axum::routing::post(create_fleet))
        .route(
            "/fleets/:fleet_id/users",
            get(list_fleet_user_access).post(grant_fleet_user_access),
        )
        .route(
            "/fleets/:fleet_id/teams",
            get(list_fleet_team_access).post(grant_fleet_team_access),
        )
        .route("/vehicles", axum::routing::post(create_vehicle))
        .route(
            "/vehicles/:vehicle_id/users",
            get(list_vehicle_user_access).post(grant_vehicle_user_access),
        )
        .route(
            "/vehicles/:vehicle_id/teams",
            get(list_vehicle_team_access).post(grant_vehicle_team_access),
        )
        .route(
            "/platforms",
            get(list_vehicle_platforms).post(create_vehicle_platform),
        )
        .route(
            "/platforms/:platform_id/users",
            get(list_vehicle_platform_user_access).post(grant_vehicle_platform_user_access),
        )
        .route(
            "/platforms/:platform_id/teams",
            get(list_vehicle_platform_team_access).post(grant_vehicle_platform_team_access),
        )
        .route(
            "/platforms/:platform_id/versions",
            get(list_platform_versions).post(create_platform_version),
        )
        .route(
            "/platforms/:platform_id/versions/:version_id/duplicate",
            axum::routing::post(duplicate_platform_version),
        )
        .route(
            "/platforms/:platform_id/versions/:version_id",
            axum::routing::patch(update_platform_version),
        )
        .route(
            "/platforms/:platform_id/versions/latest",
            get(get_latest_platform_version),
        )
        .route(
            "/global-protocols",
            get(list_global_protocols).post(upload_global_protocol),
        )
        .route(
            "/global-protocols/:protocol_id",
            axum::routing::delete(delete_global_protocol).put(update_global_protocol),
        )
        .route(
            "/global-protocols/:protocol_id/content",
            get(get_global_protocol_content),
        )
        .route("/captures", get(list_captures).post(upload_capture))
        .route("/captures/:capture_id/parsed", get(parse_saved_capture))
        .route("/captures/:capture_id/messages", get(list_capture_messages))
        .route(
            "/captures/:capture_id/analysis/ws",
            get(capture_analysis_socket),
        )
        .route(
            "/captures/:capture_id",
            axum::routing::patch(update_capture).delete(delete_capture),
        )
        .route(
            "/captures/:capture_id/shares/groups",
            axum::routing::post(share_capture_with_group),
        )
        .route("/groups", get(list_groups).post(create_group))
        .route(
            "/groups/:group_id/members",
            axum::routing::post(add_group_member),
        )
        .route("/teams", get(list_teams).post(create_team))
        .route(
            "/teams/:team_id/members",
            axum::routing::post(add_team_member),
        )
        .route("/devices", get(list_devices).post(create_device))
        .route(
            "/devices/:device_id",
            get(get_device).put(update_device).delete(delete_device),
        )
        .route(
            "/devices/:device_id/vehicle",
            axum::routing::put(assign_device_vehicle),
        )
        .route("/devices/:device_id/live/ws", get(device_live_socket))
        .layer(DefaultBodyLimit::max(1024 * 1024 * 1024))
        .layer(CorsLayer::permissive())
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(&config.bind)
        .await
        .with_context(|| format!("Failed to bind to {}", config.bind))?;

    log::info!("netalizer_server listening on http://{}", config.bind);
    axum::serve(listener, app).await?;
    Ok(())
}

#[utoipa::path(
    get,
    path = "/health",
    tag = "netalizer_server",
    summary = "Check service health",
    description = "Returns a lightweight health payload that confirms the API process is running and identifies the service instance answering the request.",
    responses(
        (status = 200, description = "Health probe succeeded. The response body indicates the service is up and includes the stable service name used by local tooling and observability.", body = HealthResponseDto)
    )
)]
async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!(HealthResponseDto {
        ok: true,
        service: "netalizer_server".to_string(),
    }))
}

async fn openapi_json() -> Json<utoipa::openapi::OpenApi> {
    Json(ApiDoc::openapi())
}

async fn scalar_docs() -> Html<String> {
    Html(Scalar::new(ApiDoc::openapi()).to_html())
}

#[utoipa::path(
    post,
    path = "/evaluate-expression",
    tag = "netalizer_server",
    summary = "Evaluate an expression against decoded messages",
    description = "Runs a boolean-like expression against the flattened signal map of each provided message and returns the ids of the messages that matched. The endpoint does not fetch captures from storage; it only evaluates the request payload supplied by the caller.",
    request_body = EvaluateExpressionRequestDto,
    responses(
        (status = 200, description = "Expression evaluation completed successfully. The response contains the number of matching messages together with the ids of the messages whose flattened signals satisfied the expression.", body = EvaluateExpressionResponseDto),
        (status = 400, description = "The expression request was invalid, for example because the payload structure was malformed or the expression could not be interpreted.", body = ErrorResponseDto)
    )
)]
async fn evaluate_expression(
    Json(request): Json<EvaluateExpressionRequestDto>,
) -> ApiResult<impl IntoResponse> {
    if request.expression.trim().is_empty() {
        let matching_ids = request
            .messages
            .into_iter()
            .map(|message| message.id)
            .collect::<Vec<_>>();

        return Ok((
            StatusCode::OK,
            Json(EvaluateExpressionResponseDto {
                matched_count: matching_ids.len(),
                matching_ids,
            }),
        ));
    }

    validate_expression(
        &ExpressionValue::String(request.expression.clone()),
        &HashMap::new(),
        "",
    )
    .map_err(|error| bad_request_error(error.to_string()))?;

    let expression = gen_expression(
        &ExpressionValue::String(request.expression.clone()),
        &HashMap::new(),
        "",
    );

    let matching_ids = request
        .messages
        .iter()
        .filter(|message| evaluate_message_expression(&expression, message))
        .map(|message| message.id.clone())
        .collect::<Vec<_>>();

    Ok((
        StatusCode::OK,
        Json(EvaluateExpressionResponseDto {
            matched_count: matching_ids.len(),
            matching_ids,
        }),
    ))
}

#[utoipa::path(
    post,
    path = "/evaluate-signal",
    tag = "netalizer_server",
    summary = "Evaluate a signal against decoded messages",
    description = "Runs a value expression and an include-expression against the flattened signal map of each provided message and returns the resulting signal points.",
    request_body = EvaluateSignalRequestDto,
    responses(
        (status = 200, description = "Signal evaluation completed successfully. The response contains one point per included message for which the value expression produced a result.", body = EvaluateSignalResponseDto),
        (status = 400, description = "The signal request was invalid, for example because the value expression was blank or the payload could not be interpreted.", body = ErrorResponseDto)
    )
)]
async fn evaluate_signal(
    Json(request): Json<EvaluateSignalRequestDto>,
) -> ApiResult<impl IntoResponse> {
    if request.value_expression.trim().is_empty() {
        return Err(bad_request_error("Value expression is required"));
    }

    validate_expression(
        &ExpressionValue::String(request.value_expression.clone()),
        &HashMap::new(),
        "",
    )
    .map_err(|error| bad_request_error(error.to_string()))?;

    if !request.include_expression.trim().is_empty() {
        validate_expression(
            &ExpressionValue::String(request.include_expression.clone()),
            &HashMap::new(),
            "",
        )
        .map_err(|error| bad_request_error(error.to_string()))?;
    }

    let value_expression = gen_expression(
        &ExpressionValue::String(request.value_expression.clone()),
        &HashMap::new(),
        "",
    );
    let include_expression = if request.include_expression.trim().is_empty() {
        None
    } else {
        Some(gen_expression(
            &ExpressionValue::String(request.include_expression.clone()),
            &HashMap::new(),
            "",
        ))
    };

    let points = request
        .messages
        .iter()
        .filter(|message| {
            include_expression
                .as_ref()
                .is_none_or(|expression| evaluate_message_expression(expression, message))
        })
        .filter_map(|message| {
            solve_message_expression(&value_expression, message).map(|value| {
                EvaluateSignalPointDto {
                    message_id: message.id.clone(),
                    value: number_to_signal_value(&value),
                }
            })
        })
        .collect::<Vec<_>>();

    Ok((
        StatusCode::OK,
        Json(EvaluateSignalResponseDto {
            matched_count: points.len(),
            points,
        }),
    ))
}

#[utoipa::path(
    post,
    path = "/captures/{capture_id}/signals/evaluate",
    tag = "netalizer_server",
    summary = "Evaluate a derived signal across a persisted capture",
    description = "Loads decoded sectors for a persisted capture, evaluates the supplied value and include expressions on the server, and returns timestamped signal points for the entire accessible capture.",
    params(
        ("capture_id" = String, Path, description = "Persistent capture id to evaluate the derived signal against.")
    ),
    request_body = EvaluateCaptureSignalRequestDto,
    responses(
        (status = 200, description = "Signal evaluation completed successfully across the persisted capture.", body = EvaluateCaptureSignalResponseDto),
        (status = 400, description = "The signal request was invalid, for example because the value expression was blank or malformed.", body = ErrorResponseDto),
        (status = 401, description = "The caller was not authenticated.", body = ErrorResponseDto),
        (status = 404, description = "No persisted capture matching the supplied id was found for the caller, or the caller lacks permission to access it.", body = ErrorResponseDto),
        (status = 500, description = "The service failed while loading decoded sectors or evaluating the signal.", body = ErrorResponseDto)
    )
)]
async fn evaluate_capture_signal(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(capture_id): AxumPath<Uuid>,
    Json(request): Json<EvaluateCaptureSignalRequestDto>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    let capture = state
        .repository
        .get_accessible_capture(capture_id, current_user.record.id)
        .await
        .map_err(internal_error)?
        .ok_or_else(|| not_found_error("Capture not found or not accessible"))?;

    let response =
        evaluate_capture_signal_response(&state, &capture, current_user.record.id, &request)
            .await?;

    Ok((StatusCode::OK, Json(response)))
}

async fn evaluate_capture_signal_response(
    state: &AppState,
    capture: &DbCapture,
    user_id: Uuid,
    request: &EvaluateCaptureSignalRequestDto,
) -> ApiResult<EvaluateCaptureSignalResponseDto> {
    let _ = user_id;

    if request.value_expression.trim().is_empty() {
        return Err(bad_request_error("Value expression is required"));
    }

    validate_expression(
        &ExpressionValue::String(request.value_expression.clone()),
        &HashMap::new(),
        "",
    )
    .map_err(|error| bad_request_error(error.to_string()))?;

    if !request.include_expression.trim().is_empty() {
        validate_expression(
            &ExpressionValue::String(request.include_expression.clone()),
            &HashMap::new(),
            "",
        )
        .map_err(|error| bad_request_error(error.to_string()))?;
    }

    let value_expression = gen_expression(
        &ExpressionValue::String(request.value_expression.clone()),
        &HashMap::new(),
        "",
    );
    let include_expression = if request.include_expression.trim().is_empty() {
        None
    } else {
        Some(gen_expression(
            &ExpressionValue::String(request.include_expression.clone()),
            &HashMap::new(),
            "",
        ))
    };

    let sectors = ensure_capture_decode_sectors(state, capture, user_id).await?;
    let mut points = Vec::new();
    let mut replay_start = None;

    for sector in sectors {
        let stored: StoredDecodedSector = state
            .storage
            .get_json(&sector.s3_key)
            .await
            .map_err(internal_error)?;

        for message in stored.messages {
            if !message_is_within_replay_window(
                &mut replay_start,
                request.replay_elapsed_ms,
                &message.timestamp,
            ) {
                continue;
            }

            let expression_message = ExpressionFilterMessageDto {
                id: message.id.clone(),
                flattened_signals: flatten_signal_tree(&message.signal_tree),
            };

            if include_expression.as_ref().is_some_and(|expression| {
                !evaluate_message_expression(expression, &expression_message)
            }) {
                continue;
            }

            let Some(value) = solve_message_expression(&value_expression, &expression_message)
            else {
                continue;
            };

            points.push(EvaluateCaptureSignalPointDto {
                message_id: message.id,
                index: message.index,
                timestamp: message.timestamp,
                value: number_to_signal_value(&value),
            });
        }
    }

    Ok(EvaluateCaptureSignalResponseDto {
        matched_count: points.len(),
        points,
    })
}

#[utoipa::path(
    post,
    path = "/captures",
    tag = "netalizer_server",
    summary = "Upload and persist a capture",
    description = "Stores a packet capture in object storage, creates a persistent metadata record, decodes the capture into cached sectors, and returns the persisted capture record together with the first message page so the client can render immediately.",
    request_body(
        content = ParseCaptureRequestDto,
        content_type = "multipart/form-data",
        description = "Multipart form-data payload containing the packet capture file to persist, decode, and seed with the first message page. The uploaded file must be provided in the `file` field."
    ),
    responses(
        (status = 201, description = "The capture was persisted successfully. The response includes the durable capture record, ownership metadata, decoded message counts, and the first paged window of parsed messages for immediate client use.", body = UploadCaptureResponseDto),
        (status = 400, description = "The upload request was invalid, such as a missing `file` part, malformed multipart payload, or otherwise unsupported upload content.", body = ErrorResponseDto),
        (status = 401, description = "The caller was not authenticated, so the server could not create a persisted capture owned by a user identity.", body = ErrorResponseDto),
        (status = 500, description = "Persistence failed while writing the raw capture, decoding messages, caching decoded sectors, or committing metadata to the database.", body = ErrorResponseDto)
    )
)]
async fn upload_capture(
    State(state): State<AppState>,
    headers: HeaderMap,
    multipart: Multipart,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    let upload = read_multipart_upload(multipart).await?;
    let capture_kind = resolve_capture_kind(
        upload.fields.get("kind").map(String::as_str),
        &upload.file.file_name,
        &upload.file.bytes,
    )?;
    let vehicle_scope =
        if let Some(vehicle_id) = parse_optional_uuid_field(&upload.fields, "vehicleId")? {
            let vehicle = state
                .repository
                .get_vehicle(vehicle_id, current_user.record.id)
                .await
                .map_err(internal_error)?
                .ok_or_else(|| bad_request_error("Selected vehicle was not found"))?;
            if !state
                .repository
                .user_can_write_vehicle(vehicle_id, current_user.record.id)
                .await
                .map_err(internal_error)?
            {
                return Err(forbidden_error(
                    "You do not have permission to upload captures for this vehicle",
                ));
            }
            VehicleScopeContext::from_vehicle(&vehicle)
        } else {
            VehicleScopeContext::default()
        };
    let parser = if capture_kind == "signal" {
        None
    } else {
        Some(
            build_message_parser_for_scope(&state, current_user.record.id, vehicle_scope)
                .await
                .map_err(internal_error)?,
        )
    };

    let object_id = Uuid::new_v4();
    let checksum_sha256 = sha256_hex(&upload.file.bytes);
    let s3_key = state
        .storage
        .put_capture(
            &current_user.record.external_subject,
            object_id,
            &upload.file.file_name,
            &upload.file.bytes,
        )
        .await
        .map_err(internal_error)?;

    let capture = state
        .repository
        .create_capture(
            current_user.record.id,
            &upload.file.file_name,
            upload.file.content_type.as_deref(),
            upload.file.bytes.len() as i64,
            state.storage.bucket(),
            &s3_key,
            &checksum_sha256,
            vehicle_scope.vehicle_id,
            &capture_kind,
        )
        .await
        .map_err(internal_error)?;

    let decoded = if let Some(parser) = parser.as_ref() {
        let decoded = decode_capture(parser, &upload.file.file_name, &upload.file.bytes)
            .map_err(internal_error)?;
        cache_decoded_capture(&state, capture.id, &decoded)
            .await
            .map_err(internal_error)?;
        decoded
    } else {
        DecodedCapture::default()
    };

    let capture = state
        .repository
        .get_accessible_capture(capture.id, current_user.record.id)
        .await
        .map_err(internal_error)?
        .ok_or_else(|| internal_error("Capture disappeared after decode cache write"))?;

    let first_page_query = NormalizedCaptureMessagesQuery {
        offset: 0,
        limit: DEFAULT_MESSAGE_PAGE_SIZE.min(decoded.messages.len()),
        query: None,
        protocol: None,
        source: Vec::new(),
        destination: Vec::new(),
        expression: None,
        replay_elapsed_ms: None,
    };
    let first_page = build_messages_page_from_messages(
        &capture,
        &decoded.protocols,
        &decoded.signal_formats,
        &decoded.messages,
        &first_page_query,
        decoded.messages.len(),
    );

    Ok((
        StatusCode::CREATED,
        Json(UploadCaptureResponseDto {
            capture: map_capture_record(&capture),
            first_page,
        }),
    ))
}

#[utoipa::path(
    get,
    path = "/vehicle-context",
    tag = "netalizer_server",
    summary = "List fleets, vehicles, and vehicle types",
    description = "Returns the authenticated caller's persisted fleet hierarchy and vehicle types so protocol overlays and decode selection can target a fleet, a vehicle, or a vehicle type.",
    responses(
        (status = 200, description = "The fleet hierarchy was loaded successfully.", body = VehicleContextResponseDto),
        (status = 401, description = "The caller was not authenticated.", body = ErrorResponseDto),
        (status = 500, description = "The service failed while loading the fleet hierarchy.", body = ErrorResponseDto)
    )
)]
async fn list_vehicle_context(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    let fleets = state
        .repository
        .list_fleets_for_user(current_user.record.id)
        .await
        .map_err(internal_error)?;
    let vehicles = state
        .repository
        .list_vehicles_for_user(current_user.record.id)
        .await
        .map_err(internal_error)?;
    let vehicle_platforms = state
        .repository
        .list_vehicle_platforms_for_user(current_user.record.id)
        .await
        .map_err(internal_error)?;

    let mut vehicles_by_fleet: HashMap<Uuid, Vec<VehicleRecordDto>> = HashMap::new();
    for vehicle in vehicles {
        vehicles_by_fleet
            .entry(vehicle.fleet_id)
            .or_default()
            .push(map_vehicle_record(&vehicle));
    }

    let hierarchy = fleets
        .into_iter()
        .map(|fleet| {
            let vehicles = vehicles_by_fleet.remove(&fleet.id).unwrap_or_default();
            map_fleet_record(&fleet, vehicles)
        })
        .collect::<Vec<_>>();

    // Built-in platforms come first so users see the curated list above
    // their own uploads.
    let mut platforms: Vec<VehiclePlatformRecordDto> = state
        .builtin_platforms
        .platforms()
        .iter()
        .map(map_builtin_platform_record)
        .collect();
    platforms.extend(vehicle_platforms.iter().map(map_vehicle_platform_record));

    Ok((
        StatusCode::OK,
        Json(VehicleContextResponseDto {
            fleets: hierarchy,
            platforms,
        }),
    ))
}

#[utoipa::path(
    post,
    path = "/fleets",
    tag = "netalizer_server",
    summary = "Create a fleet",
    request_body = CreateFleetRequestDto,
    responses(
        (status = 201, description = "The fleet was created successfully.", body = FleetRecordDto),
        (status = 400, description = "The request was invalid.", body = ErrorResponseDto),
        (status = 401, description = "The caller was not authenticated.", body = ErrorResponseDto),
        (status = 500, description = "The service failed while creating the fleet.", body = ErrorResponseDto)
    )
)]
async fn create_fleet(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<CreateFleetRequestDto>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    let name = require_non_empty_text(&request.name, "name")?;
    let slug = require_non_empty_text(&request.slug, "slug")?;
    let fleet = state
        .repository
        .create_fleet(
            current_user.record.id,
            name,
            slug,
            request
                .description
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty()),
        )
        .await
        .map_err(internal_error)?;

    Ok((
        StatusCode::CREATED,
        Json(map_fleet_record(&fleet, Vec::new())),
    ))
}

#[utoipa::path(
    get,
    path = "/fleets/{fleet_id}/users",
    tag = "netalizer_server",
    summary = "List fleet user access",
    params(
        ("fleet_id" = String, Path, description = "Persistent fleet id whose user grants should be listed.")
    ),
    responses(
        (status = 200, description = "Fleet access grants were loaded successfully.", body = [ScopedUserAccessDto]),
        (status = 401, description = "The caller was not authenticated.", body = ErrorResponseDto),
        (status = 403, description = "The caller does not have permission to manage this fleet.", body = ErrorResponseDto),
        (status = 500, description = "The service failed while loading fleet grants.", body = ErrorResponseDto)
    )
)]
async fn list_fleet_user_access(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(fleet_id): AxumPath<Uuid>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    if !state
        .repository
        .user_can_manage_fleet(fleet_id, current_user.record.id)
        .await
        .map_err(internal_error)?
    {
        return Err(forbidden_error(
            "You do not have permission to manage this fleet",
        ));
    }

    let grants = state
        .repository
        .list_fleet_user_access(fleet_id)
        .await
        .map_err(internal_error)?;

    Ok((
        StatusCode::OK,
        Json(
            grants
                .into_iter()
                .map(map_scoped_user_access)
                .collect::<ApiResult<Vec<_>>>()?,
        ),
    ))
}

#[utoipa::path(
    post,
    path = "/fleets/{fleet_id}/users",
    tag = "netalizer_server",
    summary = "Grant or update fleet user access",
    params(
        ("fleet_id" = String, Path, description = "Persistent fleet id receiving the user grant.")
    ),
    request_body = GrantScopedUserAccessRequestDto,
    responses(
        (status = 204, description = "Fleet access was granted or updated successfully."),
        (status = 400, description = "The request body was invalid.", body = ErrorResponseDto),
        (status = 401, description = "The caller was not authenticated.", body = ErrorResponseDto),
        (status = 403, description = "The caller does not have permission to manage this fleet.", body = ErrorResponseDto),
        (status = 500, description = "The service failed while writing the fleet grant.", body = ErrorResponseDto)
    )
)]
async fn grant_fleet_user_access(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(fleet_id): AxumPath<Uuid>,
    Json(request): Json<GrantScopedUserAccessRequestDto>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    if !state
        .repository
        .user_can_manage_fleet(fleet_id, current_user.record.id)
        .await
        .map_err(internal_error)?
    {
        return Err(forbidden_error(
            "You do not have permission to manage this fleet",
        ));
    }

    let subject = request.subject.trim();
    if subject.is_empty() {
        return Err(bad_request_error("Member subject is required"));
    }

    let permissions = request.permissions.normalized();
    if permissions.is_empty() {
        return Err(bad_request_error("At least one permission must be granted"));
    }

    let target_user = state
        .repository
        .ensure_user(&AuthenticatedToken {
            subject: subject.to_string(),
            email: request.email.clone(),
            preferred_username: request.preferred_username.clone(),
            display_name: request.display_name.clone(),
        })
        .await
        .map_err(internal_error)?;

    state
        .repository
        .grant_fleet_user_access(
            fleet_id,
            target_user.id,
            current_user.record.id,
            map_access_policy(permissions),
        )
        .await
        .map_err(internal_error)?;

    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/fleets/{fleet_id}/teams",
    tag = "netalizer_server",
    summary = "List fleet team access",
    params(
        ("fleet_id" = String, Path, description = "Persistent fleet id whose team grants should be listed.")
    ),
    responses(
        (status = 200, description = "Fleet team grants were loaded successfully.", body = [ScopedTeamAccessDto]),
        (status = 401, description = "The caller was not authenticated.", body = ErrorResponseDto),
        (status = 403, description = "The caller does not have permission to manage this fleet.", body = ErrorResponseDto),
        (status = 500, description = "The service failed while loading fleet team grants.", body = ErrorResponseDto)
    )
)]
async fn list_fleet_team_access(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(fleet_id): AxumPath<Uuid>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    if !state
        .repository
        .user_can_manage_fleet(fleet_id, current_user.record.id)
        .await
        .map_err(internal_error)?
    {
        return Err(forbidden_error(
            "You do not have permission to manage this fleet",
        ));
    }

    let grants = state
        .repository
        .list_fleet_team_access(fleet_id)
        .await
        .map_err(internal_error)?;

    Ok((
        StatusCode::OK,
        Json(
            grants
                .into_iter()
                .map(map_scoped_team_access)
                .collect::<ApiResult<Vec<_>>>()?,
        ),
    ))
}

#[utoipa::path(
    post,
    path = "/fleets/{fleet_id}/teams",
    tag = "netalizer_server",
    summary = "Grant or update fleet team access",
    params(
        ("fleet_id" = String, Path, description = "Persistent fleet id receiving the team grant.")
    ),
    request_body = GrantScopedTeamAccessRequestDto,
    responses(
        (status = 204, description = "Fleet team access was granted or updated successfully."),
        (status = 400, description = "The request body was invalid.", body = ErrorResponseDto),
        (status = 401, description = "The caller was not authenticated.", body = ErrorResponseDto),
        (status = 403, description = "The caller does not have permission to manage this fleet or team.", body = ErrorResponseDto),
        (status = 500, description = "The service failed while writing the fleet team grant.", body = ErrorResponseDto)
    )
)]
async fn grant_fleet_team_access(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(fleet_id): AxumPath<Uuid>,
    Json(request): Json<GrantScopedTeamAccessRequestDto>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    if !state
        .repository
        .user_can_manage_fleet(fleet_id, current_user.record.id)
        .await
        .map_err(internal_error)?
    {
        return Err(forbidden_error(
            "You do not have permission to manage this fleet",
        ));
    }

    let team_id = parse_uuid_value(&request.team_id, "teamId")?;
    if !state
        .repository
        .user_can_manage_group(team_id, current_user.record.id)
        .await
        .map_err(internal_error)?
    {
        return Err(forbidden_error(
            "You do not have permission to manage this team",
        ));
    }

    let permissions = request.permissions.normalized();
    if permissions.is_empty() {
        return Err(bad_request_error("At least one permission must be granted"));
    }

    state
        .repository
        .grant_fleet_team_access(
            fleet_id,
            team_id,
            current_user.record.id,
            map_access_policy(permissions),
        )
        .await
        .map_err(internal_error)?;

    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/vehicles",
    tag = "netalizer_server",
    summary = "Create a vehicle",
    request_body = CreateVehicleRequestDto,
    responses(
        (status = 201, description = "The vehicle was created successfully.", body = VehicleRecordDto),
        (status = 400, description = "The request was invalid.", body = ErrorResponseDto),
        (status = 401, description = "The caller was not authenticated.", body = ErrorResponseDto),
        (status = 500, description = "The service failed while creating the vehicle.", body = ErrorResponseDto)
    )
)]
async fn create_vehicle(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<CreateVehicleRequestDto>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    let fleet_id = parse_uuid_value(&request.fleet_id, "fleetId")?;
    let platform_id = parse_uuid_value(&request.platform_id, "platformId")?;
    if !state
        .repository
        .user_can_write_fleet(fleet_id, current_user.record.id)
        .await
        .map_err(internal_error)?
    {
        return Err(forbidden_error(
            "You do not have permission to add vehicles to this fleet",
        ));
    }
    if state
        .repository
        .get_vehicle_platform(platform_id, current_user.record.id)
        .await
        .map_err(internal_error)?
        .is_none()
    {
        return Err(bad_request_error("Selected vehicle type was not found"));
    }
    let name = require_non_empty_text(&request.name, "name")?;
    let slug = require_non_empty_text(&request.slug, "slug")?;
    let platform_version_id = match request.platform_version_id.as_deref() {
        Some(value) if !value.is_empty() => Some(parse_uuid_value(value, "platformVersionId")?),
        _ => None,
    };
    let vehicle = state
        .repository
        .create_vehicle(
            current_user.record.id,
            fleet_id,
            platform_id,
            platform_version_id,
            name,
            slug,
            request
                .description
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty()),
        )
        .await
        .map_err(internal_error)?;

    Ok((StatusCode::CREATED, Json(map_vehicle_record(&vehicle))))
}

#[utoipa::path(
    get,
    path = "/vehicles/{vehicle_id}/users",
    tag = "netalizer_server",
    summary = "List vehicle user access",
    params(
        ("vehicle_id" = String, Path, description = "Persistent vehicle id whose user grants should be listed.")
    ),
    responses(
        (status = 200, description = "Vehicle access grants were loaded successfully.", body = [ScopedUserAccessDto]),
        (status = 401, description = "The caller was not authenticated.", body = ErrorResponseDto),
        (status = 403, description = "The caller does not have permission to manage this vehicle.", body = ErrorResponseDto),
        (status = 500, description = "The service failed while loading vehicle grants.", body = ErrorResponseDto)
    )
)]
async fn list_vehicle_user_access(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(vehicle_id): AxumPath<Uuid>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    if !state
        .repository
        .user_can_manage_vehicle(vehicle_id, current_user.record.id)
        .await
        .map_err(internal_error)?
    {
        return Err(forbidden_error(
            "You do not have permission to manage this vehicle",
        ));
    }

    let grants = state
        .repository
        .list_vehicle_user_access(vehicle_id)
        .await
        .map_err(internal_error)?;

    Ok((
        StatusCode::OK,
        Json(
            grants
                .into_iter()
                .map(map_scoped_user_access)
                .collect::<ApiResult<Vec<_>>>()?,
        ),
    ))
}

#[utoipa::path(
    post,
    path = "/vehicles/{vehicle_id}/users",
    tag = "netalizer_server",
    summary = "Grant or update vehicle user access",
    params(
        ("vehicle_id" = String, Path, description = "Persistent vehicle id receiving the user grant.")
    ),
    request_body = GrantScopedUserAccessRequestDto,
    responses(
        (status = 204, description = "Vehicle access was granted or updated successfully."),
        (status = 400, description = "The request body was invalid.", body = ErrorResponseDto),
        (status = 401, description = "The caller was not authenticated.", body = ErrorResponseDto),
        (status = 403, description = "The caller does not have permission to manage this vehicle.", body = ErrorResponseDto),
        (status = 500, description = "The service failed while writing the vehicle grant.", body = ErrorResponseDto)
    )
)]
async fn grant_vehicle_user_access(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(vehicle_id): AxumPath<Uuid>,
    Json(request): Json<GrantScopedUserAccessRequestDto>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    if !state
        .repository
        .user_can_manage_vehicle(vehicle_id, current_user.record.id)
        .await
        .map_err(internal_error)?
    {
        return Err(forbidden_error(
            "You do not have permission to manage this vehicle",
        ));
    }

    let subject = request.subject.trim();
    if subject.is_empty() {
        return Err(bad_request_error("Member subject is required"));
    }

    let permissions = request.permissions.normalized();
    if permissions.is_empty() {
        return Err(bad_request_error("At least one permission must be granted"));
    }

    let target_user = state
        .repository
        .ensure_user(&AuthenticatedToken {
            subject: subject.to_string(),
            email: request.email.clone(),
            preferred_username: request.preferred_username.clone(),
            display_name: request.display_name.clone(),
        })
        .await
        .map_err(internal_error)?;

    state
        .repository
        .grant_vehicle_user_access(
            vehicle_id,
            target_user.id,
            current_user.record.id,
            map_access_policy(permissions),
        )
        .await
        .map_err(internal_error)?;

    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/vehicles/{vehicle_id}/teams",
    tag = "netalizer_server",
    summary = "List vehicle team access",
    params(
        ("vehicle_id" = String, Path, description = "Persistent vehicle id whose team grants should be listed.")
    ),
    responses(
        (status = 200, description = "Vehicle team grants were loaded successfully.", body = [ScopedTeamAccessDto]),
        (status = 401, description = "The caller was not authenticated.", body = ErrorResponseDto),
        (status = 403, description = "The caller does not have permission to manage this vehicle.", body = ErrorResponseDto),
        (status = 500, description = "The service failed while loading vehicle team grants.", body = ErrorResponseDto)
    )
)]
async fn list_vehicle_team_access(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(vehicle_id): AxumPath<Uuid>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    if !state
        .repository
        .user_can_manage_vehicle(vehicle_id, current_user.record.id)
        .await
        .map_err(internal_error)?
    {
        return Err(forbidden_error(
            "You do not have permission to manage this vehicle",
        ));
    }

    let grants = state
        .repository
        .list_vehicle_team_access(vehicle_id)
        .await
        .map_err(internal_error)?;

    Ok((
        StatusCode::OK,
        Json(
            grants
                .into_iter()
                .map(map_scoped_team_access)
                .collect::<ApiResult<Vec<_>>>()?,
        ),
    ))
}

#[utoipa::path(
    post,
    path = "/vehicles/{vehicle_id}/teams",
    tag = "netalizer_server",
    summary = "Grant or update vehicle team access",
    params(
        ("vehicle_id" = String, Path, description = "Persistent vehicle id receiving the team grant.")
    ),
    request_body = GrantScopedTeamAccessRequestDto,
    responses(
        (status = 204, description = "Vehicle team access was granted or updated successfully."),
        (status = 400, description = "The request body was invalid.", body = ErrorResponseDto),
        (status = 401, description = "The caller was not authenticated.", body = ErrorResponseDto),
        (status = 403, description = "The caller does not have permission to manage this vehicle or team.", body = ErrorResponseDto),
        (status = 500, description = "The service failed while writing the vehicle team grant.", body = ErrorResponseDto)
    )
)]
async fn grant_vehicle_team_access(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(vehicle_id): AxumPath<Uuid>,
    Json(request): Json<GrantScopedTeamAccessRequestDto>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    if !state
        .repository
        .user_can_manage_vehicle(vehicle_id, current_user.record.id)
        .await
        .map_err(internal_error)?
    {
        return Err(forbidden_error(
            "You do not have permission to manage this vehicle",
        ));
    }

    let team_id = parse_uuid_value(&request.team_id, "teamId")?;
    if !state
        .repository
        .user_can_manage_group(team_id, current_user.record.id)
        .await
        .map_err(internal_error)?
    {
        return Err(forbidden_error(
            "You do not have permission to manage this team",
        ));
    }

    let permissions = request.permissions.normalized();
    if permissions.is_empty() {
        return Err(bad_request_error("At least one permission must be granted"));
    }

    state
        .repository
        .grant_vehicle_team_access(
            vehicle_id,
            team_id,
            current_user.record.id,
            map_access_policy(permissions),
        )
        .await
        .map_err(internal_error)?;

    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/vehicle-types",
    tag = "netalizer_server",
    summary = "Create a vehicle type",
    request_body = CreatePlatformRequestDto,
    responses(
        (status = 201, description = "The vehicle type was created successfully.", body = VehiclePlatformRecordDto),
        (status = 400, description = "The request was invalid.", body = ErrorResponseDto),
        (status = 401, description = "The caller was not authenticated.", body = ErrorResponseDto),
        (status = 500, description = "The service failed while creating the vehicle type.", body = ErrorResponseDto)
    )
)]
async fn create_vehicle_platform(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<CreatePlatformRequestDto>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    let name = require_non_empty_text(&request.name, "name")?;
    let slug = require_non_empty_text(&request.slug, "slug")?;
    let vehicle_platform = state
        .repository
        .create_vehicle_platform(
            current_user.record.id,
            name,
            slug,
            request
                .description
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty()),
        )
        .await
        .map_err(internal_error)?;

    Ok((
        StatusCode::CREATED,
        Json(map_vehicle_platform_record(&vehicle_platform)),
    ))
}

#[utoipa::path(
    get,
    path = "/vehicle-types",
    tag = "netalizer_server",
    summary = "List vehicle types",
    responses(
        (status = 200, description = "Vehicle types were listed successfully.", body = [VehiclePlatformRecordDto]),
        (status = 401, description = "The caller was not authenticated.", body = ErrorResponseDto),
        (status = 500, description = "The service failed while loading vehicle types.", body = ErrorResponseDto)
    )
)]
async fn list_vehicle_platforms(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    let vehicle_platforms = state
        .repository
        .list_vehicle_platforms_for_user(current_user.record.id)
        .await
        .map_err(internal_error)?;
    let mut response: Vec<VehiclePlatformRecordDto> = state
        .builtin_platforms
        .platforms()
        .iter()
        .map(map_builtin_platform_record)
        .collect();
    response.extend(vehicle_platforms.iter().map(map_vehicle_platform_record));
    Ok((StatusCode::OK, Json(response)))
}

#[utoipa::path(
    get,
    path = "/platforms/{platform_id}/versions",
    tag = "netalizer_server",
    summary = "List platform versions",
    params(("platform_id" = String, Path, description = "Platform id")),
    responses(
        (status = 200, description = "OK", body = [VehiclePlatformVersionRecordDto]),
        (status = 401, description = "Not authenticated.", body = ErrorResponseDto),
        (status = 403, description = "Forbidden.", body = ErrorResponseDto),
        (status = 500, description = "Service failed.", body = ErrorResponseDto)
    )
)]
async fn list_platform_versions(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(platform_id): AxumPath<Uuid>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;

    if let Some(builtin) = state.builtin_platforms.get_platform(platform_id) {
        return Ok((
            StatusCode::OK,
            Json(vec![map_builtin_platform_version_record(builtin)]),
        ));
    }

    if state
        .repository
        .get_vehicle_platform(platform_id, current_user.record.id)
        .await
        .map_err(internal_error)?
        .is_none()
    {
        return Err(forbidden_error("Platform not found"));
    }
    let versions = state
        .repository
        .list_platform_versions(platform_id)
        .await
        .map_err(internal_error)?;
    let response = versions
        .iter()
        .map(map_platform_version_record)
        .collect::<Vec<_>>();
    Ok((StatusCode::OK, Json(response)))
}

#[utoipa::path(
    get,
    path = "/platforms/{platform_id}/versions/latest",
    tag = "netalizer_server",
    summary = "Get latest platform version",
    params(("platform_id" = String, Path, description = "Platform id")),
    responses(
        (status = 200, description = "OK", body = VehiclePlatformVersionRecordDto),
        (status = 404, description = "No versions exist.", body = ErrorResponseDto),
        (status = 401, description = "Not authenticated.", body = ErrorResponseDto),
        (status = 500, description = "Service failed.", body = ErrorResponseDto)
    )
)]
async fn get_latest_platform_version(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(platform_id): AxumPath<Uuid>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;

    if let Some(builtin) = state.builtin_platforms.get_platform(platform_id) {
        return Ok((
            StatusCode::OK,
            Json(map_builtin_platform_version_record(builtin)),
        ));
    }

    if state
        .repository
        .get_vehicle_platform(platform_id, current_user.record.id)
        .await
        .map_err(internal_error)?
        .is_none()
    {
        return Err(forbidden_error("Platform not found"));
    }
    let version = state
        .repository
        .get_latest_platform_version(platform_id)
        .await
        .map_err(internal_error)?
        .ok_or_else(|| not_found_error("No platform versions exist"))?;
    Ok((StatusCode::OK, Json(map_platform_version_record(&version))))
}

#[utoipa::path(
    post,
    path = "/platforms/{platform_id}/versions",
    tag = "netalizer_server",
    summary = "Create platform version",
    params(("platform_id" = String, Path, description = "Platform id")),
    request_body = CreatePlatformVersionRequestDto,
    responses(
        (status = 201, description = "Created", body = VehiclePlatformVersionRecordDto),
        (status = 401, description = "Not authenticated.", body = ErrorResponseDto),
        (status = 403, description = "Forbidden.", body = ErrorResponseDto),
        (status = 500, description = "Service failed.", body = ErrorResponseDto)
    )
)]
async fn create_platform_version(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(platform_id): AxumPath<Uuid>,
    Json(request): Json<CreatePlatformVersionRequestDto>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    if !state
        .repository
        .user_can_write_vehicle_platform(platform_id, current_user.record.id)
        .await
        .map_err(internal_error)?
    {
        return Err(forbidden_error(
            "You do not have permission to create versions for this platform",
        ));
    }
    let label = request
        .label
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let notes = request
        .notes
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let version = state
        .repository
        .create_platform_version(platform_id, label, notes, current_user.record.id)
        .await
        .map_err(internal_error)?;
    Ok((
        StatusCode::CREATED,
        Json(map_platform_version_record(&version)),
    ))
}

#[utoipa::path(
    post,
    path = "/platforms/{platform_id}/versions/{version_id}/duplicate",
    tag = "netalizer_server",
    summary = "Duplicate a platform version",
    description = "Creates a new platform version that mirrors the source version, copying every protocol database currently associated with that source version.",
    params(
        ("platform_id" = String, Path, description = "Platform id"),
        ("version_id" = String, Path, description = "Source platform version id")
    ),
    request_body = CreatePlatformVersionRequestDto,
    responses(
        (status = 201, description = "Created", body = VehiclePlatformVersionRecordDto),
        (status = 401, description = "Not authenticated.", body = ErrorResponseDto),
        (status = 403, description = "Forbidden.", body = ErrorResponseDto),
        (status = 404, description = "Source version not found for this platform.", body = ErrorResponseDto),
        (status = 500, description = "Service failed.", body = ErrorResponseDto)
    )
)]
async fn duplicate_platform_version(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath((platform_id, version_id)): AxumPath<(Uuid, Uuid)>,
    Json(request): Json<CreatePlatformVersionRequestDto>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    if !state
        .repository
        .user_can_write_vehicle_platform(platform_id, current_user.record.id)
        .await
        .map_err(internal_error)?
    {
        return Err(forbidden_error(
            "You do not have permission to duplicate versions of this platform",
        ));
    }

    let source_versions = state
        .repository
        .list_platform_versions(platform_id)
        .await
        .map_err(internal_error)?;
    let source = source_versions
        .into_iter()
        .find(|v| v.id == version_id)
        .ok_or_else(|| not_found_error("Source version not found for this platform"))?;

    let label = request
        .label
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .or_else(|| {
            source
                .label
                .as_deref()
                .map(|value| format!("{value} (copy)"))
        });
    let notes = request
        .notes
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .or(source.notes.clone());

    let new_version = state
        .repository
        .create_platform_version(
            platform_id,
            label.as_deref(),
            notes.as_deref(),
            current_user.record.id,
        )
        .await
        .map_err(internal_error)?;

    let sources = state
        .repository
        .list_protocol_databases_for_version(platform_id, version_id)
        .await
        .map_err(internal_error)?;

    for src in sources {
        let bytes = state
            .storage
            .get_protocol_database(&src.s3_key)
            .await
            .map_err(internal_error)?;
        let new_object_id = Uuid::new_v4();
        let new_key = state
            .storage
            .put_protocol_database(
                &current_user.record.external_subject,
                new_object_id,
                &src.name,
                &bytes,
            )
            .await
            .map_err(internal_error)?;
        if let Err(error) = state
            .repository
            .create_protocol_database(
                current_user.record.id,
                &src.name,
                &src.file_name,
                src.content_type.as_deref(),
                src.file_size,
                state.storage.bucket(),
                &new_key,
                &src.checksum_sha256,
                &src.file_kind,
                platform_id,
                new_version.id,
            )
            .await
        {
            log::warn!(
                "Failed to insert duplicated protocol_database row for {}: {error:#}",
                src.id
            );
            let _ = state.storage.delete_object(&new_key).await;
            return Err(internal_error(error));
        }
    }

    Ok((
        StatusCode::CREATED,
        Json(map_platform_version_record(&new_version)),
    ))
}

#[utoipa::path(
    patch,
    path = "/platforms/{platform_id}/versions/{version_id}",
    tag = "netalizer_server",
    summary = "Update platform version metadata",
    description = "Updates the optional label and notes for an existing platform version.",
    params(
        ("platform_id" = String, Path, description = "Platform id"),
        ("version_id" = String, Path, description = "Platform version id")
    ),
    request_body = UpdatePlatformVersionRequestDto,
    responses(
        (status = 200, description = "Updated", body = VehiclePlatformVersionRecordDto),
        (status = 401, description = "Not authenticated.", body = ErrorResponseDto),
        (status = 403, description = "Forbidden.", body = ErrorResponseDto),
        (status = 404, description = "Version not found for this platform.", body = ErrorResponseDto),
        (status = 500, description = "Service failed.", body = ErrorResponseDto)
    )
)]
async fn update_platform_version(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath((platform_id, version_id)): AxumPath<(Uuid, Uuid)>,
    Json(request): Json<UpdatePlatformVersionRequestDto>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    if !state
        .repository
        .user_can_write_vehicle_platform(platform_id, current_user.record.id)
        .await
        .map_err(internal_error)?
    {
        return Err(forbidden_error(
            "You do not have permission to update versions for this platform",
        ));
    }
    let label = request
        .label
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let notes = request
        .notes
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty());
    let updated = state
        .repository
        .update_platform_version(platform_id, version_id, label, notes)
        .await
        .map_err(internal_error)?
        .ok_or_else(|| not_found_error("Version not found for this platform"))?;
    Ok((StatusCode::OK, Json(map_platform_version_record(&updated))))
}

#[utoipa::path(
    get,
    path = "/global-protocols",
    tag = "netalizer_server",
    summary = "List global protocols (built-ins + uploaded)",
    responses(
        (status = 200, description = "OK", body = [GlobalProtocolRecordDto]),
        (status = 401, description = "Not authenticated.", body = ErrorResponseDto),
        (status = 500, description = "Service failed.", body = ErrorResponseDto)
    )
)]
async fn list_global_protocols(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<impl IntoResponse> {
    let _ = require_authenticated_user(&headers, &state).await?;
    // Built-in globals are only the cross-protocol ANDF YAML files under
    // `protocol_root`. DBCs from `dbc_root` are surfaced as their own
    // platforms (see `/platforms` and `/databases`) instead of polluting
    // the global-protocol namespace.
    let mut records = enumerate_builtin_protocols(state.protocol_root.as_ref().as_path());
    let stored = state
        .repository
        .list_global_protocols()
        .await
        .map_err(internal_error)?;
    records.extend(stored.iter().map(map_global_protocol_record));
    Ok((StatusCode::OK, Json(records)))
}

#[utoipa::path(
    post,
    path = "/global-protocols",
    tag = "netalizer_server",
    summary = "Upload a global protocol",
    description = "Stores a cross-platform protocol database that is available to every platform.",
    request_body(
        content = UploadGlobalProtocolRequestDto,
        content_type = "multipart/form-data",
        description = "Multipart form-data payload. The `file` field is required; optional `name` and `slug` fields override the auto-derived values."
    ),
    responses(
        (status = 201, description = "Created.", body = UploadGlobalProtocolResponseDto),
        (status = 400, description = "Invalid request.", body = ErrorResponseDto),
        (status = 401, description = "Not authenticated.", body = ErrorResponseDto),
        (status = 409, description = "Slug already in use.", body = ErrorResponseDto),
        (status = 500, description = "Service failed.", body = ErrorResponseDto)
    )
)]
async fn upload_global_protocol(
    State(state): State<AppState>,
    headers: HeaderMap,
    multipart: Multipart,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    let upload = read_multipart_upload(multipart).await?;

    let extension = Path::new(&upload.file.file_name)
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase());
    let file_kind = match extension.as_deref() {
        Some("dbc") => "dbc",
        Some("vsdb") => "vsdb",
        Some("yml") | Some("yaml") => "andf",
        _ => {
            return Err(bad_request_error(
                "Only .dbc, .vsdb, .yml, and .yaml protocol files are supported",
            ));
        }
    };

    let display_name = upload
        .fields
        .get("name")
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| upload.file.file_name.clone());

    let requested_slug = upload
        .fields
        .get("slug")
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| display_name.clone());
    let slug = slugify(&requested_slug);

    if state
        .repository
        .global_protocol_slug_exists(&slug)
        .await
        .map_err(internal_error)?
    {
        return Err((
            StatusCode::CONFLICT,
            Json(ErrorResponseDto {
                error: format!("A global protocol with slug `{slug}` already exists"),
            }),
        ));
    }

    let protocol_id = Uuid::new_v4();
    let checksum_sha256 = sha256_hex(&upload.file.bytes);
    let s3_key = state
        .storage
        .put_global_protocol(protocol_id, &upload.file.file_name, &upload.file.bytes)
        .await
        .map_err(internal_error)?;

    let record = state
        .repository
        .create_global_protocol(
            &display_name,
            &slug,
            file_kind,
            upload.file.bytes.len() as i64,
            upload.file.content_type.as_deref(),
            &checksum_sha256,
            &s3_key,
            current_user.record.id,
        )
        .await
        .map_err(internal_error)?;

    Ok((
        StatusCode::CREATED,
        Json(UploadGlobalProtocolResponseDto {
            protocol: map_global_protocol_record(&record),
        }),
    ))
}

#[utoipa::path(
    put,
    path = "/global-protocols/{protocol_id}",
    tag = "netalizer_server",
    summary = "Update a global protocol",
    request_body(
        content = UploadGlobalProtocolRequestDto,
        content_type = "multipart/form-data"
    ),
    params(
        ("protocol_id" = String, Path, description = "Identifier of the global protocol to update. Built-in protocols cannot be updated.")
    ),
    responses(
        (status = 200, description = "Updated.", body = UploadGlobalProtocolResponseDto),
        (status = 400, description = "Invalid request.", body = ErrorResponseDto),
        (status = 401, description = "Not authenticated.", body = ErrorResponseDto),
        (status = 404, description = "Not found.", body = ErrorResponseDto),
        (status = 409, description = "Slug already in use.", body = ErrorResponseDto),
        (status = 500, description = "Service failed.", body = ErrorResponseDto)
    )
)]
async fn update_global_protocol(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(protocol_id): AxumPath<String>,
    multipart: Multipart,
) -> ApiResult<impl IntoResponse> {
    let _ = require_authenticated_user(&headers, &state).await?;

    if protocol_id.starts_with("builtin:") {
        return Err(bad_request_error(
            "Built-in protocols are read-only and cannot be updated",
        ));
    }

    let id = parse_uuid_value(&protocol_id, "protocol_id")?;
    let existing = state
        .repository
        .get_global_protocol(id)
        .await
        .map_err(internal_error)?
        .ok_or_else(|| not_found_error("Global protocol not found"))?;
    let upload = read_multipart_upload(multipart).await?;

    let extension = Path::new(&upload.file.file_name)
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase());
    let file_kind = match extension.as_deref() {
        Some("dbc") => "dbc",
        Some("vsdb") => "vsdb",
        Some("yml") | Some("yaml") => "andf",
        _ => {
            return Err(bad_request_error(
                "Only .dbc, .vsdb, .yml, and .yaml protocol files are supported",
            ));
        }
    };

    let display_name = upload
        .fields
        .get("name")
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| upload.file.file_name.clone());
    let requested_slug = upload
        .fields
        .get("slug")
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| display_name.clone());
    let slug = slugify(&requested_slug);

    if state
        .repository
        .global_protocol_slug_exists_other(id, &slug)
        .await
        .map_err(internal_error)?
    {
        return Err((
            StatusCode::CONFLICT,
            Json(ErrorResponseDto {
                error: format!("A global protocol with slug `{slug}` already exists"),
            }),
        ));
    }

    let checksum_sha256 = sha256_hex(&upload.file.bytes);
    state
        .storage
        .put_object(&existing.s3_key, &upload.file.bytes)
        .await
        .map_err(internal_error)?;

    let record = state
        .repository
        .update_global_protocol(
            id,
            &display_name,
            &slug,
            file_kind,
            upload.file.bytes.len() as i64,
            upload.file.content_type.as_deref(),
            &checksum_sha256,
        )
        .await
        .map_err(internal_error)?
        .ok_or_else(|| not_found_error("Global protocol not found"))?;

    Ok((
        StatusCode::OK,
        Json(UploadGlobalProtocolResponseDto {
            protocol: map_global_protocol_record(&record),
        }),
    ))
}

#[utoipa::path(
    delete,
    path = "/global-protocols/{protocol_id}",
    tag = "netalizer_server",
    summary = "Delete a global protocol",
    params(
        ("protocol_id" = String, Path, description = "Identifier of the global protocol to delete. Built-in protocols cannot be deleted.")
    ),
    responses(
        (status = 204, description = "Deleted."),
        (status = 400, description = "Invalid id (e.g. built-in protocols cannot be deleted).", body = ErrorResponseDto),
        (status = 401, description = "Not authenticated.", body = ErrorResponseDto),
        (status = 404, description = "Not found.", body = ErrorResponseDto),
        (status = 500, description = "Service failed.", body = ErrorResponseDto)
    )
)]
async fn delete_global_protocol(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(protocol_id): AxumPath<String>,
) -> ApiResult<impl IntoResponse> {
    let _ = require_authenticated_user(&headers, &state).await?;

    if protocol_id.starts_with("builtin:") {
        return Err(bad_request_error(
            "Built-in protocols are read-only and cannot be deleted",
        ));
    }

    let id = parse_uuid_value(&protocol_id, "protocol_id")?;
    let removed = state
        .repository
        .delete_global_protocol(id)
        .await
        .map_err(internal_error)?
        .ok_or_else(|| not_found_error("Global protocol not found"))?;

    if let Err(error) = state.storage.delete_object(&removed.s3_key).await {
        log::warn!(
            "Failed to delete global protocol object {}: {error:#}",
            removed.s3_key
        );
    }

    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/global-protocols/{protocol_id}/content",
    tag = "netalizer_server",
    summary = "Fetch a global protocol's raw content",
    params(
        ("protocol_id" = String, Path, description = "Identifier of the global protocol. Use `builtin:<relative path>` for compiled-in protocols.")
    ),
    responses(
        (status = 200, description = "Raw protocol bytes."),
        (status = 401, description = "Not authenticated.", body = ErrorResponseDto),
        (status = 404, description = "Not found.", body = ErrorResponseDto),
        (status = 500, description = "Service failed.", body = ErrorResponseDto)
    )
)]
async fn get_global_protocol_content(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(protocol_id): AxumPath<String>,
) -> ApiResult<impl IntoResponse> {
    let _ = require_authenticated_user(&headers, &state).await?;

    if let Some(relative) = protocol_id.strip_prefix("builtin:") {
        let canonical = resolve_builtin_protocol_path(&state, relative)
            .ok_or_else(|| not_found_error("Builtin protocol not found"))?;
        let bytes = std::fs::read(&canonical).map_err(internal_error)?;
        let raw_name = canonical
            .file_name()
            .map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_else(|| relative.to_string());
        let (text, content_type, name) =
            transcode_protocol_for_frontend(&bytes, &raw_name).map_err(internal_error)?;
        return Ok((
            StatusCode::OK,
            [
                (
                    axum::http::header::CONTENT_TYPE,
                    content_type.to_string(),
                ),
                (
                    axum::http::header::CONTENT_DISPOSITION,
                    format!("inline; filename=\"{name}\""),
                ),
            ],
            text.into_bytes(),
        ));
    }

    let id = parse_uuid_value(&protocol_id, "protocol_id")?;
    let record = state
        .repository
        .get_global_protocol(id)
        .await
        .map_err(internal_error)?
        .ok_or_else(|| not_found_error("Global protocol not found"))?;
    let bytes = state
        .storage
        .get_protocol_database(&record.s3_key)
        .await
        .map_err(internal_error)?;

    let (text, content_type, name) =
        transcode_protocol_for_frontend(&bytes, &record.name).map_err(internal_error)?;

    Ok((
        StatusCode::OK,
        [
            (
                axum::http::header::CONTENT_TYPE,
                content_type.to_string(),
            ),
            (
                axum::http::header::CONTENT_DISPOSITION,
                format!("inline; filename=\"{name}\""),
            ),
        ],
        text.into_bytes(),
    ))
}

#[utoipa::path(
    get,
    path = "/vehicle-types/{platform_id}/users",
    tag = "netalizer_server",
    summary = "List vehicle type user access",
    params(
        ("platform_id" = String, Path, description = "Vehicle type id whose user grants should be listed.")
    ),
    responses(
        (status = 200, description = "Grants loaded successfully.", body = [ScopedUserAccessDto]),
        (status = 401, description = "Not authenticated.", body = ErrorResponseDto),
        (status = 403, description = "Not allowed to manage this vehicle type.", body = ErrorResponseDto),
        (status = 500, description = "Service failed.", body = ErrorResponseDto)
    )
)]
async fn list_vehicle_platform_user_access(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(platform_id): AxumPath<Uuid>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    if !state
        .repository
        .user_can_manage_vehicle_platform(platform_id, current_user.record.id)
        .await
        .map_err(internal_error)?
    {
        return Err(forbidden_error(
            "You do not have permission to manage this vehicle type",
        ));
    }
    let grants = state
        .repository
        .list_vehicle_platform_user_access(platform_id)
        .await
        .map_err(internal_error)?;
    Ok((
        StatusCode::OK,
        Json(
            grants
                .into_iter()
                .map(map_scoped_user_access)
                .collect::<ApiResult<Vec<_>>>()?,
        ),
    ))
}

#[utoipa::path(
    post,
    path = "/vehicle-types/{platform_id}/users",
    tag = "netalizer_server",
    summary = "Grant or update vehicle type user access",
    params(
        ("platform_id" = String, Path, description = "Vehicle type id receiving the grant.")
    ),
    request_body = GrantScopedUserAccessRequestDto,
    responses(
        (status = 204, description = "Grant updated successfully."),
        (status = 400, description = "Invalid request body.", body = ErrorResponseDto),
        (status = 401, description = "Not authenticated.", body = ErrorResponseDto),
        (status = 403, description = "Not allowed.", body = ErrorResponseDto),
        (status = 500, description = "Service failed.", body = ErrorResponseDto)
    )
)]
async fn grant_vehicle_platform_user_access(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(platform_id): AxumPath<Uuid>,
    Json(request): Json<GrantScopedUserAccessRequestDto>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    if !state
        .repository
        .user_can_manage_vehicle_platform(platform_id, current_user.record.id)
        .await
        .map_err(internal_error)?
    {
        return Err(forbidden_error(
            "You do not have permission to manage this vehicle type",
        ));
    }
    let subject = request.subject.trim();
    if subject.is_empty() {
        return Err(bad_request_error("Member subject is required"));
    }
    let permissions = request.permissions.normalized();
    if permissions.is_empty() {
        return Err(bad_request_error("At least one permission must be granted"));
    }
    let target_user = state
        .repository
        .ensure_user(&AuthenticatedToken {
            subject: subject.to_string(),
            email: request.email.clone(),
            preferred_username: request.preferred_username.clone(),
            display_name: request.display_name.clone(),
        })
        .await
        .map_err(internal_error)?;
    state
        .repository
        .grant_vehicle_platform_user_access(
            platform_id,
            target_user.id,
            current_user.record.id,
            map_access_policy(permissions),
        )
        .await
        .map_err(internal_error)?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/vehicle-types/{platform_id}/teams",
    tag = "netalizer_server",
    summary = "List vehicle type team access",
    params(
        ("platform_id" = String, Path, description = "Vehicle type id whose team grants should be listed.")
    ),
    responses(
        (status = 200, description = "Grants loaded successfully.", body = [ScopedTeamAccessDto]),
        (status = 401, description = "Not authenticated.", body = ErrorResponseDto),
        (status = 403, description = "Not allowed.", body = ErrorResponseDto),
        (status = 500, description = "Service failed.", body = ErrorResponseDto)
    )
)]
async fn list_vehicle_platform_team_access(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(platform_id): AxumPath<Uuid>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    if !state
        .repository
        .user_can_manage_vehicle_platform(platform_id, current_user.record.id)
        .await
        .map_err(internal_error)?
    {
        return Err(forbidden_error(
            "You do not have permission to manage this vehicle type",
        ));
    }
    let grants = state
        .repository
        .list_vehicle_platform_team_access(platform_id)
        .await
        .map_err(internal_error)?;
    Ok((
        StatusCode::OK,
        Json(
            grants
                .into_iter()
                .map(map_scoped_team_access)
                .collect::<ApiResult<Vec<_>>>()?,
        ),
    ))
}

#[utoipa::path(
    post,
    path = "/vehicle-types/{platform_id}/teams",
    tag = "netalizer_server",
    summary = "Grant or update vehicle type team access",
    params(
        ("platform_id" = String, Path, description = "Vehicle type id receiving the grant.")
    ),
    request_body = GrantScopedTeamAccessRequestDto,
    responses(
        (status = 204, description = "Grant updated successfully."),
        (status = 400, description = "Invalid request body.", body = ErrorResponseDto),
        (status = 401, description = "Not authenticated.", body = ErrorResponseDto),
        (status = 403, description = "Not allowed.", body = ErrorResponseDto),
        (status = 500, description = "Service failed.", body = ErrorResponseDto)
    )
)]
async fn grant_vehicle_platform_team_access(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(platform_id): AxumPath<Uuid>,
    Json(request): Json<GrantScopedTeamAccessRequestDto>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    if !state
        .repository
        .user_can_manage_vehicle_platform(platform_id, current_user.record.id)
        .await
        .map_err(internal_error)?
    {
        return Err(forbidden_error(
            "You do not have permission to manage this vehicle type",
        ));
    }
    let team_id = parse_uuid_value(&request.team_id, "teamId")?;
    if !state
        .repository
        .user_can_manage_group(team_id, current_user.record.id)
        .await
        .map_err(internal_error)?
    {
        return Err(forbidden_error(
            "You do not have permission to manage this team",
        ));
    }
    let permissions = request.permissions.normalized();
    if permissions.is_empty() {
        return Err(bad_request_error("At least one permission must be granted"));
    }
    state
        .repository
        .grant_vehicle_platform_team_access(
            platform_id,
            team_id,
            current_user.record.id,
            map_access_policy(permissions),
        )
        .await
        .map_err(internal_error)?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/databases",
    tag = "netalizer_server",
    summary = "List protocol databases",
    description = "Returns the authenticated caller's uploaded protocol databases, currently focused on DBC files used during capture decode.",
    responses(
        (status = 200, description = "Protocol databases were listed successfully.", body = [ProtocolDatabaseRecordDto]),
        (status = 401, description = "The caller was not authenticated.", body = ErrorResponseDto),
        (status = 500, description = "The service failed while loading protocol databases.", body = ErrorResponseDto)
    )
)]
async fn list_databases(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    let databases = state
        .repository
        .list_protocol_databases(current_user.record.id)
        .await
        .map_err(internal_error)?;

    // Built-in DBC platforms are surfaced as virtual databases pinned to
    // their synthetic platform/version pair. The frontend already filters
    // databases by `platformId`, so showing them in the same list lets the
    // editor pick them up without bespoke wiring.
    let mut records: Vec<ProtocolDatabaseRecordDto> = state
        .builtin_platforms
        .platforms()
        .iter()
        .map(map_builtin_protocol_database_record)
        .collect();
    records.extend(databases.iter().map(map_protocol_database_record));

    Ok((StatusCode::OK, Json(records)))
}

#[utoipa::path(
    post,
    path = "/databases",
    tag = "netalizer_server",
    summary = "Upload a protocol database",
    description = "Stores a protocol database file, currently DBC-focused, so future capture decodes for the authenticated caller can use it automatically.",
    request_body(
        content = UploadProtocolDatabaseRequestDto,
        content_type = "multipart/form-data",
        description = "Multipart form-data payload containing the database file in the `file` field."
    ),
    responses(
        (status = 201, description = "The protocol database was uploaded successfully.", body = UploadProtocolDatabaseResponseDto),
        (status = 400, description = "The upload request was invalid or the file type is unsupported.", body = ErrorResponseDto),
        (status = 401, description = "The caller was not authenticated.", body = ErrorResponseDto),
        (status = 500, description = "The service failed while persisting the protocol database.", body = ErrorResponseDto)
    )
)]
async fn upload_database(
    State(state): State<AppState>,
    headers: HeaderMap,
    multipart: Multipart,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    let upload = read_multipart_upload(multipart).await?;

    let extension = Path::new(&upload.file.file_name)
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase());
    let file_kind = match extension.as_deref() {
        Some("dbc") => "dbc",
        Some("vsdb") => "vsdb",
        Some("yml") | Some("yaml") => "andf",
        _ => {
            return Err(bad_request_error(
                "Only .dbc, .vsdb, .yml, and .yaml protocol files are supported right now",
            ));
        }
    };
    let platform_id_str = upload
        .fields
        .get("platformId")
        .map(String::as_str)
        .ok_or_else(|| bad_request_error("`platformId` is required"))?;
    let platform_id = parse_uuid_value(platform_id_str, "platformId")?;
    if !state
        .repository
        .user_can_write_vehicle_platform(platform_id, current_user.record.id)
        .await
        .map_err(internal_error)?
    {
        return Err(forbidden_error(
            "You do not have permission to upload protocols for this platform",
        ));
    }
    let platform_version_id = match upload.fields.get("platformVersionId") {
        Some(value) if !value.trim().is_empty() => parse_uuid_value(value, "platformVersionId")?,
        _ => state
            .repository
            .get_latest_platform_version(platform_id)
            .await
            .map_err(internal_error)?
            .ok_or_else(|| {
                bad_request_error(
                    "Platform has no versions yet. Create a version before uploading protocols.",
                )
            })?
            .id,
    };

    let object_id = Uuid::new_v4();
    let checksum_sha256 = sha256_hex(&upload.file.bytes);
    let s3_key = state
        .storage
        .put_protocol_database(
            &current_user.record.external_subject,
            object_id,
            &upload.file.file_name,
            &upload.file.bytes,
        )
        .await
        .map_err(internal_error)?;

    let database = state
        .repository
        .create_protocol_database(
            current_user.record.id,
            &resolve_protocol_database_name(
                &upload.fields,
                &upload.file.file_name,
                file_kind,
                &upload.file.bytes,
            ),
            &upload.file.file_name,
            upload.file.content_type.as_deref(),
            upload.file.bytes.len() as i64,
            state.storage.bucket(),
            &s3_key,
            &checksum_sha256,
            file_kind,
            platform_id,
            platform_version_id,
        )
        .await
        .map_err(internal_error)?;

    Ok((
        StatusCode::CREATED,
        Json(UploadProtocolDatabaseResponseDto {
            database: map_protocol_database_record(&database),
        }),
    ))
}

#[utoipa::path(
    put,
    path = "/databases/{database_id}",
    tag = "netalizer_server",
    summary = "Update a protocol database",
    request_body(
        content = UploadProtocolDatabaseRequestDto,
        content_type = "multipart/form-data"
    ),
    params(
        ("database_id" = String, Path, description = "Identifier of the protocol database to update.")
    ),
    responses(
        (status = 200, description = "Updated.", body = UploadProtocolDatabaseResponseDto),
        (status = 400, description = "Invalid request.", body = ErrorResponseDto),
        (status = 401, description = "Not authenticated.", body = ErrorResponseDto),
        (status = 403, description = "Forbidden.", body = ErrorResponseDto),
        (status = 404, description = "Not found.", body = ErrorResponseDto),
        (status = 500, description = "Service failed.", body = ErrorResponseDto)
    )
)]
async fn update_protocol_database(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(database_id): AxumPath<String>,
    multipart: Multipart,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    let database_uuid = parse_uuid_value(&database_id, "database_id")?;
    let existing = state
        .repository
        .get_protocol_database(database_uuid, current_user.record.id)
        .await
        .map_err(internal_error)?
        .ok_or_else(|| not_found_error("Protocol not found"))?;

    if existing.owner_subject != current_user.record.external_subject {
        return Err(forbidden_error(
            "Only the protocol owner can update this protocol",
        ));
    }

    let upload = read_multipart_upload(multipart).await?;
    let extension = Path::new(&upload.file.file_name)
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase());
    let file_kind = match extension.as_deref() {
        Some("dbc") => "dbc",
        Some("vsdb") => "vsdb",
        Some("yml") | Some("yaml") => "andf",
        _ => {
            return Err(bad_request_error(
                "Only .dbc, .vsdb, .yml, and .yaml protocol files are supported right now",
            ));
        }
    };

    state
        .storage
        .put_object(&existing.s3_key, &upload.file.bytes)
        .await
        .map_err(internal_error)?;
    let checksum_sha256 = sha256_hex(&upload.file.bytes);
    let database = state
        .repository
        .update_protocol_database(
            database_uuid,
            current_user.record.id,
            &resolve_protocol_database_name(
                &upload.fields,
                &upload.file.file_name,
                file_kind,
                &upload.file.bytes,
            ),
            &upload.file.file_name,
            upload.file.content_type.as_deref(),
            upload.file.bytes.len() as i64,
            &checksum_sha256,
            file_kind,
        )
        .await
        .map_err(internal_error)?
        .ok_or_else(|| not_found_error("Protocol not found"))?;

    Ok((
        StatusCode::OK,
        Json(UploadProtocolDatabaseResponseDto {
            database: map_protocol_database_record(&database),
        }),
    ))
}

async fn get_database_content(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(database_id): AxumPath<String>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;

    if let Some(relative) = database_id.strip_prefix("builtin:") {
        let canonical = resolve_builtin_protocol_path(&state, relative)
            .ok_or_else(|| not_found_error("Builtin protocol not found"))?;
        let bytes = std::fs::read(&canonical).map_err(internal_error)?;
        let raw_name = canonical
            .file_name()
            .map(|value| value.to_string_lossy().into_owned())
            .unwrap_or_else(|| relative.to_string());
        let (text, content_type, name) =
            transcode_protocol_for_frontend(&bytes, &raw_name).map_err(internal_error)?;
        return Ok((
            StatusCode::OK,
            [
                (
                    axum::http::header::CONTENT_TYPE,
                    content_type.to_string(),
                ),
                (
                    axum::http::header::CONTENT_DISPOSITION,
                    format!("inline; filename=\"{name}\""),
                ),
            ],
            text.into_bytes(),
        ));
    }

    let database_uuid =
        Uuid::parse_str(&database_id).map_err(|_| bad_request_error("Invalid protocol id"))?;

    // Built-in platform databases use deterministic UUIDs derived from the
    // DBC's slug. Resolve those by reading the file straight from disk and
    // running it through the same DBC→YAML transcoder used elsewhere.
    if let Some(builtin) = state.builtin_platforms.find_by_database(database_uuid) {
        let bytes = std::fs::read(&builtin.file_path).map_err(internal_error)?;
        let (text, content_type, name) =
            transcode_protocol_for_frontend(&bytes, &builtin.file_name)
                .map_err(internal_error)?;
        return Ok((
            StatusCode::OK,
            [
                (axum::http::header::CONTENT_TYPE, content_type.to_string()),
                (
                    axum::http::header::CONTENT_DISPOSITION,
                    format!("inline; filename=\"{name}\""),
                ),
            ],
            text.into_bytes(),
        ));
    }
    let database = state
        .repository
        .get_protocol_database(database_uuid, current_user.record.id)
        .await
        .map_err(internal_error)?
        .ok_or_else(|| not_found_error("Protocol not found"))?;
    let bytes = state
        .storage
        .get_protocol_database(&database.s3_key)
        .await
        .map_err(internal_error)?;

    let (text, content_type, name) =
        transcode_protocol_for_frontend(&bytes, &database.file_name).map_err(internal_error)?;

    Ok((
        StatusCode::OK,
        [
            (
                axum::http::header::CONTENT_TYPE,
                content_type.to_string(),
            ),
            (
                axum::http::header::CONTENT_DISPOSITION,
                format!("inline; filename=\"{name}\""),
            ),
        ],
        text.into_bytes(),
    ))
}

#[utoipa::path(
    delete,
    path = "/databases/{database_id}",
    tag = "netalizer_server",
    summary = "Delete a protocol database",
    description = "Deletes a protocol database the authenticated caller owns. Built-in protocols cannot be deleted via this endpoint.",
    params(
        ("database_id" = String, Path, description = "Identifier of the protocol database to delete.")
    ),
    responses(
        (status = 204, description = "Deleted."),
        (status = 400, description = "Invalid id.", body = ErrorResponseDto),
        (status = 401, description = "Caller was not authenticated.", body = ErrorResponseDto),
        (status = 404, description = "Protocol not found or not owned by the caller.", body = ErrorResponseDto),
        (status = 500, description = "Service failed while deleting the protocol.", body = ErrorResponseDto)
    )
)]
async fn delete_protocol_database(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(database_id): AxumPath<String>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;

    if database_id.starts_with("builtin:") {
        return Err(bad_request_error(
            "Built-in protocols are read-only and cannot be deleted",
        ));
    }

    let database_uuid =
        Uuid::parse_str(&database_id).map_err(|_| bad_request_error("Invalid protocol id"))?;

    let s3_key = state
        .repository
        .delete_protocol_database(database_uuid, current_user.record.id)
        .await
        .map_err(internal_error)?
        .ok_or_else(|| not_found_error("Protocol not found"))?;

    if let Err(error) = state.storage.delete_object(&s3_key).await {
        log::warn!("Failed to delete protocol database object {s3_key}: {error:#}");
    }

    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    get,
    path = "/captures",
    tag = "netalizer_server",
    summary = "List accessible captures",
    description = "Returns every persisted capture the authenticated caller can access, including captures they own directly and captures made visible through group grants.",
    responses(
        (status = 200, description = "Capture listing succeeded. Each item includes identity, file metadata, message totals, cached decode-sector counts, and the caller's effective permission for that capture.", body = [CaptureRecordDto]),
        (status = 401, description = "The caller was not authenticated, so the service could not determine which persisted captures should be visible.", body = ErrorResponseDto),
        (status = 500, description = "The service failed to load the caller's accessible captures from the repository.", body = ErrorResponseDto)
    )
)]
async fn list_captures(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    let captures = state
        .repository
        .list_accessible_captures(current_user.record.id)
        .await
        .map_err(internal_error)?;

    let response = captures.iter().map(map_capture_record).collect::<Vec<_>>();
    Ok((StatusCode::OK, Json(response)))
}

#[utoipa::path(
    delete,
    path = "/captures/{capture_id}",
    tag = "netalizer_server",
    summary = "Delete a persisted capture",
    description = "Deletes a persisted capture owned by the authenticated caller, including its raw object, cached decoded sectors, and metadata records.",
    params(
        ("capture_id" = String, Path, description = "Persistent capture id to delete.")
    ),
    responses(
        (status = 204, description = "The capture was deleted successfully. No response body is returned."),
        (status = 401, description = "The caller was not authenticated.", body = ErrorResponseDto),
        (status = 403, description = "Only the capture owner may delete the capture.", body = ErrorResponseDto),
        (status = 404, description = "No persisted capture matching the supplied id was found for the caller.", body = ErrorResponseDto),
        (status = 500, description = "The service failed while deleting raw objects, decoded sectors, or metadata.", body = ErrorResponseDto)
    )
)]
async fn delete_capture(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(capture_id): AxumPath<Uuid>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    let capture = state
        .repository
        .get_accessible_capture(capture_id, current_user.record.id)
        .await
        .map_err(internal_error)?
        .ok_or_else(|| not_found_error("Capture not found or not accessible"))?;

    if capture.effective_permission != "owner" {
        return Err(forbidden_error(
            "Only the capture owner can delete this capture",
        ));
    }

    let sectors = state
        .repository
        .list_capture_decode_sectors(capture_id)
        .await
        .map_err(internal_error)?;

    for sector in sectors {
        state
            .storage
            .delete_object(&sector.s3_key)
            .await
            .map_err(internal_error)?;
    }

    state
        .storage
        .delete_capture(&capture.s3_key)
        .await
        .map_err(internal_error)?;

    let deleted = state
        .repository
        .delete_capture(capture_id, current_user.record.id)
        .await
        .map_err(internal_error)?;

    if !deleted {
        return Err(not_found_error("Capture not found or not accessible"));
    }

    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    patch,
    path = "/captures/{capture_id}",
    tag = "netalizer_server",
    summary = "Update an existing capture",
    description = "Reassigns the owning vehicle of a capture (or clears it). Only the capture owner may make changes, and the caller must have write access on the target vehicle when one is provided.",
    params(
        ("capture_id" = String, Path, description = "Persistent capture id to update.")
    ),
    request_body = UpdateCaptureRequestDto,
    responses(
        (status = 200, description = "Capture updated; the new record is returned.", body = CaptureRecordDto),
        (status = 400, description = "The request payload was invalid (e.g. malformed vehicle id).", body = ErrorResponseDto),
        (status = 401, description = "The caller was not authenticated.", body = ErrorResponseDto),
        (status = 403, description = "Caller is not the capture owner or cannot write to the target vehicle.", body = ErrorResponseDto),
        (status = 404, description = "Capture or target vehicle not found.", body = ErrorResponseDto),
        (status = 500, description = "Update failed.", body = ErrorResponseDto)
    )
)]
async fn update_capture(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(capture_id): AxumPath<Uuid>,
    Json(request): Json<UpdateCaptureRequestDto>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    let capture = state
        .repository
        .get_accessible_capture(capture_id, current_user.record.id)
        .await
        .map_err(internal_error)?
        .ok_or_else(|| not_found_error("Capture not found or not accessible"))?;

    if !matches!(
        capture.effective_permission.as_str(),
        "owner" | "delete" | "edit"
    ) {
        log::warn!(
            "update_capture forbidden: capture_id={} user_id={} owner_subject={} effective_permission={}",
            capture_id,
            current_user.record.id,
            capture.owner_subject,
            capture.effective_permission,
        );
        return Err(forbidden_error(&format!(
            "You do not have permission to update this capture (effective permission: {})",
            capture.effective_permission
        )));
    }

    let target_vehicle_id = match request.vehicle_id.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(value) => {
            Some(Uuid::parse_str(value).map_err(|_| bad_request_error("Invalid vehicle id"))?)
        }
    };

    if let Some(vehicle_id) = target_vehicle_id {
        let _ = state
            .repository
            .get_vehicle(vehicle_id, current_user.record.id)
            .await
            .map_err(internal_error)?
            .ok_or_else(|| not_found_error("Selected vehicle was not found"))?;
        if !state
            .repository
            .user_can_write_vehicle(vehicle_id, current_user.record.id)
            .await
            .map_err(internal_error)?
        {
            return Err(forbidden_error(
                "You do not have permission to assign captures to this vehicle",
            ));
        }
    }

    let updated = state
        .repository
        .update_capture_vehicle(capture_id, target_vehicle_id)
        .await
        .map_err(internal_error)?;

    if !updated {
        return Err(not_found_error("Capture not found or not accessible"));
    }

    let capture = state
        .repository
        .get_accessible_capture(capture_id, current_user.record.id)
        .await
        .map_err(internal_error)?
        .ok_or_else(|| internal_error("Capture disappeared after update"))?;

    Ok((StatusCode::OK, Json(map_capture_record(&capture))))
}

#[utoipa::path(
    get,
    path = "/captures/{capture_id}/parsed",
    tag = "netalizer_server",
    summary = "Return a fully materialized persisted capture",
    description = "Loads a persisted capture and returns every decoded message in a single response. This route is only suitable for smaller captures; larger captures must be consumed through the paged messages endpoint.",
    params(
        ("capture_id" = String, Path, description = "Persistent capture id to fully materialize into a single response.")
    ),
    responses(
        (status = 200, description = "The persisted capture was loaded successfully and returned as a single fully decoded response, including every parsed message and protocol summary.", body = ParsedCaptureDto),
        (status = 400, description = "The capture exists but is too large for a single-response materialization. Clients should switch to `/captures/{capture_id}/messages` with paging parameters.", body = ErrorResponseDto),
        (status = 401, description = "The caller was not authenticated, so the service could not authorize access to the persisted capture.", body = ErrorResponseDto),
        (status = 404, description = "No persisted capture matching the supplied id was found for the caller, or the caller lacks permission to access it.", body = ErrorResponseDto),
        (status = 500, description = "The service failed while loading decoded sectors from storage or constructing the full parsed capture response.", body = ErrorResponseDto)
    )
)]
async fn parse_saved_capture(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(capture_id): AxumPath<Uuid>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    let capture = state
        .repository
        .get_accessible_capture(capture_id, current_user.record.id)
        .await
        .map_err(internal_error)?
        .ok_or_else(|| not_found_error("Capture not found or not accessible"))?;

    if capture.total_message_count as usize > MAX_FULL_CAPTURE_MESSAGES {
        return Err(bad_request_error(
            "Capture is too large to return in one response; use /captures/:capture_id/messages with offset and limit",
        ));
    }

    let sectors = ensure_capture_decode_sectors(&state, &capture, current_user.record.id).await?;
    let mut messages = Vec::new();
    let mut signal_formats = BTreeMap::new();
    for sector in sectors {
        let stored: StoredDecodedSector = state
            .storage
            .get_json(&sector.s3_key)
            .await
            .map_err(internal_error)?;
        merge_signal_formats(&mut signal_formats, &stored.signal_formats);
        messages.extend(stored.messages);
    }

    let protocols = protocol_summaries_from_sector_index(&state, capture.id, &messages, None)
        .await
        .map_err(internal_error)?;

    let parsed_capture = ParsedCaptureDto {
        id: capture.id.to_string(),
        file_name: capture.file_name.clone(),
        file_size: capture.file_size as usize,
        ingested_at: capture.uploaded_at.to_rfc3339(),
        signal_formats,
        messages,
        protocols,
    };

    Ok((StatusCode::OK, Json(parsed_capture)))
}

#[utoipa::path(
    get,
    path = "/captures/{capture_id}/messages",
    tag = "netalizer_server",
    summary = "Page through decoded messages for a persisted capture",
    description = "Returns a filtered window of decoded messages for a persisted capture. The response includes totals, active filters, protocol summaries, and `nextOffset` so clients can implement incremental loading, jump-to, and server-side search.",
    params(
        ("capture_id" = String, Path, description = "Persistent capture id to page through decoded messages for."),
        ("offset" = Option<usize>, Query, description = "Zero-based offset into the filtered message set."),
        ("limit" = Option<usize>, Query, description = "Maximum number of messages to return. Values are capped server-side."),
        ("query" = Option<String>, Query, description = "Optional free-text query matched against indexed sector search text."),
        ("protocol" = Option<String>, Query, description = "Optional top-level protocol filter such as TCP, UDP, or IPV4."),
        ("source" = Option<String>, Query, description = "Optional comma-separated source endpoint values such as 192.168.0.1 or aa:bb:cc:dd:ee:ff."),
        ("destination" = Option<String>, Query, description = "Optional comma-separated destination endpoint values such as 192.168.0.10 or ff:ff:ff:ff:ff:ff."),
        ("expression" = Option<String>, Query, description = "Optional boolean-like expression evaluated server-side against each message's flattened signals."),
        ("replayElapsedMs" = Option<u64>, Query, description = "Optional replay cursor expressed as elapsed milliseconds from the first valid message timestamp in the capture.")
    ),
    responses(
        (status = 200, description = "The requested page was loaded successfully. The response includes the current page of messages, total matching counts, protocol histogram data, the applied filters, and the next offset when more results remain.", body = ParsedCaptureMessagesPageDto),
        (status = 401, description = "The caller was not authenticated, so the service could not authorize paged access to the capture.", body = ErrorResponseDto),
        (status = 404, description = "No persisted capture matching the supplied id was found for the caller, or the caller lacks permission to access it.", body = ErrorResponseDto),
        (status = 500, description = "The service failed while reading filtered sector metadata, loading cached decoded sectors, or constructing the paged message response.", body = ErrorResponseDto)
    )
)]
async fn list_capture_messages(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(capture_id): AxumPath<Uuid>,
    Query(query): Query<CaptureMessagesQuery>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    let capture = state
        .repository
        .get_accessible_capture(capture_id, current_user.record.id)
        .await
        .map_err(internal_error)?
        .ok_or_else(|| not_found_error("Capture not found or not accessible"))?;
    let normalized = normalize_capture_messages_query(query);
    let page =
        load_capture_messages_page_for_query(&state, &capture, current_user.record.id, &normalized)
            .await?;

    Ok((StatusCode::OK, Json(page)))
}

async fn capture_analysis_socket(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(auth_query): Query<AnalysisSocketAuthQuery>,
    AxumPath(capture_id): AxumPath<Uuid>,
) -> ApiResult<Response> {
    let current_user =
        require_authenticated_user_with_token(&headers, &state, auth_query.access_token.as_deref())
            .await?;
    let capture = state
        .repository
        .get_accessible_capture(capture_id, current_user.record.id)
        .await
        .map_err(internal_error)?
        .ok_or_else(|| not_found_error("Capture not found or not accessible"))?;

    Ok(ws.on_upgrade(move |socket| {
        handle_capture_analysis_socket(socket, state, current_user, capture)
    }))
}

async fn handle_capture_analysis_socket(
    mut socket: WebSocket,
    state: AppState,
    current_user: CurrentUser,
    capture: DbCapture,
) {
    let mut session = AnalysisSocketSession::new();

    while let Some(frame) = socket.recv().await {
        let message = match frame {
            Ok(message) => message,
            Err(error) => {
                log::warn!("analysis websocket receive failed: {error}");
                break;
            }
        };

        match message {
            Message::Text(payload) => {
                let parsed = match serde_json::from_str::<AnalysisSocketClientMessage>(&payload) {
                    Ok(message) => message,
                    Err(error) => {
                        let _ = send_analysis_socket_message(
                            &mut socket,
                            &AnalysisSocketServerMessage::Error {
                                action_id: None,
                                scope: AnalysisSocketErrorScope::Session,
                                message: format!("Invalid analysis socket payload: {error}"),
                            },
                        )
                        .await;
                        continue;
                    }
                };

                let action_id = analysis_socket_action_id(&parsed).map(str::to_string);
                let scope = analysis_socket_message_scope(&parsed);

                let outgoing = match handle_capture_analysis_socket_message(
                    &state,
                    &current_user,
                    &capture,
                    &mut session,
                    parsed,
                    action_id.clone(),
                )
                .await
                {
                    Ok(messages) => messages,
                    Err(error) => vec![AnalysisSocketServerMessage::Error {
                        action_id: action_id.clone(),
                        scope,
                        message: api_error_message(&error),
                    }],
                };

                for message in outgoing {
                    if let Err(error) = send_analysis_socket_message(&mut socket, &message).await {
                        log::warn!("analysis websocket send failed: {error}");
                        return;
                    }
                }
            }
            Message::Binary(_) => {
                let _ = send_analysis_socket_message(
                    &mut socket,
                    &AnalysisSocketServerMessage::Error {
                        action_id: None,
                        scope: AnalysisSocketErrorScope::Session,
                        message: "Binary websocket frames are not supported".to_string(),
                    },
                )
                .await;
            }
            Message::Ping(payload) => {
                if socket.send(Message::Pong(payload)).await.is_err() {
                    break;
                }
            }
            Message::Pong(_) => {}
            Message::Close(_) => break,
        }
    }
}

#[derive(Debug, Default)]
struct AnalysisSocketSignalSubscription {
    definitions: Vec<AnalysisSocketSignalDefinitionInput>,
}

#[derive(Debug, Default)]
struct AnalysisSocketSession {
    filters: AnalysisSocketFiltersInput,
    /// Half-open row range `[start, end)` that the client is currently
    /// viewing. Updated on every `setViewport` message and consulted by live
    /// update emitters so they only push rows inside the visible window.
    viewport: Option<(usize, usize)>,
    signal_subscriptions: HashMap<String, AnalysisSocketSignalSubscription>,
}

impl AnalysisSocketSession {
    fn new() -> Self {
        Self::default()
    }
}

async fn handle_capture_analysis_socket_message(
    state: &AppState,
    current_user: &CurrentUser,
    capture: &DbCapture,
    session: &mut AnalysisSocketSession,
    message: AnalysisSocketClientMessage,
    action_id: Option<String>,
) -> ApiResult<Vec<AnalysisSocketServerMessage>> {
    match message {
        AnalysisSocketClientMessage::SetFilters {
            action_id: _,
            filters,
        } => {
            session.filters = filters;
            // Filter change invalidates row indices; client will issue a fresh
            // `setViewport` after it purges its cache.
            session.viewport = None;
            let summary = load_messages_summary(state, capture, current_user, session).await?;
            let mut messages = Vec::new();
            messages.push(AnalysisSocketServerMessage::CachePurged {
                action_id: action_id.clone(),
                total_matching: summary.total_matching,
                protocols: summary.protocols,
            });
            messages.extend(
                refresh_signal_subscriptions(state, capture, current_user, session, action_id)
                    .await?,
            );
            Ok(messages)
        }
        AnalysisSocketClientMessage::SetViewport {
            action_id: _,
            start_row,
            end_row,
        } => {
            // Persist the viewport so future live updates know what the
            // client is looking at. Stored even for empty ranges so the
            // server has an accurate "client is currently focused on
            // nothing" signal.
            session.viewport = Some((start_row, end_row));
            if end_row <= start_row {
                return Ok(vec![AnalysisSocketServerMessage::Block {
                    action_id,
                    start_row,
                    end_row,
                    rows: Vec::new(),
                    last_row: Some(0),
                    protocols: Vec::new(),
                    total_matching: 0,
                }]);
            }

            let limit = end_row - start_row;
            let query =
                normalize_analysis_socket_query(session.filters.clone(), start_row, Some(limit));
            let page = load_capture_messages_page_for_query(
                state,
                capture,
                current_user.record.id,
                &query,
            )
            .await?;

            let actual_end = start_row + page.messages.len();
            let last_row = if page.next_offset.is_none() {
                Some(page.total_matching_messages)
            } else {
                None
            };

            Ok(vec![AnalysisSocketServerMessage::Block {
                action_id,
                start_row,
                end_row: actual_end,
                rows: page.messages,
                last_row,
                protocols: page.protocols,
                total_matching: page.total_matching_messages,
            }])
        }
        AnalysisSocketClientMessage::SubscribeSignals {
            action_id: _,
            subscription_id,
            definitions,
        } => {
            session.signal_subscriptions.insert(
                subscription_id.clone(),
                AnalysisSocketSignalSubscription {
                    definitions: definitions.clone(),
                },
            );
            let series =
                evaluate_subscription_series(state, capture, current_user, session, &definitions)
                    .await?;
            Ok(series
                .into_iter()
                .map(|s| AnalysisSocketServerMessage::SignalSeries {
                    action_id: action_id.clone(),
                    subscription_id: subscription_id.clone(),
                    series: s,
                })
                .collect())
        }
        AnalysisSocketClientMessage::UnsubscribeSignals {
            action_id: _,
            subscription_id,
        } => {
            session.signal_subscriptions.remove(&subscription_id);
            Ok(Vec::new())
        }
    }
}

struct AnalysisSocketSummary {
    total_matching: usize,
    protocols: Vec<ProtocolSummaryDto>,
}

async fn load_messages_summary(
    state: &AppState,
    capture: &DbCapture,
    current_user: &CurrentUser,
    session: &AnalysisSocketSession,
) -> ApiResult<AnalysisSocketSummary> {
    // Reuse the page loader with limit=0 to ask for the metadata only. The
    // server still returns totals/protocols even when no rows are requested.
    let query = normalize_analysis_socket_query(session.filters.clone(), 0, Some(1));
    let page = load_capture_messages_page_for_query(state, capture, current_user.record.id, &query)
        .await?;
    Ok(AnalysisSocketSummary {
        total_matching: page.total_matching_messages,
        protocols: page.protocols,
    })
}

async fn refresh_signal_subscriptions(
    state: &AppState,
    capture: &DbCapture,
    current_user: &CurrentUser,
    session: &AnalysisSocketSession,
    action_id: Option<String>,
) -> ApiResult<Vec<AnalysisSocketServerMessage>> {
    let mut messages = Vec::new();
    for (subscription_id, subscription) in &session.signal_subscriptions {
        let series = evaluate_subscription_series(
            state,
            capture,
            current_user,
            session,
            &subscription.definitions,
        )
        .await?;
        for s in series {
            messages.push(AnalysisSocketServerMessage::SignalSeries {
                action_id: action_id.clone(),
                subscription_id: subscription_id.clone(),
                series: s,
            });
        }
    }
    Ok(messages)
}

async fn evaluate_subscription_series(
    state: &AppState,
    capture: &DbCapture,
    current_user: &CurrentUser,
    session: &AnalysisSocketSession,
    definitions: &[AnalysisSocketSignalDefinitionInput],
) -> ApiResult<Vec<AnalysisSocketSignalSeries>> {
    evaluate_capture_signal_definitions(
        state,
        capture,
        current_user.record.id,
        definitions,
        session.filters.replay_elapsed_ms,
    )
    .await
}

async fn send_analysis_socket_message(
    socket: &mut WebSocket,
    message: &AnalysisSocketServerMessage,
) -> Result<(), axum::Error> {
    let payload = serde_json::to_string(message).unwrap_or_else(|error| {
        serde_json::json!({
            "type": "error",
            "actionId": serde_json::Value::Null,
            "scope": "session",
            "message": format!("Failed to serialize analysis socket payload: {error}"),
        })
        .to_string()
    });
    socket.send(Message::Text(payload.into())).await
}

fn analysis_socket_action_id(message: &AnalysisSocketClientMessage) -> Option<&str> {
    match message {
        AnalysisSocketClientMessage::SetFilters { action_id, .. }
        | AnalysisSocketClientMessage::SetViewport { action_id, .. }
        | AnalysisSocketClientMessage::SubscribeSignals { action_id, .. }
        | AnalysisSocketClientMessage::UnsubscribeSignals { action_id, .. } => action_id.as_deref(),
    }
}

fn analysis_socket_message_scope(
    message: &AnalysisSocketClientMessage,
) -> AnalysisSocketErrorScope {
    match message {
        AnalysisSocketClientMessage::SubscribeSignals { .. }
        | AnalysisSocketClientMessage::UnsubscribeSignals { .. } => {
            AnalysisSocketErrorScope::Signals
        }
        AnalysisSocketClientMessage::SetFilters { .. }
        | AnalysisSocketClientMessage::SetViewport { .. } => AnalysisSocketErrorScope::Messages,
    }
}

fn api_error_message(error: &(StatusCode, Json<ErrorResponseDto>)) -> String {
    error.1.0.error.clone()
}

fn normalize_analysis_socket_query(
    filters: AnalysisSocketFiltersInput,
    offset: usize,
    limit: Option<usize>,
) -> NormalizedCaptureMessagesQuery {
    NormalizedCaptureMessagesQuery {
        offset,
        limit: limit
            .unwrap_or(DEFAULT_MESSAGE_PAGE_SIZE)
            .clamp(1, MAX_MESSAGE_PAGE_SIZE),
        query: filters
            .query
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty()),
        protocol: filters
            .protocol
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty()),
        source: filters
            .source
            .into_iter()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .collect(),
        destination: filters
            .destination
            .into_iter()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .collect(),
        expression: filters
            .expression
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty()),
        replay_elapsed_ms: filters.replay_elapsed_ms,
    }
}

async fn evaluate_capture_signal_definitions(
    state: &AppState,
    capture: &DbCapture,
    user_id: Uuid,
    definitions: &[AnalysisSocketSignalDefinitionInput],
    replay_elapsed_ms: Option<u64>,
) -> ApiResult<Vec<AnalysisSocketSignalSeries>> {
    let mut series = Vec::with_capacity(definitions.len());

    for definition in definitions {
        let response = evaluate_capture_signal_response(
            state,
            capture,
            user_id,
            &EvaluateCaptureSignalRequestDto {
                value_expression: definition.value_expression.clone(),
                include_expression: definition.include_expression.clone(),
                replay_elapsed_ms,
            },
        )
        .await?;

        series.push(AnalysisSocketSignalSeries {
            signal_id: definition.signal_id.clone(),
            name: definition.name.clone(),
            matched_count: response.matched_count,
            points: response.points,
        });
    }

    Ok(series)
}

#[utoipa::path(
    post,
    path = "/teams",
    tag = "netalizer_server",
    summary = "Create a team",
    description = "Creates a new team owned by the authenticated caller. The creator is added as the initial owner and the response returns the fully populated team record, including the starting membership roster.",
    request_body(
        content = CreateTeamRequestDto,
        description = "JSON body describing the team to create, including a required human-readable name and optional slug and description fields."
    ),
    responses(
        (status = 201, description = "The team was created successfully. The response includes the persisted team id, slug, membership role for the caller, and the initial member list containing the owner.", body = TeamDto),
        (status = 400, description = "The request body was invalid, such as a missing or blank team name after trimming.", body = ErrorResponseDto),
        (status = 401, description = "The caller was not authenticated, so the service could not create a team tied to a user identity.", body = ErrorResponseDto),
        (status = 500, description = "The service failed while creating the team or loading its initial membership state from the repository.", body = ErrorResponseDto)
    )
)]
async fn create_team(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<CreateTeamRequestDto>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    let name = request.name.trim();
    if name.is_empty() {
        return Err(bad_request_error("Team name is required"));
    }

    let requested_slug = request.slug.as_deref().unwrap_or(name);
    let slug = slugify(requested_slug);
    let team = state
        .repository
        .create_group(
            current_user.record.id,
            name,
            &slug,
            request.description.as_deref(),
        )
        .await
        .map_err(internal_error)?;

    let members = state
        .repository
        .list_group_members(team.id)
        .await
        .map_err(internal_error)?;

    Ok((StatusCode::CREATED, Json(map_team(team, members)?)))
}

#[utoipa::path(
    get,
    path = "/teams",
    tag = "netalizer_server",
    summary = "List teams for the current user",
    description = "Returns every team the authenticated caller belongs to, including the caller's membership role and the current team member roster.",
    responses(
        (status = 200, description = "Team listing succeeded. Each team includes its persisted metadata, the caller's membership role, and the currently resolved set of team members.", body = [TeamDto]),
        (status = 401, description = "The caller was not authenticated, so the service could not determine which teams should be visible.", body = ErrorResponseDto),
        (status = 500, description = "The service failed while loading team memberships or member rosters from the repository.", body = ErrorResponseDto)
    )
)]
async fn list_teams(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    let teams = state
        .repository
        .list_groups_for_user(current_user.record.id)
        .await
        .map_err(internal_error)?;

    let mut response = Vec::with_capacity(teams.len());
    for team in teams {
        let members = state
            .repository
            .list_group_members(team.id)
            .await
            .map_err(internal_error)?;
        response.push(map_team(team, members)?);
    }

    Ok((StatusCode::OK, Json(response)))
}

#[utoipa::path(
    post,
    path = "/teams/{team_id}/members",
    tag = "netalizer_server",
    summary = "Add a member to a team",
    description = "Adds or updates a user membership for the target team. The caller must be allowed to manage the team, and the request may include optional identity fields used to seed or refresh the known user profile.",
    params(
        ("team_id" = String, Path, description = "Persistent team id to add a member to.")
    ),
    request_body(
        content = AddTeamMemberRequestDto,
        description = "JSON body describing the user to add to the team, including the required subject and the role that should be granted within the team."
    ),
    responses(
        (status = 204, description = "The membership mutation succeeded. No response body is returned when the member was added or updated successfully."),
        (status = 400, description = "The request body was invalid, such as a missing or blank member subject.", body = ErrorResponseDto),
        (status = 401, description = "The caller was not authenticated, so the service could not authorize a team membership change.", body = ErrorResponseDto),
        (status = 403, description = "The caller does not have sufficient permissions to manage the specified team.", body = ErrorResponseDto),
        (status = 500, description = "The service failed while ensuring the target user exists or while writing the membership update to the repository.", body = ErrorResponseDto)
    )
)]
async fn add_team_member(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(team_id): AxumPath<Uuid>,
    Json(request): Json<AddTeamMemberRequestDto>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    if !state
        .repository
        .user_can_manage_group(team_id, current_user.record.id)
        .await
        .map_err(internal_error)?
    {
        return Err(forbidden_error(
            "You do not have permission to manage this team",
        ));
    }

    let subject = request.subject.trim();
    if subject.is_empty() {
        return Err(bad_request_error("Member subject is required"));
    }

    let target_user = state
        .repository
        .ensure_user(&AuthenticatedToken {
            subject: subject.to_string(),
            email: request.email.clone(),
            preferred_username: request.preferred_username.clone(),
            display_name: request.display_name.clone(),
        })
        .await
        .map_err(internal_error)?;

    state
        .repository
        .add_group_member(team_id, target_user.id, request.role.as_db_value())
        .await
        .map_err(internal_error)?;

    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/groups",
    tag = "netalizer_server",
    summary = "Create a collaboration group",
    description = "Creates a new group owned by the authenticated caller. The creator is added as the initial owner and the response returns the fully populated group record, including the starting membership roster.",
    request_body(
        content = CreateGroupRequestDto,
        description = "JSON body describing the group to create, including a required human-readable name and optional slug and description fields."
    ),
    responses(
        (status = 201, description = "The group was created successfully. The response includes the persisted group id, slug, membership role for the caller, and the initial member list containing the owner.", body = GroupDto),
        (status = 400, description = "The request body was invalid, such as a missing or blank group name after trimming.", body = ErrorResponseDto),
        (status = 401, description = "The caller was not authenticated, so the service could not create a group tied to a user identity.", body = ErrorResponseDto),
        (status = 500, description = "The service failed while creating the group or loading its initial membership state from the repository.", body = ErrorResponseDto)
    )
)]
async fn create_group(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<CreateGroupRequestDto>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    let name = request.name.trim();
    if name.is_empty() {
        return Err(bad_request_error("Group name is required"));
    }

    let requested_slug = request.slug.as_deref().unwrap_or(name);
    let slug = slugify(requested_slug);
    let group = state
        .repository
        .create_group(
            current_user.record.id,
            name,
            &slug,
            request.description.as_deref(),
        )
        .await
        .map_err(internal_error)?;

    let members = state
        .repository
        .list_group_members(group.id)
        .await
        .map_err(internal_error)?;

    Ok((StatusCode::CREATED, Json(map_group(group, members)?)))
}

#[utoipa::path(
    get,
    path = "/groups",
    tag = "netalizer_server",
    summary = "List groups for the current user",
    description = "Returns every collaboration group the authenticated caller belongs to, including the caller's membership role and the current group member roster.",
    responses(
        (status = 200, description = "Group listing succeeded. Each group includes its persisted metadata, the caller's membership role, and the currently resolved set of group members.", body = [GroupDto]),
        (status = 401, description = "The caller was not authenticated, so the service could not determine which groups should be visible.", body = ErrorResponseDto),
        (status = 500, description = "The service failed while loading group memberships or member rosters from the repository.", body = ErrorResponseDto)
    )
)]
async fn list_groups(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    let groups = state
        .repository
        .list_groups_for_user(current_user.record.id)
        .await
        .map_err(internal_error)?;

    let mut response = Vec::with_capacity(groups.len());
    for group in groups {
        let members = state
            .repository
            .list_group_members(group.id)
            .await
            .map_err(internal_error)?;
        response.push(map_group(group, members)?);
    }

    Ok((StatusCode::OK, Json(response)))
}

#[utoipa::path(
    post,
    path = "/groups/{group_id}/members",
    tag = "netalizer_server",
    summary = "Add a member to a group",
    description = "Adds or updates a user membership for the target group. The caller must be allowed to manage the group, and the request may include optional identity fields used to seed or refresh the known user profile.",
    params(
        ("group_id" = String, Path, description = "Persistent group id to add a member to.")
    ),
    request_body(
        content = AddGroupMemberRequestDto,
        description = "JSON body describing the user to add to the group, including the required subject and the role that should be granted within the group."
    ),
    responses(
        (status = 204, description = "The membership mutation succeeded. No response body is returned when the member was added or updated successfully."),
        (status = 400, description = "The request body was invalid, such as a missing or blank member subject.", body = ErrorResponseDto),
        (status = 401, description = "The caller was not authenticated, so the service could not authorize a group membership change.", body = ErrorResponseDto),
        (status = 403, description = "The caller does not have sufficient permissions to manage the specified group.", body = ErrorResponseDto),
        (status = 500, description = "The service failed while ensuring the target user exists or while writing the membership update to the repository.", body = ErrorResponseDto)
    )
)]
async fn add_group_member(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(group_id): AxumPath<Uuid>,
    Json(request): Json<AddGroupMemberRequestDto>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    if !state
        .repository
        .user_can_manage_group(group_id, current_user.record.id)
        .await
        .map_err(internal_error)?
    {
        return Err(forbidden_error(
            "You do not have permission to manage this group",
        ));
    }

    let subject = request.subject.trim();
    if subject.is_empty() {
        return Err(bad_request_error("Member subject is required"));
    }

    let target_user = state
        .repository
        .ensure_user(&AuthenticatedToken {
            subject: subject.to_string(),
            email: request.email.clone(),
            preferred_username: request.preferred_username.clone(),
            display_name: request.display_name.clone(),
        })
        .await
        .map_err(internal_error)?;

    state
        .repository
        .add_group_member(group_id, target_user.id, request.role.as_db_value())
        .await
        .map_err(internal_error)?;

    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(
    post,
    path = "/captures/{capture_id}/shares/groups",
    tag = "netalizer_server",
    summary = "Share a capture with a group",
    description = "Creates or updates a group grant for a persisted capture. The caller must own the capture and also be able to manage the target group in order to assign a permission level.",
    params(
        ("capture_id" = String, Path, description = "Persistent capture id to share with a group.")
    ),
    request_body(
        content = ShareCaptureWithGroupRequestDto,
        description = "JSON body naming the target group and the permission level that group should receive for the persisted capture."
    ),
    responses(
        (status = 201, description = "The share grant was created successfully. The response includes the capture id, target group id and name, granted permission level, and the timestamp of the resulting grant record.", body = CaptureGroupGrantDto),
        (status = 400, description = "The request body was invalid, such as a malformed group id or unsupported permission payload.", body = ErrorResponseDto),
        (status = 401, description = "The caller was not authenticated, so the service could not authorize capture sharing.", body = ErrorResponseDto),
        (status = 403, description = "The caller either does not own the capture or lacks permission to manage the target group.", body = ErrorResponseDto),
        (status = 500, description = "The service failed while creating or updating the persisted capture-to-group grant in the repository.", body = ErrorResponseDto)
    )
)]
async fn share_capture_with_group(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(capture_id): AxumPath<Uuid>,
    Json(request): Json<ShareCaptureWithGroupRequestDto>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    let group_id = Uuid::parse_str(&request.group_id)
        .map_err(|_| bad_request_error("groupId must be a valid UUID"))?;

    if !state
        .repository
        .user_owns_capture(capture_id, current_user.record.id)
        .await
        .map_err(internal_error)?
    {
        return Err(forbidden_error(
            "Only the capture owner can share this capture",
        ));
    }

    if !state
        .repository
        .user_can_manage_group(group_id, current_user.record.id)
        .await
        .map_err(internal_error)?
    {
        return Err(forbidden_error(
            "You must be a group owner or admin to share captures to this group",
        ));
    }

    let grant = state
        .repository
        .share_capture_with_group(
            capture_id,
            group_id,
            current_user.record.id,
            request.permission.as_db_value(),
        )
        .await
        .map_err(internal_error)?;

    let permission = PermissionLevelDto::from_db_value(&grant.permission)
        .ok_or_else(|| internal_error("Unexpected permission value in database"))?;

    Ok((
        StatusCode::CREATED,
        Json(CaptureGroupGrantDto {
            capture_id: grant.capture_id.to_string(),
            group_id: grant.group_id.to_string(),
            group_name: grant.group_name,
            permission,
            granted_at: grant.granted_at.to_rfc3339(),
        }),
    ))
}

fn build_message_parser(protocol_root: &Path, dbc_root: Option<&Path>) -> Result<MessageParser> {
    let mut parser = MessageParser::new().context("Failed to initialize MessageParser")?;
    let (loaded, skipped) = load_protocol_dir(protocol_root, &mut parser)?;
    log::info!(
        "Loaded {loaded} protocol files from {} ({skipped} skipped)",
        protocol_root.display()
    );
    if let Some(dbc_root) = dbc_root
        && dbc_root.exists()
    {
        let (loaded, skipped) = load_protocol_dir(dbc_root, &mut parser)?;
        log::info!(
            "Loaded {loaded} protocol files from {} ({skipped} skipped)",
            dbc_root.display()
        );
    }
    Ok(parser)
}

async fn build_message_parser_for_user(state: &AppState, user_id: Uuid) -> Result<MessageParser> {
    build_message_parser_for_scope(state, user_id, VehicleScopeContext::default()).await
}

async fn build_message_parser_for_scope(
    state: &AppState,
    user_id: Uuid,
    scope: VehicleScopeContext,
) -> Result<MessageParser> {
    let mut parser = build_message_parser(
        state.protocol_root.as_ref().as_path(),
        state.dbc_root.as_deref().map(|p| p.as_path()),
    )?;
    let databases = select_effective_protocol_databases(
        state.repository.list_protocol_databases(user_id).await?,
        scope,
    );

    for database in databases {
        let bytes = state
            .storage
            .get_protocol_database(&database.s3_key)
            .await?;
        let suffix = match database.file_kind.as_str() {
            "dbc" => ".dbc",
            "vsdb" => ".vsdb",
            _ => ".yml",
        };
        let mut file = TempFileBuilder::new()
            .prefix("netalizer-protocol-")
            .suffix(suffix)
            .tempfile()?;
        file.write_all(bytes.as_ref())?;
        file.flush()?;
        if let Err(error) = parser.load_file(file.path().to_path_buf()) {
            log::warn!(
                "Skipping protocol database {} ({}): {error:#}",
                database.id,
                database.name,
            );
        }
    }

    Ok(parser)
}

fn select_effective_protocol_databases(
    databases: Vec<DbProtocolDatabase>,
    scope: VehicleScopeContext,
) -> Vec<DbProtocolDatabase> {
    let mut matched = databases
        .into_iter()
        .filter(|database| protocol_database_matches_scope(database, scope))
        .collect::<Vec<_>>();

    matched.sort_by(|left, right| left.uploaded_at.cmp(&right.uploaded_at));

    matched
}

fn protocol_database_matches_scope(
    database: &DbProtocolDatabase,
    scope: VehicleScopeContext,
) -> bool {
    scope
        .platform_id
        .is_some_and(|platform_id| database.platform_id == platform_id)
}

fn evaluate_message_expression(
    expression: &binary_parser::Expression,
    message: &ExpressionFilterMessageDto,
) -> bool {
    solve_message_expression(expression, message).is_some_and(|value| !number_is_zero(&value))
}

fn solve_message_expression(
    expression: &binary_parser::Expression,
    message: &ExpressionFilterMessageDto,
) -> Option<Number> {
    expression.solve(
        |tag, _var_type| {
            message
                .flattened_signals
                .get(tag.get_name())
                .and_then(signal_value_to_number)
        },
        |_| None,
    )
}

fn signal_value_to_number(value: &SignalValueDto) -> Option<Number> {
    match value {
        SignalValueDto::Number(number) => number_from_str(&number.to_string()),
        SignalValueDto::Bool(flag) => Some(if *flag { number_one() } else { number_zero() }),
        SignalValueDto::Text(text) => number_from_str(text),
    }
}

fn number_to_signal_value(value: &Number) -> SignalValueDto {
    if let Some(as_f64) = number_to_f64(value)
        && number_from_str(&as_f64.to_string()).as_ref() == Some(value)
    {
        SignalValueDto::Number(as_f64)
    } else {
        SignalValueDto::Text(value.to_string())
    }
}

/// Recursively load every supported protocol file under `dir`.
/// Returns `(loaded, skipped)` counts so callers can surface coverage at
/// startup. A file is counted as `skipped` if it has the right extension
/// but the parser refused it (e.g. malformed DBC).
fn load_protocol_dir(dir: &Path, parser: &mut MessageParser) -> Result<(usize, usize)> {
    let mut loaded = 0usize;
    let mut skipped = 0usize;
    for entry in std::fs::read_dir(dir)
        .with_context(|| format!("Failed to read protocol dir {}", dir.display()))?
    {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            let (l, s) = load_protocol_dir(&path, parser)?;
            loaded += l;
            skipped += s;
            continue;
        }

        let Some(ext) = path.extension().and_then(|ext| ext.to_str()) else {
            continue;
        };

        if matches!(ext, "yml" | "dbc" | "vsdb") {
            match parser.load_file(path.clone()) {
                Ok(()) => loaded += 1,
                Err(error) => {
                    skipped += 1;
                    log::warn!("Skipping protocol file {}: {error:#}", path.display());
                }
            }
        }
    }

    Ok((loaded, skipped))
}

fn enumerate_builtin_protocols(root: &Path) -> Vec<GlobalProtocolRecordDto> {
    let mut records = Vec::new();
    collect_builtin_protocols(root, root, &mut records);
    records.sort_by(|left, right| left.name.cmp(&right.name));
    records
}

/// Transcode a raw protocol-database file to the YAML "ANDF Protocol +
/// Hooks" wire format the frontend speaks.
///
/// - `.dbc` → parsed with `dbc_parser::gen_hook_from_dbc_string`, then the
///   resulting `Protocol` is re-serialized as YAML so the editor and runtime
///   see the same structure as a hand-written ANDF file.
/// - `.yml` / `.yaml` → returned verbatim.
/// - Other extensions → returned verbatim and labeled with their original
///   filename; the caller already restricts uploads to known kinds, so this
///   path mostly handles legacy or unknown content.
///
/// Returns `(content_string, mime_type, file_name)`.
fn transcode_protocol_for_frontend(
    raw: &[u8],
    file_name: &str,
) -> Result<(String, &'static str, String), anyhow::Error> {
    let extension = std::path::Path::new(file_name)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase());

    match extension.as_deref() {
        Some("dbc") => {
            let dbc_text = std::str::from_utf8(raw)
                .context("DBC file is not valid UTF-8")?;
            let protocol = dbc_parser::gen_hook_from_dbc_string(dbc_text)
                .context("failed to parse DBC")?;
            // Serialize to YAML, then post-process: the DBC parser emits each
            // hook's decoding inline (`hook.decoding: { type: group, ... }`),
            // but the ANDF editor / runtime expect a top-level `decodings:`
            // map with hooks referencing decodings by name. Lift the inline
            // objects out so both shapes match.
            let yaml_doc =
                serde_yaml::to_value(&protocol).context("failed to convert DBC to YAML")?;
            let lifted = lift_inline_decodings(yaml_doc);
            let yaml = serde_yaml::to_string(&lifted)
                .context("failed to serialize transcoded protocol")?;
            // Surface the file to the UI as YAML even though the source was a
            // DBC, so editors / validators apply ANDF rules instead of DBC ones.
            let new_name = match file_name.strip_suffix(".dbc").or_else(|| {
                file_name
                    .strip_suffix(".DBC")
                    .or_else(|| file_name.strip_suffix(".Dbc"))
            }) {
                Some(stem) => format!("{stem}.yml"),
                None => format!("{file_name}.yml"),
            };
            Ok((yaml, "text/yaml; charset=utf-8", new_name))
        }
        _ => {
            let text = std::str::from_utf8(raw)
                .context("protocol file is not valid UTF-8")?
                .to_string();
            Ok((text, "text/plain; charset=utf-8", file_name.to_string()))
        }
    }
}

/// Walk a serialized `Protocol` YAML value and lift every inline hook
/// decoding object into a top-level `decodings:` map, leaving each hook
/// with a plain string reference. The frontend protocol editor and runtime
/// require this shape (`hooks[*].decoding` must be a string, not an inline
/// object); the DBC parser emits inline objects, so we normalize here.
///
/// Names are derived from the decoding's own `name` field; collisions get
/// numeric suffixes (`Foo`, `Foo_2`, ...).
fn lift_inline_decodings(mut doc: serde_yaml::Value) -> serde_yaml::Value {
    use serde_yaml::{Mapping, Value};

    let decodings_key = Value::String("decodings".to_string());
    let hooks_key = Value::String("hooks".to_string());
    let decoding_key = Value::String("decoding".to_string());

    let Some(root) = doc.as_mapping_mut() else {
        return doc;
    };

    // Start with any pre-existing `decodings:` map (extracted up front so we
    // can mutate `hooks` without overlapping borrows).
    let mut decodings_map: Mapping = root
        .remove(&decodings_key)
        .and_then(|v| match v {
            Value::Mapping(m) => Some(m),
            _ => None,
        })
        .unwrap_or_default();
    let mut used_names: std::collections::HashSet<String> = decodings_map
        .keys()
        .filter_map(|k| k.as_str().map(str::to_string))
        .collect();

    if let Some(hooks_value) = root.get_mut(&hooks_key)
        && let Some(hooks) = hooks_value.as_sequence_mut()
    {
        for hook in hooks.iter_mut() {
            let Some(hook_map) = hook.as_mapping_mut() else {
                continue;
            };
            let Some(decoding_value) = hook_map.get(&decoding_key).cloned() else {
                continue;
            };

            // Already a string reference — nothing to do.
            if decoding_value.is_string() {
                continue;
            }
            let Some(decoding_obj) = decoding_value.as_mapping() else {
                continue;
            };

            // Derive a stable, unique name for this lifted decoding.
            let candidate_name = decoding_obj
                .get(&Value::String("name".to_string()))
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .or_else(|| {
                    decoding_obj
                        .get(&Value::String("tag".to_string()))
                        .and_then(|v| v.as_str())
                        .map(str::to_string)
                })
                .unwrap_or_else(|| "Decoding".to_string());

            let mut name = candidate_name.clone();
            let mut suffix = 2usize;
            while used_names.contains(&name) {
                name = format!("{candidate_name}_{suffix}");
                suffix += 1;
            }
            used_names.insert(name.clone());

            decodings_map.insert(Value::String(name.clone()), decoding_value);
            hook_map.insert(decoding_key.clone(), Value::String(name));
        }
    }

    if !decodings_map.is_empty() {
        root.insert(decodings_key, Value::Mapping(decodings_map));
    }

    doc
}

/// Resolve a `builtin:<relative>` id to its on-disk path, searching the
/// primary protocol root first and the DBC root second. Returns the
/// canonicalized path on success so callers can serve the bytes safely
/// without falling outside the configured roots.
fn resolve_builtin_protocol_path(state: &AppState, relative: &str) -> Option<PathBuf> {
    let mut roots: Vec<&Path> = vec![state.protocol_root.as_ref().as_path()];
    if let Some(dbc_root) = state.dbc_root.as_deref() {
        roots.push(dbc_root.as_path());
    }
    for root in roots {
        let canonical_root = match root.canonicalize() {
            Ok(p) => p,
            Err(_) => continue,
        };
        let candidate = root.join(relative);
        let Ok(canonical) = candidate.canonicalize() else {
            continue;
        };
        if canonical.starts_with(&canonical_root) {
            return Some(canonical);
        }
    }
    None
}

fn collect_builtin_protocols(root: &Path, dir: &Path, records: &mut Vec<GlobalProtocolRecordDto>) {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            log::warn!("Skipping builtin protocol dir {}: {error:#}", dir.display());
            return;
        }
    };

    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_builtin_protocols(root, &path, records);
            continue;
        }

        let Some(ext) = path.extension().and_then(|ext| ext.to_str()) else {
            continue;
        };

        let file_kind = match ext.to_ascii_lowercase().as_str() {
            "yml" | "yaml" => "andf",
            "dbc" => "dbc",
            "vsdb" => "vsdb",
            _ => continue,
        };

        let metadata = match entry.metadata() {
            Ok(metadata) => metadata,
            Err(error) => {
                log::warn!(
                    "Skipping builtin protocol file {}: {error:#}",
                    path.display()
                );
                continue;
            }
        };

        let relative = path
            .strip_prefix(root)
            .unwrap_or(path.as_path())
            .to_string_lossy()
            .replace('\\', "/");
        let name = builtin_protocol_display_name(&path, file_kind, &relative);
        let uploaded_at = metadata
            .modified()
            .ok()
            .map(chrono::DateTime::<chrono::Utc>::from)
            .unwrap_or_else(chrono::Utc::now)
            .to_rfc3339();

        records.push(GlobalProtocolRecordDto {
            id: format!("builtin:{relative}"),
            name: name.clone(),
            slug: relative.clone(),
            file_kind: file_kind.to_string(),
            file_size: metadata.len() as i64,
            content_type: None,
            checksum_sha256: String::new(),
            storage_key: format!("builtin:{relative}"),
            created_at: uploaded_at,
        });
    }
}

fn builtin_protocol_display_name(path: &Path, file_kind: &str, relative: &str) -> String {
    if file_kind == "andf" {
        if let Ok(bytes) = std::fs::read(path) {
            if let Ok(text) = std::str::from_utf8(&bytes) {
                if let Ok(Some(name)) = yml_parser::read_protocol_name(text) {
                    return name;
                }
            }
        }
    }

    path.file_stem()
        .and_then(|value| value.to_str())
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| relative.to_string())
}

fn decode_capture(
    parser: &MessageParser,
    _file_name: &str,
    file_bytes: &[u8],
) -> Result<DecodedCapture> {
    let captured_frames = parse_capture_frames(file_bytes)?;
    let mut messages = Vec::new();
    let mut signal_formats = BTreeMap::new();
    let hidden_tags = parser.hidden_protocol_tags();

    for (index, captured) in captured_frames.into_iter().enumerate() {
        let buffer = Arc::new(Buffer::new(Arc::new(captured.frame.clone())));
        let Some(result) = parser.parse_buffer(buffer) else {
            continue;
        };
        let Some(state) = result.read().ok() else {
            continue;
        };
        let Some((message, message_formats)) = build_message_response(
            index,
            &captured.timestamp,
            captured.frame,
            &*state,
            hidden_tags,
        ) else {
            continue;
        };
        merge_signal_formats(&mut signal_formats, &message_formats);
        messages.push(message);
    }

    let mut protocol_counts = BTreeMap::<String, usize>::new();
    for message in &messages {
        *protocol_counts.entry(message.protocol.clone()).or_insert(0) += 1;
    }

    let protocols = protocol_counts
        .into_iter()
        .map(|(name, count)| ProtocolSummaryDto { name, count })
        .collect::<Vec<_>>();

    Ok(DecodedCapture {
        messages,
        protocols,
        signal_formats,
    })
}

fn build_message_response(
    index: usize,
    timestamp: &str,
    frame: Vec<u8>,
    state: &dyn ProcessedState,
    hidden_tags: &std::collections::HashSet<String>,
) -> Option<(ParsedMessageDto, BTreeMap<String, String>)> {
    let mut ordered_signals = IndexMap::new();
    let mut signal_formats = BTreeMap::<String, String>::new();

    for inst in state.get_variable_instances() {
        let variable = inst.get_variable();
        let tags = variable.get_tags();
        let Some(primary_tag) = tags.last() else {
            continue;
        };
        let tag_name = primary_tag.get_name();
        if !is_visible_tag(tag_name) {
            continue;
        }
        if is_hidden_tag(tag_name, hidden_tags) {
            continue;
        }

        if let Some(fmt) = variable.get_format() {
            signal_formats.insert(tag_name.to_string(), fmt.to_string());
        }

        if let Some(value) = inst.get_value() {
            ordered_signals.insert(tag_name.to_string(), number_to_signal_value(&value));
        }
    }

    // If every signal was hidden (or there were none), drop the message entirely
    // so hidden decodings don't surface as empty rows.
    if ordered_signals.is_empty() {
        return None;
    }

    signal_formats = expand_signal_formats(&ordered_signals, &signal_formats);
    let protocol = infer_protocol(ordered_signals.keys().map(|key| key.as_str()));
    let signal_tree = build_signal_tree(&ordered_signals);

    Some((
        ParsedMessageDto {
            id: format!("msg-{index}"),
            index,
            timestamp: timestamp.to_string(),
            protocol,
            size_bytes: frame.len(),
            raw_hex: frame
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<Vec<_>>()
                .join(" "),
            signal_tree,
        },
        signal_formats,
    ))
}

fn merge_signal_formats(target: &mut BTreeMap<String, String>, source: &BTreeMap<String, String>) {
    for (path, format) in source {
        target.entry(path.clone()).or_insert_with(|| format.clone());
    }
}

fn is_visible_tag(tag: &str) -> bool {
    !tag.starts_with("parser.")
}

/// Returns `true` when `tag`'s top-level component (`foo` in `foo.bar.baz`) appears
/// in `hidden_tags`. Comparison is case-insensitive against lowercased entries.
fn is_hidden_tag(tag: &str, hidden_tags: &std::collections::HashSet<String>) -> bool {
    if hidden_tags.is_empty() {
        return false;
    }
    let top = tag.split('.').next().unwrap_or(tag).to_ascii_lowercase();
    hidden_tags.contains(&top)
}

fn infer_protocol<'a>(tags: impl Iterator<Item = &'a str>) -> String {
    let tag_list = tags.collect::<Vec<_>>();
    let priority = [
        "dhcp", "someip", "icmp", "arp", "tcp", "udp", "ipv6", "ipv4", "eth", "frame",
    ];

    for candidate in priority {
        if tag_list
            .iter()
            .any(|tag| *tag == candidate || tag.starts_with(&format!("{candidate}.")))
        {
            return candidate.to_ascii_uppercase();
        }
    }

    "FRAME".to_string()
}

#[derive(Default)]
struct SignalTreeBuilder {
    value: Option<SignalValueDto>,
    children: IndexMap<String, SignalTreeBuilder>,
}

fn build_signal_tree(flattened: &IndexMap<String, SignalValueDto>) -> Vec<SignalNodeDto> {
    let mut root = IndexMap::<String, SignalTreeBuilder>::new();

    for (path, value) in flattened {
        let mut current = &mut root;
        let parts = path.split('.').collect::<Vec<_>>();

        for (index, part) in parts.iter().enumerate() {
            let node = current.entry((*part).to_string()).or_default();
            if index == parts.len() - 1 {
                node.value = Some(value.clone());
            }
            current = &mut node.children;
        }
    }

    root.into_iter()
        .map(|(name, builder)| finalize_signal_node(name.clone(), name, builder))
        .collect()
}

fn finalize_signal_node(path: String, name: String, builder: SignalTreeBuilder) -> SignalNodeDto {
    let children = builder
        .children
        .into_iter()
        .map(|(child_name, child_builder)| {
            let child_path = format!("{path}.{child_name}");
            finalize_signal_node(child_path, child_name, child_builder)
        })
        .collect::<Vec<_>>();

    SignalNodeDto {
        name,
        path,
        value: builder.value,
        children,
    }
}

fn flatten_signal_tree(nodes: &[SignalNodeDto]) -> BTreeMap<String, SignalValueDto> {
    let mut flattened = BTreeMap::new();
    append_signal_tree_values(nodes, &mut flattened);
    flattened
}

fn append_signal_tree_values(
    nodes: &[SignalNodeDto],
    flattened: &mut BTreeMap<String, SignalValueDto>,
) {
    for node in nodes {
        if let Some(value) = &node.value {
            flattened.insert(node.path.clone(), value.clone());
        }
        append_signal_tree_values(&node.children, flattened);
    }
}

fn expand_signal_formats(
    flattened: &IndexMap<String, SignalValueDto>,
    formats: &BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    let mut expanded = formats.clone();

    for path in flattened.keys() {
        if expanded.contains_key(path) {
            continue;
        }

        if let Some(format) = resolve_signal_format(formats, path) {
            expanded.insert(path.clone(), format);
        }
    }

    expanded
}

fn resolve_signal_format(formats: &BTreeMap<String, String>, path: &str) -> Option<String> {
    if let Some(format) = formats.get(path) {
        return Some(format.clone());
    }

    let prefix = format!("{path}.");
    formats
        .iter()
        .find(|(candidate, _)| candidate.starts_with(&prefix))
        .map(|(_, format)| format.clone())
}

async fn require_authenticated_user(
    headers: &HeaderMap,
    state: &AppState,
) -> ApiResult<CurrentUser> {
    require_authenticated_user_with_token(headers, state, None).await
}

async fn require_authenticated_user_with_token(
    headers: &HeaderMap,
    state: &AppState,
    access_token: Option<&str>,
) -> ApiResult<CurrentUser> {
    let principal = if let Some(bearer) = access_token
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
        .or_else(|| bearer_token(headers))
    {
        state
            .auth
            .authenticate_bearer(&bearer)
            .await
            .map_err(unauthorized_error)?
    } else if let Some(subject) = &state.dev_auth_subject {
        AuthenticatedToken {
            subject: subject.clone(),
            email: None,
            preferred_username: Some(subject.clone()),
            display_name: Some(subject.clone()),
        }
    } else {
        return Err(unauthorized_error("Missing Authorization header"));
    };
    let record = state
        .repository
        .ensure_user(&principal)
        .await
        .map_err(internal_error)?;
    Ok(CurrentUser { record })
}

fn bearer_token(headers: &HeaderMap) -> Option<String> {
    let value = headers.get(axum::http::header::AUTHORIZATION)?;
    let value = value.to_str().ok()?;
    let token = value.strip_prefix("Bearer ")?;
    if token.trim().is_empty() {
        return None;
    }
    Some(token.to_string())
}

async fn read_multipart_upload(mut multipart: Multipart) -> ApiResult<UploadedMultipartPayload> {
    let mut file = None;
    let mut fields = HashMap::new();

    while let Some(field) = multipart.next_field().await.map_err(internal_error)? {
        let name = field.name().map(ToOwned::to_owned).unwrap_or_default();
        if name == "file" {
            let file_name = field
                .file_name()
                .map(|file_name| file_name.to_string())
                .unwrap_or_else(|| "capture.pcap".to_string());
            let content_type = field.content_type().map(|value| value.to_string());
            let bytes = field.bytes().await.map_err(internal_error)?.to_vec();
            file = Some(UploadedFile {
                file_name,
                content_type,
                bytes,
            });
            continue;
        }

        let value = field.text().await.map_err(internal_error)?;
        let trimmed = value.trim();
        if !trimmed.is_empty() {
            fields.insert(name, trimmed.to_string());
        }
    }

    let file = file.ok_or_else(|| bad_request_error("multipart field `file` is required"))?;
    Ok(UploadedMultipartPayload { file, fields })
}

fn parse_optional_uuid_field(
    fields: &HashMap<String, String>,
    field_name: &str,
) -> ApiResult<Option<Uuid>> {
    fields
        .get(field_name)
        .map(|value| parse_uuid_value(value, field_name))
        .transpose()
}

fn resolve_protocol_database_name(
    fields: &HashMap<String, String>,
    file_name: &str,
    file_kind: &str,
    bytes: &[u8],
) -> String {
    if let Some(raw) = fields.get("name") {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    if file_kind == "andf" {
        if let Ok(text) = std::str::from_utf8(bytes) {
            if let Ok(Some(name)) = yml_parser::read_protocol_name(text) {
                return name;
            }
        }
    }
    let stem = std::path::Path::new(file_name)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .map(|stem| stem.trim())
        .filter(|stem| !stem.is_empty());
    stem.unwrap_or(file_name).to_string()
}

fn resolve_capture_kind(
    explicit: Option<&str>,
    file_name: &str,
    bytes: &[u8],
) -> ApiResult<String> {
    if let Some(raw) = explicit {
        let trimmed = raw.trim().to_ascii_lowercase();
        return match trimmed.as_str() {
            "message" | "signal" => Ok(trimmed),
            "" => Ok(infer_capture_kind(file_name, bytes)),
            _ => Err(bad_request_error(
                "`kind` must be either `message` or `signal`",
            )),
        };
    }
    Ok(infer_capture_kind(file_name, bytes))
}

fn infer_capture_kind(file_name: &str, bytes: &[u8]) -> String {
    // Treat `.foo.zst` the same as `.foo` for kind inference — the upload
    // pipeline auto-decompresses zstd-wrapped captures, so a file named
    // `drive.pcap.zst` should still classify as `message`.
    let lower = file_name.to_ascii_lowercase();
    let lower_trimmed = lower.strip_suffix(".zst").unwrap_or(&lower);
    let extension = std::path::Path::new(lower_trimmed)
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or("");
    match extension {
        "pcap" | "pcapng" | "blf" | "asc" => "message".to_string(),
        "csv" | "parquet" => "signal".to_string(),
        "mf4" => {
            if mf4_contains_signal_blocks(bytes) {
                "signal".to_string()
            } else {
                "message".to_string()
            }
        }
        _ => "message".to_string(),
    }
}

fn mf4_contains_signal_blocks(bytes: &[u8]) -> bool {
    const SIGNAL_BLOCK_IDS: [&[u8; 4]; 3] = [b"##AT", b"##CG", b"##SI"];
    SIGNAL_BLOCK_IDS
        .iter()
        .any(|needle| memchr_contains(bytes, needle.as_slice()))
}

fn memchr_contains(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || haystack.len() < needle.len() {
        return false;
    }
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

fn parse_uuid_value(value: &str, field_name: &str) -> ApiResult<Uuid> {
    Uuid::parse_str(value.trim())
        .map_err(|_| bad_request_error(format!("`{field_name}` must be a valid UUID")))
}

fn require_non_empty_text<'a>(value: &'a str, field_name: &str) -> ApiResult<&'a str> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        Err(bad_request_error(format!("`{field_name}` is required")))
    } else {
        Ok(trimmed)
    }
}

fn map_capture_record(capture: &DbCapture) -> CaptureRecordDto {
    CaptureRecordDto {
        id: capture.id.to_string(),
        owner_subject: capture.owner_subject.clone(),
        owner_display_name: capture.owner_display_name.clone(),
        file_name: capture.file_name.clone(),
        content_type: capture.content_type.clone(),
        file_size: capture.file_size,
        checksum_sha256: capture.checksum_sha256.clone(),
        uploaded_at: capture.uploaded_at.to_rfc3339(),
        total_message_count: capture.total_message_count,
        decoded_sector_count: capture.decoded_sector_count,
        capture_kind: capture.capture_kind.clone(),
        fleet_id: capture.fleet_id.map(|value| value.to_string()),
        fleet_name: capture.fleet_name.clone(),
        vehicle_id: capture.vehicle_id.map(|value| value.to_string()),
        vehicle_name: capture.vehicle_name.clone(),
        platform_id: capture.platform_id.map(|value| value.to_string()),
        platform_name: capture.platform_name.clone(),
        effective_permission: capture.effective_permission.clone(),
    }
}

fn map_protocol_database_record(database: &DbProtocolDatabase) -> ProtocolDatabaseRecordDto {
    ProtocolDatabaseRecordDto {
        id: database.id.to_string(),
        owner_subject: database.owner_subject.clone(),
        owner_display_name: database.owner_display_name.clone(),
        name: database.name.clone(),
        file_name: database.file_name.clone(),
        content_type: database.content_type.clone(),
        file_size: database.file_size,
        checksum_sha256: database.checksum_sha256.clone(),
        file_kind: database.file_kind.clone(),
        platform_id: database.platform_id.to_string(),
        platform_name: database.platform_name.clone(),
        platform_version_id: database.platform_version_id.to_string(),
        platform_version_number: database.platform_version_number,
        platform_version_label: database.platform_version_label.clone(),
        uploaded_at: database.uploaded_at.to_rfc3339(),
    }
}

fn map_fleet_record(fleet: &DbFleet, vehicles: Vec<VehicleRecordDto>) -> FleetRecordDto {
    FleetRecordDto {
        id: fleet.id.to_string(),
        name: fleet.name.clone(),
        slug: fleet.slug.clone(),
        description: fleet.description.clone(),
        created_at: fleet.created_at.to_rfc3339(),
        vehicles,
    }
}

fn map_vehicle_record(vehicle: &DbVehicle) -> VehicleRecordDto {
    VehicleRecordDto {
        id: vehicle.id.to_string(),
        fleet_id: vehicle.fleet_id.to_string(),
        platform_id: vehicle.platform_id.to_string(),
        platform_version_id: vehicle.platform_version_id.map(|v| v.to_string()),
        platform_version_number: vehicle.platform_version_number,
        name: vehicle.name.clone(),
        slug: vehicle.slug.clone(),
        description: vehicle.description.clone(),
        created_at: vehicle.created_at.to_rfc3339(),
    }
}

fn map_vehicle_platform_record(vehicle_platform: &DbVehiclePlatform) -> VehiclePlatformRecordDto {
    VehiclePlatformRecordDto {
        id: vehicle_platform.id.to_string(),
        name: vehicle_platform.name.clone(),
        slug: vehicle_platform.slug.clone(),
        description: vehicle_platform.description.clone(),
        created_at: vehicle_platform.created_at.to_rfc3339(),
    }
}

/// Render a synthetic built-in platform with the same shape user-created
/// platforms have, so the frontend can render them in the same list.
fn map_builtin_platform_record(platform: &builtins::BuiltinPlatform) -> VehiclePlatformRecordDto {
    VehiclePlatformRecordDto {
        id: platform.platform_id.to_string(),
        name: platform.name.clone(),
        slug: platform.slug.clone(),
        description: Some(format!(
            "Built-in DBC protocol from {}",
            platform.file_name
        )),
        created_at: platform.modified_at.to_rfc3339(),
    }
}

/// One immutable v1 version per built-in platform. Returned by both the
/// list-versions and latest-version endpoints so frontend flows that load
/// "the latest version" work without special-casing built-ins.
fn map_builtin_platform_version_record(
    platform: &builtins::BuiltinPlatform,
) -> VehiclePlatformVersionRecordDto {
    VehiclePlatformVersionRecordDto {
        id: platform.version_id.to_string(),
        platform_id: platform.platform_id.to_string(),
        version_number: 1,
        label: Some("Built-in".to_string()),
        notes: None,
        created_at: platform.modified_at.to_rfc3339(),
    }
}

/// Render a built-in's underlying DBC as a regular protocol-database listing
/// row. The frontend already knows how to fetch `/databases/{id}/content`
/// (where the server transcodes DBC → ANDF YAML on the fly), so no client
/// changes are needed to consume these.
fn map_builtin_protocol_database_record(
    platform: &builtins::BuiltinPlatform,
) -> ProtocolDatabaseRecordDto {
    ProtocolDatabaseRecordDto {
        id: platform.database_id.to_string(),
        owner_subject: "builtin".to_string(),
        owner_display_name: Some("Netalizer (built-in)".to_string()),
        name: platform.name.clone(),
        file_name: platform.file_name.clone(),
        content_type: Some("text/yaml; charset=utf-8".to_string()),
        file_size: platform.file_size,
        checksum_sha256: String::new(),
        file_kind: "dbc".to_string(),
        platform_id: platform.platform_id.to_string(),
        platform_name: Some(platform.name.clone()),
        platform_version_id: platform.version_id.to_string(),
        platform_version_number: 1,
        platform_version_label: Some("Built-in".to_string()),
        uploaded_at: platform.modified_at.to_rfc3339(),
    }
}

fn map_platform_version_record(
    version: &DbVehiclePlatformVersion,
) -> VehiclePlatformVersionRecordDto {
    VehiclePlatformVersionRecordDto {
        id: version.id.to_string(),
        platform_id: version.vehicle_platform_id.to_string(),
        version_number: version.version_number,
        label: version.label.clone(),
        notes: version.notes.clone(),
        created_at: version.created_at.to_rfc3339(),
    }
}

fn map_global_protocol_record(record: &DbGlobalProtocol) -> GlobalProtocolRecordDto {
    GlobalProtocolRecordDto {
        id: record.id.to_string(),
        name: record.name.clone(),
        slug: record.slug.clone(),
        file_kind: record.file_kind.clone(),
        file_size: record.file_size,
        content_type: record.content_type.clone(),
        checksum_sha256: record.checksum_sha256.clone(),
        storage_key: record.s3_key.clone(),
        created_at: record.created_at.to_rfc3339(),
    }
}

fn map_scoped_user_access(grant: DbScopedUserAccess) -> ApiResult<ScopedUserAccessDto> {
    Ok(ScopedUserAccessDto {
        subject: grant.subject,
        email: grant.email,
        preferred_username: grant.preferred_username,
        display_name: grant.display_name,
        permissions: AccessPolicyDto {
            can_view: grant.can_view,
            can_create: grant.can_create,
            can_edit: grant.can_edit,
            can_delete: grant.can_delete,
        }
        .normalized(),
        granted_at: grant.granted_at.to_rfc3339(),
    })
}

fn map_access_policy(policy: AccessPolicyDto) -> ScopedAccessPolicy {
    let policy = policy.normalized();
    ScopedAccessPolicy {
        can_view: policy.can_view,
        can_create: policy.can_create,
        can_edit: policy.can_edit,
        can_delete: policy.can_delete,
    }
}

fn normalize_capture_messages_query(query: CaptureMessagesQuery) -> NormalizedCaptureMessagesQuery {
    NormalizedCaptureMessagesQuery {
        offset: query.offset.unwrap_or(0),
        limit: query
            .limit
            .unwrap_or(DEFAULT_MESSAGE_PAGE_SIZE)
            .clamp(1, MAX_MESSAGE_PAGE_SIZE),
        query: query
            .query
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty()),
        protocol: query
            .protocol
            .map(|value| value.trim().to_ascii_uppercase())
            .filter(|value| !value.is_empty()),
        source: query
            .source
            .map(|value| {
                value
                    .split(',')
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .map(ToOwned::to_owned)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default(),
        destination: query
            .destination
            .map(|value| {
                value
                    .split(',')
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .map(ToOwned::to_owned)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default(),
        expression: query
            .expression
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty()),
        replay_elapsed_ms: query.replay_elapsed_ms,
    }
}

fn parse_message_timestamp_utc(timestamp: &str) -> Option<chrono::DateTime<chrono::Utc>> {
    chrono::DateTime::parse_from_rfc3339(timestamp)
        .ok()
        .map(|value| value.with_timezone(&chrono::Utc))
}

fn message_is_within_replay_window(
    replay_start: &mut Option<chrono::DateTime<chrono::Utc>>,
    replay_elapsed_ms: Option<u64>,
    message_timestamp: &str,
) -> bool {
    let Some(elapsed_ms) = replay_elapsed_ms else {
        return true;
    };

    let Some(message_timestamp) = parse_message_timestamp_utc(message_timestamp) else {
        return true;
    };

    let replay_start = replay_start.get_or_insert(message_timestamp);
    let elapsed_ms_i64 = i64::try_from(elapsed_ms).unwrap_or(i64::MAX);
    let cutoff = *replay_start + Duration::milliseconds(elapsed_ms_i64);

    message_timestamp <= cutoff
}

async fn ensure_capture_decode_sectors(
    state: &AppState,
    capture: &DbCapture,
    user_id: Uuid,
) -> ApiResult<Vec<DbCaptureDecodeSector>> {
    let sectors = state
        .repository
        .list_capture_decode_sectors(capture.id)
        .await
        .map_err(internal_error)?;
    if !sectors.is_empty() || capture.total_message_count == 0 {
        return Ok(sectors);
    }

    let bytes = state
        .storage
        .get_capture(&capture.s3_key)
        .await
        .map_err(internal_error)?;
    let parser = build_message_parser_for_user(state, user_id)
        .await
        .map_err(internal_error)?;
    let decoded =
        decode_capture(&parser, &capture.file_name, bytes.as_ref()).map_err(internal_error)?;
    cache_decoded_capture(state, capture.id, &decoded)
        .await
        .map_err(internal_error)?;

    state
        .repository
        .list_capture_decode_sectors(capture.id)
        .await
        .map_err(internal_error)
}

async fn cache_decoded_capture(
    state: &AppState,
    capture_id: Uuid,
    decoded: &DecodedCapture,
) -> Result<()> {
    let mut writes = Vec::new();

    for (sector_index, chunk) in decoded
        .messages
        .chunks(state.decode_sector_size)
        .enumerate()
    {
        let payload = StoredDecodedSector {
            messages: chunk.to_vec(),
            signal_formats: decoded.signal_formats.clone(),
        };
        let protocol_counts = protocol_counts_from_messages(chunk);
        let s3_key = state
            .storage
            .put_decoded_sector(capture_id, sector_index, &payload)
            .await?;

        writes.push(CaptureDecodeSectorWrite {
            sector_index: sector_index as i32,
            message_start_index: chunk
                .first()
                .map(|message| message.index as i64)
                .unwrap_or(0),
            message_count: chunk.len() as i32,
            s3_key,
            protocol_names: protocol_counts.keys().cloned().collect(),
            protocol_counts_json: serde_json::to_string(&protocol_counts)?,
            search_text: build_sector_search_text(chunk),
        });
    }

    state
        .repository
        .replace_capture_decode_sectors(capture_id, decoded.messages.len() as i64, &writes)
        .await?;

    Ok(())
}

async fn load_capture_messages_page(
    state: &AppState,
    capture: &DbCapture,
    sectors: &[DbCaptureDecodeSector],
    protocols: &[ProtocolSummaryDto],
    query: &NormalizedCaptureMessagesQuery,
) -> ApiResult<ParsedCaptureMessagesPageDto> {
    let has_advanced_filters = !query.source.is_empty()
        || !query.destination.is_empty()
        || query.expression.is_some()
        || query.replay_elapsed_ms.is_some();

    if query.query.is_none() && query.protocol.is_none() && !has_advanced_filters {
        let end = query.offset.saturating_add(query.limit);
        let mut messages = Vec::new();
        let mut signal_formats = BTreeMap::new();

        for sector in sectors {
            let sector_start = sector.message_start_index as usize;
            let sector_end = sector_start.saturating_add(sector.message_count as usize);
            if sector_end <= query.offset || sector_start >= end {
                continue;
            }

            let stored: StoredDecodedSector = state
                .storage
                .get_json(&sector.s3_key)
                .await
                .map_err(internal_error)?;
            merge_signal_formats(&mut signal_formats, &stored.signal_formats);
            for message in stored.messages {
                if message.index < query.offset {
                    continue;
                }
                if message.index >= end {
                    break;
                }
                messages.push(message);
            }
        }

        return Ok(build_messages_page_from_messages(
            capture,
            protocols,
            &signal_formats,
            &messages,
            query,
            capture.total_message_count as usize,
        ));
    }

    let mut total_matching_messages = 0usize;
    let mut page_messages = Vec::new();
    let mut signal_formats = BTreeMap::new();
    let mut replay_start = None;
    let compiled_expression = if let Some(expression) = &query.expression {
        validate_expression(
            &ExpressionValue::String(expression.clone()),
            &HashMap::new(),
            "",
        )
        .map_err(|error| bad_request_error(error.to_string()))?;

        Some(gen_expression(
            &ExpressionValue::String(expression.clone()),
            &HashMap::new(),
            "",
        ))
    } else {
        None
    };
    let mut filtered_protocol_counts = BTreeMap::<String, usize>::new();

    for sector in sectors {
        let stored: StoredDecodedSector = state
            .storage
            .get_json(&sector.s3_key)
            .await
            .map_err(internal_error)?;
        merge_signal_formats(&mut signal_formats, &stored.signal_formats);

        for message in stored.messages {
            if !message_is_within_replay_window(
                &mut replay_start,
                query.replay_elapsed_ms,
                &message.timestamp,
            ) {
                continue;
            }

            if !message_matches_filters(
                &message,
                &stored.signal_formats,
                query,
                compiled_expression.as_ref(),
            ) {
                continue;
            }

            *filtered_protocol_counts
                .entry(message.protocol.clone())
                .or_insert(0) += 1;

            if total_matching_messages >= query.offset && page_messages.len() < query.limit {
                page_messages.push(message.clone());
            }

            total_matching_messages += 1;
        }
    }

    let filtered_protocols = filtered_protocol_counts
        .into_iter()
        .map(|(name, count)| ProtocolSummaryDto { name, count })
        .collect::<Vec<_>>();

    Ok(build_messages_page_from_messages(
        capture,
        &filtered_protocols,
        &signal_formats,
        &page_messages,
        query,
        total_matching_messages,
    ))
}

async fn load_capture_messages_page_for_query(
    state: &AppState,
    capture: &DbCapture,
    user_id: Uuid,
    query: &NormalizedCaptureMessagesQuery,
) -> ApiResult<ParsedCaptureMessagesPageDto> {
    let sectors = ensure_capture_decode_sectors(state, capture, user_id).await?;
    let protocols = protocol_summaries_from_sector_metadata(&sectors);
    let filtered_sectors = state
        .repository
        .list_capture_decode_sectors_filtered(
            capture.id,
            query.protocol.as_deref(),
            query.query.as_deref(),
        )
        .await
        .map_err(internal_error)?;

    load_capture_messages_page(state, capture, &filtered_sectors, &protocols, query).await
}

fn build_messages_page_from_messages(
    capture: &DbCapture,
    protocols: &[ProtocolSummaryDto],
    signal_formats: &BTreeMap<String, String>,
    messages: &[ParsedMessageDto],
    query: &NormalizedCaptureMessagesQuery,
    total_matching_messages: usize,
) -> ParsedCaptureMessagesPageDto {
    let next_offset = query
        .offset
        .checked_add(messages.len())
        .filter(|next| *next < total_matching_messages);

    ParsedCaptureMessagesPageDto {
        capture_id: capture.id.to_string(),
        file_name: capture.file_name.clone(),
        file_size: capture.file_size,
        ingested_at: capture.uploaded_at.to_rfc3339(),
        total_messages: capture.total_message_count as usize,
        total_matching_messages,
        total_sectors: capture.decoded_sector_count as usize,
        offset: query.offset,
        limit: query.limit,
        next_offset,
        filters: MessagePageFiltersDto {
            query: query.query.clone(),
            protocol: query.protocol.clone(),
            source: query.source.clone(),
            destination: query.destination.clone(),
            expression: query.expression.clone(),
            replay_elapsed_ms: query.replay_elapsed_ms,
        },
        protocols: protocols.to_vec(),
        signal_formats: signal_formats.clone(),
        messages: messages.to_vec(),
    }
}

fn protocol_counts_from_messages(messages: &[ParsedMessageDto]) -> BTreeMap<String, usize> {
    let mut protocol_counts = BTreeMap::<String, usize>::new();
    for message in messages {
        *protocol_counts.entry(message.protocol.clone()).or_insert(0) += 1;
    }
    protocol_counts
}

fn protocol_summaries_from_sector_metadata(
    sectors: &[DbCaptureDecodeSector],
) -> Vec<ProtocolSummaryDto> {
    let mut total = BTreeMap::<String, usize>::new();
    for sector in sectors {
        let counts: BTreeMap<String, usize> =
            serde_json::from_str(&sector.protocol_counts_json).unwrap_or_default();
        for (protocol, count) in counts {
            *total.entry(protocol).or_insert(0) += count;
        }
    }

    total
        .into_iter()
        .map(|(name, count)| ProtocolSummaryDto { name, count })
        .collect()
}

async fn protocol_summaries_from_sector_index(
    state: &AppState,
    capture_id: Uuid,
    fallback_messages: &[ParsedMessageDto],
    sectors: Option<&[DbCaptureDecodeSector]>,
) -> Result<Vec<ProtocolSummaryDto>> {
    let sector_slice;
    let sector_list = if let Some(existing) = sectors {
        existing
    } else {
        sector_slice = state
            .repository
            .list_capture_decode_sectors(capture_id)
            .await?;
        &sector_slice
    };

    if sector_list.is_empty() {
        return Ok(protocol_counts_from_messages(fallback_messages)
            .into_iter()
            .map(|(name, count)| ProtocolSummaryDto { name, count })
            .collect());
    }

    Ok(protocol_summaries_from_sector_metadata(sector_list))
}

fn build_sector_search_text(messages: &[ParsedMessageDto]) -> String {
    let mut tokens = Vec::new();

    for message in messages {
        let flattened_signals = flatten_signal_tree(&message.signal_tree);
        tokens.push(message.id.to_ascii_lowercase());
        tokens.push(message.protocol.to_ascii_lowercase());
        tokens.push(message.raw_hex.to_ascii_lowercase());
        for (key, value) in &flattened_signals {
            tokens.push(key.to_ascii_lowercase());
            match value {
                SignalValueDto::Number(number) => tokens.push(number.to_string()),
                SignalValueDto::Text(text) => tokens.push(text.to_ascii_lowercase()),
                SignalValueDto::Bool(flag) => tokens.push(flag.to_string()),
            }
        }
    }

    tokens.join(" ")
}

fn signal_value_matches(value: &SignalValueDto, query: &str) -> bool {
    match value {
        SignalValueDto::Number(number) => number.to_string().contains(query),
        SignalValueDto::Text(text) => text.to_ascii_lowercase().contains(query),
        SignalValueDto::Bool(flag) => flag.to_string().contains(query),
    }
}

fn format_ipv4(value: f64) -> String {
    let normalized = value.trunc();
    if !normalized.is_finite() || !(0.0..=4_294_967_295.0).contains(&normalized) {
        return value.to_string();
    }

    let uint32 = normalized as u32;
    [
        (uint32 >> 24) & 0xff,
        (uint32 >> 16) & 0xff,
        (uint32 >> 8) & 0xff,
        uint32 & 0xff,
    ]
    .into_iter()
    .map(|part| part.to_string())
    .collect::<Vec<_>>()
    .join(".")
}

fn format_mac(value: f64) -> String {
    let normalized = value.trunc();
    if !normalized.is_finite() || !(0.0..=281_474_976_710_655.0).contains(&normalized) {
        return value.to_string();
    }

    let mac = normalized as u64;
    (0..6)
        .rev()
        .map(|index| format!("{:02x}", (mac >> (index * 8)) & 0xff))
        .collect::<Vec<_>>()
        .join(":")
}

fn format_signal_value_for_filter(
    path: &str,
    value: &SignalValueDto,
    signal_formats: &BTreeMap<String, String>,
) -> String {
    match value {
        SignalValueDto::Bool(flag) => flag.to_string(),
        SignalValueDto::Text(text) => text.clone(),
        SignalValueDto::Number(number) => match signal_formats.get(path).map(String::as_str) {
            Some("ipv4_address") => format_ipv4(*number),
            Some("mac_address") => format_mac(*number),
            Some("boolean") | Some("tf") => {
                if *number == 0.0 {
                    "false".to_string()
                } else {
                    "true".to_string()
                }
            }
            _ => number.to_string(),
        },
    }
}

fn matches_endpoint_filter(
    flattened_signals: &BTreeMap<String, SignalValueDto>,
    signal_formats: &BTreeMap<String, String>,
    preferred_path: &str,
    fallback_path: &str,
    accepted_values: &[String],
) -> bool {
    if accepted_values.is_empty() {
        return true;
    }

    let path = if flattened_signals.contains_key(preferred_path) {
        preferred_path
    } else {
        fallback_path
    };

    flattened_signals
        .get(path)
        .map(|value| format_signal_value_for_filter(path, value, signal_formats))
        .is_some_and(|value| accepted_values.iter().any(|candidate| candidate == &value))
}

fn message_matches_filters(
    message: &ParsedMessageDto,
    signal_formats: &BTreeMap<String, String>,
    query: &NormalizedCaptureMessagesQuery,
    expression: Option<&binary_parser::Expression>,
) -> bool {
    if let Some(protocol) = &query.protocol
        && &message.protocol != protocol
    {
        return false;
    }

    let flattened_signals = flatten_signal_tree(&message.signal_tree);

    if !matches_endpoint_filter(
        &flattened_signals,
        signal_formats,
        "ipv4.src",
        "eth.source",
        &query.source,
    ) {
        return false;
    }

    if !matches_endpoint_filter(
        &flattened_signals,
        signal_formats,
        "ipv4.dst",
        "eth.destination",
        &query.destination,
    ) {
        return false;
    }

    if expression.is_some_and(|expression| {
        !evaluate_message_expression(
            expression,
            &ExpressionFilterMessageDto {
                id: message.id.clone(),
                flattened_signals: flattened_signals.clone(),
            },
        )
    }) {
        return false;
    }

    if let Some(text_query) = &query.query {
        let lower = text_query.to_ascii_lowercase();
        if message.id.to_ascii_lowercase().contains(&lower)
            || message.protocol.to_ascii_lowercase().contains(&lower)
            || message.raw_hex.to_ascii_lowercase().contains(&lower)
            || flattened_signals.iter().any(|(key, value)| {
                key.to_ascii_lowercase().contains(&lower) || signal_value_matches(value, &lower)
            })
        {
            return true;
        }

        return false;
    }

    true
}

// ---------------------------------------------------------------------------
// Devices: persistent registry + live websocket bridge
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
struct DeviceLiveQuery {
    #[serde(rename = "accessToken")]
    access_token: Option<String>,
    /// Optional comma-separated list of `<kind>:<iface>` filters. When set,
    /// only frames matching one of the entries are forwarded to the client.
    #[serde(default)]
    interfaces: Option<String>,
}

/// List the persistent device records visible to the caller, merging in
/// the most recent live status (heartbeat + bus traffic) when the device
/// has been observed since the server started.
async fn list_devices(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Json<Vec<DeviceRecordDto>>> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    let devices = state
        .repository
        .list_devices_for_user(current_user.record.id)
        .await
        .map_err(internal_error)?;
    let live = state.live_source.devices().await;
    let mut live_by_id: std::collections::HashMap<String, _> = live
        .into_iter()
        .map(|snap| (snap.device_id.clone(), snap))
        .collect();

    Ok(Json(
        devices
            .iter()
            .map(|d| map_device_record(d, live_by_id.remove(&d.agent_id)))
            .collect(),
    ))
}

async fn create_device(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(request): Json<CreateDeviceRequestDto>,
) -> ApiResult<impl IntoResponse> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    let agent_id = require_non_empty_text(&request.agent_id, "agentId")?;
    let name = require_non_empty_text(&request.name, "name")?;
    let description = request
        .description
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty());

    let vehicle_id = match request.vehicle_id.as_deref() {
        Some(v) if !v.is_empty() => {
            let id = parse_uuid_value(v, "vehicleId")?;
            ensure_user_can_assign_vehicle(&state, id, current_user.record.id).await?;
            Some(id)
        }
        _ => None,
    };

    if state
        .repository
        .device_agent_id_taken(agent_id)
        .await
        .map_err(internal_error)?
    {
        return Err(bad_request_error(format!(
            "A device with agentId {agent_id:?} is already registered"
        )));
    }

    let device = state
        .repository
        .create_device(
            current_user.record.id,
            agent_id,
            name,
            description,
            vehicle_id,
        )
        .await
        .map_err(internal_error)?;

    Ok((StatusCode::CREATED, Json(map_device_record(&device, None))))
}

async fn get_device(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(device_id): AxumPath<Uuid>,
) -> ApiResult<Json<DeviceRecordDto>> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    let device = state
        .repository
        .get_device(device_id, current_user.record.id)
        .await
        .map_err(internal_error)?
        .ok_or_else(|| not_found_error("Device was not found"))?;
    let live = state
        .live_source
        .devices()
        .await
        .into_iter()
        .find(|s| s.device_id == device.agent_id);
    Ok(Json(map_device_record(&device, live)))
}

async fn update_device(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(device_id): AxumPath<Uuid>,
    Json(request): Json<UpdateDeviceRequestDto>,
) -> ApiResult<Json<DeviceRecordDto>> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    let name = require_non_empty_text(&request.name, "name")?;
    let description: Option<&str> = request
        .description
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty());
    let updated = state
        .repository
        .update_device(
            device_id,
            current_user.record.id,
            Some(name),
            Some(description),
            None,
        )
        .await
        .map_err(internal_error)?
        .ok_or_else(|| not_found_error("Device was not found"))?;
    Ok(Json(map_device_record(&updated, None)))
}

async fn delete_device(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(device_id): AxumPath<Uuid>,
) -> ApiResult<StatusCode> {
    let current_user = require_authenticated_user(&headers, &state).await?;
    let deleted = state
        .repository
        .delete_device(device_id, current_user.record.id)
        .await
        .map_err(internal_error)?;
    if !deleted {
        return Err(not_found_error("Device was not found"));
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Assign the device to a vehicle, or pass `vehicleId: null` to remove the
/// assignment. The caller must have write access on the target vehicle.
async fn assign_device_vehicle(
    State(state): State<AppState>,
    headers: HeaderMap,
    AxumPath(device_id): AxumPath<Uuid>,
    Json(request): Json<AssignDeviceVehicleRequestDto>,
) -> ApiResult<Json<DeviceRecordDto>> {
    let current_user = require_authenticated_user(&headers, &state).await?;

    let vehicle_id = match request.vehicle_id.as_deref() {
        Some(v) if !v.is_empty() => {
            let id = parse_uuid_value(v, "vehicleId")?;
            ensure_user_can_assign_vehicle(&state, id, current_user.record.id).await?;
            Some(id)
        }
        _ => None,
    };

    let updated = state
        .repository
        .update_device(
            device_id,
            current_user.record.id,
            None,
            None,
            Some(vehicle_id),
        )
        .await
        .map_err(internal_error)?
        .ok_or_else(|| not_found_error("Device was not found"))?;
    Ok(Json(map_device_record(&updated, None)))
}

async fn ensure_user_can_assign_vehicle(
    state: &AppState,
    vehicle_id: Uuid,
    user_id: Uuid,
) -> ApiResult<()> {
    let can = state
        .repository
        .user_can_write_vehicle(vehicle_id, user_id)
        .await
        .map_err(internal_error)?;
    if !can {
        return Err(forbidden_error(
            "You do not have permission to assign devices to this vehicle",
        ));
    }
    Ok(())
}

fn map_device_record(
    device: &DbDevice,
    live: Option<live_source::LiveDeviceSnapshot>,
) -> DeviceRecordDto {
    DeviceRecordDto {
        id: device.id.to_string(),
        agent_id: device.agent_id.clone(),
        name: device.name.clone(),
        description: device.description.clone(),
        vehicle_id: device.vehicle_id.map(|v| v.to_string()),
        vehicle_name: device.vehicle_name.clone(),
        fleet_id: device.fleet_id.map(|f| f.to_string()),
        fleet_name: device.fleet_name.clone(),
        created_at: device.created_at.to_rfc3339(),
        updated_at: device.updated_at.to_rfc3339(),
        live: live.map(|snap| DeviceLiveStateDto {
            last_seen: snap.last_seen.to_rfc3339(),
            agent_version: snap.agent_version,
            interfaces: snap
                .interfaces
                .into_iter()
                .map(|iface| DeviceLiveInterfaceDto {
                    kind: iface.kind,
                    iface: iface.iface,
                    network: iface.network,
                    last_seen: iface.last_seen.to_rfc3339(),
                    frame_count: iface.frame_count,
                })
                .collect(),
        }),
    }
}

async fn device_live_socket(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<DeviceLiveQuery>,
    AxumPath(device_id): AxumPath<Uuid>,
) -> ApiResult<Response> {
    let current_user =
        require_authenticated_user_with_token(&headers, &state, query.access_token.as_deref())
            .await?;

    let device = state
        .repository
        .get_device(device_id, current_user.record.id)
        .await
        .map_err(internal_error)?
        .ok_or_else(|| not_found_error("Device was not found"))?;

    let receiver = state
        .live_source
        .subscribe_device(&device.agent_id)
        .await
        .map_err(|err| not_found_error(err.to_string()))?;

    let filters: Option<Vec<(String, String)>> = query.interfaces.as_ref().map(|raw| {
        raw.split(',')
            .filter_map(|item| {
                let item = item.trim();
                if item.is_empty() {
                    return None;
                }
                let (kind, iface) = item.split_once(':')?;
                Some((kind.to_string(), iface.to_string()))
            })
            .collect()
    });

    Ok(ws.on_upgrade(move |socket| handle_device_live_socket(socket, receiver, filters)))
}

async fn handle_device_live_socket(
    mut socket: WebSocket,
    mut receiver: tokio::sync::broadcast::Receiver<live_source::LiveFrame>,
    filters: Option<Vec<(String, String)>>,
) {
    loop {
        tokio::select! {
            recv = receiver.recv() => {
                match recv {
                    Ok(frame) => {
                        if let Some(filters) = filters.as_ref()
                            && !filters
                                .iter()
                                .any(|(k, i)| k == &frame.kind && i == &frame.iface)
                        {
                            continue;
                        }
                        let payload = match serde_json::to_string(&frame) {
                            Ok(p) => p,
                            Err(err) => {
                                log::warn!("device live: serialize frame failed: {err}");
                                continue;
                            }
                        };
                        if socket.send(Message::Text(payload)).await.is_err() {
                            return;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                        log::warn!("device live: subscriber lagged by {n} frames");
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => return,
                }
            }
            inbound = socket.recv() => {
                match inbound {
                    Some(Ok(Message::Close(_))) | None => return,
                    Some(Ok(Message::Ping(p))) => {
                        if socket.send(Message::Pong(p)).await.is_err() {
                            return;
                        }
                    }
                    Some(Ok(_)) => {}
                    Some(Err(err)) => {
                        log::warn!("device live: socket error: {err}");
                        return;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use binary_parser::{Buffer, Tag};
    use chrono::{DateTime, Utc};
    use std::{collections::BTreeMap, env, fs, path::PathBuf};

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../..")
            .canonicalize()
            .expect("repo root")
    }

    #[test]
    fn dhcp_capture_decodes_udp_ports_and_protocol() {
        let repo_root = repo_root();
        let data_root = repo_root.join("data/andf-files");
        let capture_path = repo_root.join("data/pcap/dhcp.pcap");
        let empty_archive = std::env::temp_dir().join("netalizer-empty-archive");

        fs::create_dir_all(&empty_archive).expect("creates empty archive dir");

        unsafe {
            env::set_var("NETALIZER_FILE_ARCHIVE_LOCATION", &empty_archive);
        }

        let mut parser = MessageParser::new().expect("parser loads protocol files");
        load_protocol_dir(&data_root, &mut parser).expect("loads checked-in protocol files");
        let capture = fs::read(capture_path).expect("reads dhcp capture");
        let frames = parse_capture_frames(&capture).expect("extracts captured frames");
        let buffer = Arc::new(Buffer::new(Arc::new(frames[0].frame.clone())));
        let parsed = parser
            .parse_buffer(buffer)
            .expect("parses first dhcp frame");
        let parsed = parsed.read().expect("reads parsed state");
        let udp_src = parsed
            .get_variable_instance(&Tag::get_tag("udp.srcport"))
            .expect("udp.srcport instance");
        let udp_dst = parsed
            .get_variable_instance(&Tag::get_tag("udp.dstport"))
            .expect("udp.dstport instance");
        let ipv4_ttl = parsed
            .get_variable_instance(&Tag::get_tag("ipv4.ttl"))
            .expect("ipv4.ttl instance");
        let ipv4_proto = parsed
            .get_variable_instance(&Tag::get_tag("ipv4.proto"))
            .expect("ipv4.proto instance");
        let ipv4_dst = parsed
            .get_variable_instance(&Tag::get_tag("ipv4.dst"))
            .expect("ipv4.dst instance");
        let decoded = decode_capture(&parser, "dhcp.pcap", &capture).expect("decodes dhcp capture");
        let flattened = flatten_signal_tree(&decoded.messages[0].signal_tree);
        let udp_srcport = flattened.get("udp.srcport");
        let udp_dstport = flattened.get("udp.dstport");

        assert_eq!(decoded.messages.len(), 4);
        assert!(
            matches!(
                udp_srcport,
                Some(SignalValueDto::Number(value)) if (*value - 68.0).abs() < f64::EPSILON
            ),
            "unexpected udp.srcport: {udp_srcport:?}, bits={}..{}, raw={:?}; ipv4.ttl={}..{} raw={:?}; ipv4.proto={}..{} raw={:?}; ipv4.dst={}..{} raw={:?}",
            udp_src.get_start(),
            udp_src.get_end(),
            udp_src.get_raw_value(),
            ipv4_ttl.get_start(),
            ipv4_ttl.get_end(),
            ipv4_ttl.get_raw_value(),
            ipv4_proto.get_start(),
            ipv4_proto.get_end(),
            ipv4_proto.get_raw_value(),
            ipv4_dst.get_start(),
            ipv4_dst.get_end(),
            ipv4_dst.get_raw_value()
        );
        assert!(
            matches!(
                udp_dstport,
                Some(SignalValueDto::Number(value)) if (*value - 67.0).abs() < f64::EPSILON
            ),
            "unexpected udp.dstport: {udp_dstport:?}, bits={}..{}, raw={:?}",
            udp_dst.get_start(),
            udp_dst.get_end(),
            udp_dst.get_raw_value()
        );
        assert!(
            flattened
                .keys()
                .any(|key| key == "dhcp" || key.starts_with("dhcp."))
        );
        assert_eq!(
            decoded.messages[0].protocol, "DHCP",
            "missing DHCP classification with udp.srcport={udp_srcport:?} udp.dstport={udp_dstport:?}"
        );
    }

    /// Decodes a hand-crafted frame.yml-wrapped DHCPDISCOVER and verifies that
    /// the ANDF DHCP definition picks up the well-known fixed fields
    /// (op/htype/hlen/cookie) and the surrounding UDP/IPv4 framing classifies
    /// as DHCP.
    ///
    /// NOTE: As of this writing, this test fails at the `udp.srcport`
    /// assertion — the same regression that breaks the sibling
    /// `dhcp_capture_decodes_udp_ports_and_protocol` test. The IPv4 layer
    /// decodes correctly (`ipv4.proto == 17`) but the UDP hook never fires,
    /// so DHCP isn't reached. The test is kept as a regression marker for
    /// when the cross-protocol UDP hook is fixed.
    #[test]
    fn dhcp_andf_decodes_handcrafted_discover_frame() {
        // 19-byte frame.yml prefix:
        //   version=1, ts_secs(8), ts_ns(8), type=3 (Ethernet), network=0
        // followed by the captured Ethernet frame (DHCPDISCOVER from
        // 00:0b:82:01:fc:42, src udp port 68, dst udp port 67).
        #[rustfmt::skip]
        let bytes: Vec<u8> = vec![
            // ---- frame.yml header (19 bytes) ----
            0x01,
            0x00, 0x00, 0x00, 0x00, 0x41, 0xb3, 0x5e, 0x88,
            0x00, 0x00, 0x00, 0x00, 0x12, 0xeb, 0xf2, 0xc8,
            0x03, 0x00,
            // ---- Ethernet ----
            0xff, 0xff, 0xff, 0xff, 0xff, 0xff,             // dst (broadcast)
            0x00, 0x0b, 0x82, 0x01, 0xfc, 0x42,             // src
            0x08, 0x00,                                     // ethertype IPv4
            // ---- IPv4 ----
            0x45, 0x00, 0x01, 0x2c, 0xa8, 0x36, 0x00, 0x00,
            0xfa, 0x11, 0x17, 0x8b,                         // ttl=250 proto=17 (UDP)
            0x00, 0x00, 0x00, 0x00,                         // src 0.0.0.0
            0xff, 0xff, 0xff, 0xff,                         // dst 255.255.255.255
            // ---- UDP ----
            0x00, 0x44, 0x00, 0x43, 0x01, 0x18, 0x59, 0x1f, // srcport=68 dstport=67 len=280
            // ---- DHCP fixed header ----
            0x01,                                           // op=BootRequest
            0x01,                                           // htype=Ethernet
            0x06,                                           // hlen=6
            0x00,                                           // hops
            0x3d, 0x1d, 0x00, 0x00,                         // xid
            0x00, 0x00,                                     // secs
            0x00, 0x00,                                     // bootp flags
            0x00, 0x00, 0x00, 0x00,                         // ciaddr
            0x00, 0x00, 0x00, 0x00,                         // yiaddr
            0x00, 0x00, 0x00, 0x00,                         // siaddr
            0x00, 0x00, 0x00, 0x00,                         // giaddr
            // chaddr (16 bytes)
            0x00, 0x0b, 0x82, 0x01, 0xfc, 0x42,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            // sname (64 bytes of zeros)
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            // file (128 bytes of zeros)
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
            // magic cookie 0x63825363
            0x63, 0x82, 0x53, 0x63,
            // options
            0x35, 0x01, 0x01,                               // opt 53: DHCP Message Type = DISCOVER
            0x3d, 0x07, 0x01, 0x00, 0x0b, 0x82, 0x01, 0xfc, 0x42, // opt 61: client identifier
            0x32, 0x04, 0x00, 0x00, 0x00, 0x00,             // opt 50: requested IP
            0x37, 0x04, 0x01, 0x03, 0x06, 0x2a,             // opt 55: param request list
            0xff,                                           // opt 255: end
        ];

        let repo_root = repo_root();
        let data_root = repo_root.join("data/andf-files");
        let empty_archive = std::env::temp_dir().join("netalizer-empty-archive-dhcp-handcrafted");
        fs::create_dir_all(&empty_archive).expect("creates empty archive dir");
        unsafe {
            env::set_var("NETALIZER_FILE_ARCHIVE_LOCATION", &empty_archive);
        }

        let mut parser = MessageParser::new().expect("parser loads protocol files");
        load_protocol_dir(&data_root, &mut parser).expect("loads checked-in protocol files");

        let buffer = Arc::new(Buffer::new(Arc::new(bytes)));
        let parsed = parser
            .parse_buffer(buffer)
            .expect("parses handcrafted DHCP frame");
        let parsed = parsed.read().expect("reads parsed state");

        let raw = |tag: &str| -> f64 {
            let inst = parsed
                .get_variable_instance(&Tag::get_tag(tag))
                .unwrap_or_else(|| panic!("missing variable instance for {tag}"));
            let value = inst
                .get_raw_value()
                .unwrap_or_else(|| panic!("missing raw value for {tag}"));
            number_to_f64(&value).unwrap_or_else(|| panic!("non-numeric raw value for {tag}"))
        };

        // Frame-level classification
        assert_eq!(raw("frame.type"), 3.0, "frame.type should be Ethernet(3)");

        // IPv4 / UDP framing
        assert_eq!(raw("ipv4.proto"), 17.0, "ipv4.proto should be UDP");
        assert_eq!(raw("udp.srcport"), 68.0, "udp.srcport should be 68");
        assert_eq!(raw("udp.dstport"), 67.0, "udp.dstport should be 67");

        // DHCP fixed-header fields
        assert_eq!(raw("dhcp.op"), 1.0, "dhcp.op should be BootRequest");
        assert_eq!(raw("dhcp.htype"), 1.0, "dhcp.htype should be Ethernet");
        assert_eq!(raw("dhcp.hlen"), 6.0, "dhcp.hlen should be 6");
        assert_eq!(
            raw("dhcp.xid"),
            0x3d_1d_00_00_u32 as f64,
            "dhcp.xid mismatch"
        );
        assert_eq!(
            raw("dhcp.cookie"),
            0x63_82_53_63_u32 as f64,
            "dhcp.cookie should be the BOOTP magic cookie"
        );
    }

    fn sample_message() -> ParsedMessageDto {
        ParsedMessageDto {
            id: "msg-1".to_string(),
            index: 0,
            timestamp: "2026-03-23T09:14:52.123456789+00:00".to_string(),
            protocol: "UDP".to_string(),
            size_bytes: 98,
            raw_hex: "01 02 03 04".to_string(),
            signal_tree: vec![
                SignalNodeDto {
                    name: "eth".to_string(),
                    path: "eth".to_string(),
                    value: None,
                    children: vec![
                        SignalNodeDto {
                            name: "source".to_string(),
                            path: "eth.source".to_string(),
                            value: Some(SignalValueDto::Number(2_199_023_255_056.0)),
                            children: vec![],
                        },
                        SignalNodeDto {
                            name: "destination".to_string(),
                            path: "eth.destination".to_string(),
                            value: Some(SignalValueDto::Number(281_474_976_710_655.0)),
                            children: vec![],
                        },
                    ],
                },
                SignalNodeDto {
                    name: "ipv4".to_string(),
                    path: "ipv4".to_string(),
                    value: None,
                    children: vec![
                        SignalNodeDto {
                            name: "src".to_string(),
                            path: "ipv4.src".to_string(),
                            value: Some(SignalValueDto::Number(3_232_235_777.0)),
                            children: vec![],
                        },
                        SignalNodeDto {
                            name: "dst".to_string(),
                            path: "ipv4.dst".to_string(),
                            value: Some(SignalValueDto::Number(168_429_066.0)),
                            children: vec![],
                        },
                    ],
                },
                SignalNodeDto {
                    name: "udp".to_string(),
                    path: "udp".to_string(),
                    value: None,
                    children: vec![SignalNodeDto {
                        name: "dstport".to_string(),
                        path: "udp.dstport".to_string(),
                        value: Some(SignalValueDto::Number(67.0)),
                        children: vec![],
                    }],
                },
            ],
        }
    }

    fn sample_signal_formats() -> BTreeMap<String, String> {
        BTreeMap::from([
            ("eth.source".to_string(), "mac_address".to_string()),
            ("eth.destination".to_string(), "mac_address".to_string()),
            ("ipv4.src".to_string(), "ipv4_address".to_string()),
            ("ipv4.dst".to_string(), "ipv4_address".to_string()),
        ])
    }

    fn sample_query() -> NormalizedCaptureMessagesQuery {
        NormalizedCaptureMessagesQuery {
            offset: 0,
            limit: 100,
            query: None,
            protocol: None,
            source: Vec::new(),
            destination: Vec::new(),
            expression: None,
            replay_elapsed_ms: None,
        }
    }

    fn sample_database(name: &str, uploaded_at: &str, platform_id: Uuid) -> DbProtocolDatabase {
        DbProtocolDatabase {
            id: Uuid::new_v4(),
            owner_subject: "user-1".to_string(),
            owner_display_name: Some("User One".to_string()),
            name: name.to_string(),
            file_name: format!("{name}.dbc"),
            content_type: Some("text/plain".to_string()),
            file_size: 128,
            checksum_sha256: format!("checksum-{name}"),
            s3_key: format!("protocols/{name}"),
            file_kind: "dbc".to_string(),
            platform_id,
            platform_name: None,
            platform_version_id: Uuid::new_v4(),
            platform_version_number: 1,
            platform_version_label: None,
            uploaded_at: DateTime::parse_from_rfc3339(uploaded_at)
                .expect("valid timestamp")
                .with_timezone(&Utc),
        }
    }

    #[test]
    fn effective_protocol_selection_filters_by_platform_and_orders_by_upload_time() {
        let vehicle_id = Uuid::new_v4();
        let platform_id = Uuid::new_v4();
        let other_platform_id = Uuid::new_v4();

        let selected = select_effective_protocol_databases(
            vec![
                sample_database("later", "2026-05-01T10:05:00Z", platform_id),
                sample_database("earlier", "2026-05-01T10:01:00Z", platform_id),
                sample_database("other-platform", "2026-05-01T10:00:00Z", other_platform_id),
            ],
            VehicleScopeContext {
                vehicle_id: Some(vehicle_id),
                platform_id: Some(platform_id),
            },
        );

        let ordered_names = selected
            .iter()
            .map(|database| database.name.as_str())
            .collect::<Vec<_>>();

        assert_eq!(ordered_names, vec!["earlier", "later"]);
    }

    #[test]
    fn message_filters_match_formatted_source_ip() {
        let message = sample_message();
        let signal_formats = sample_signal_formats();
        let query = NormalizedCaptureMessagesQuery {
            source: vec!["192.168.1.1".to_string()],
            ..sample_query()
        };

        assert!(message_matches_filters(
            &message,
            &signal_formats,
            &query,
            None
        ));
    }

    #[test]
    fn message_filters_match_formatted_destination_mac_fallback() {
        let mut message = sample_message();
        message.signal_tree[1].children.clear();
        let signal_formats = sample_signal_formats();
        let query = NormalizedCaptureMessagesQuery {
            destination: vec!["ff:ff:ff:ff:ff:ff".to_string()],
            ..sample_query()
        };

        assert!(message_matches_filters(
            &message,
            &signal_formats,
            &query,
            None
        ));
    }

    #[test]
    fn message_filters_match_expression_server_side() {
        let message = sample_message();
        let signal_formats = sample_signal_formats();
        let query = NormalizedCaptureMessagesQuery {
            expression: Some("udp.dstport == 67 && ipv4.src == 3232235777".to_string()),
            ..sample_query()
        };
        let expression = gen_expression(
            &ExpressionValue::String(query.expression.clone().expect("expression")),
            &HashMap::new(),
            "",
        );

        assert!(message_matches_filters(
            &message,
            &signal_formats,
            &query,
            Some(&expression),
        ));
    }
}

fn map_group(group: DbGroupMembership, members: Vec<DbGroupMember>) -> ApiResult<GroupDto> {
    let membership_role = GroupRoleDto::from_db_value(&group.membership_role)
        .ok_or_else(|| internal_error("Unexpected group role in database"))?;

    let members = members
        .into_iter()
        .map(|member| {
            let role = GroupRoleDto::from_db_value(&member.role)
                .ok_or_else(|| internal_error("Unexpected group member role in database"))?;
            Ok(GroupMemberDto {
                subject: member.subject,
                email: member.email,
                preferred_username: member.preferred_username,
                display_name: member.display_name,
                role,
            })
        })
        .collect::<ApiResult<Vec<_>>>()?;

    Ok(GroupDto {
        id: group.id.to_string(),
        name: group.name,
        slug: group.slug,
        description: group.description,
        membership_role,
        members,
        created_at: group.created_at.to_rfc3339(),
    })
}

fn map_team(team: DbGroupMembership, members: Vec<DbGroupMember>) -> ApiResult<TeamDto> {
    let membership_role = GroupRoleDto::from_db_value(&team.membership_role)
        .ok_or_else(|| internal_error("Unexpected team role in database"))?;

    let members = members
        .into_iter()
        .map(|member| {
            let role = GroupRoleDto::from_db_value(&member.role)
                .ok_or_else(|| internal_error("Unexpected team member role in database"))?;
            Ok(TeamMemberDto {
                subject: member.subject,
                email: member.email,
                preferred_username: member.preferred_username,
                display_name: member.display_name,
                role,
            })
        })
        .collect::<ApiResult<Vec<_>>>()?;

    Ok(TeamDto {
        id: team.id.to_string(),
        name: team.name,
        slug: team.slug,
        description: team.description,
        membership_role,
        members,
        created_at: team.created_at.to_rfc3339(),
    })
}

fn map_scoped_team_access(record: DbScopedTeamAccess) -> ApiResult<ScopedTeamAccessDto> {
    Ok(ScopedTeamAccessDto {
        id: record.id.to_string(),
        name: record.name,
        slug: record.slug,
        description: record.description,
        permissions: AccessPolicyDto {
            can_view: record.can_view,
            can_create: record.can_create,
            can_edit: record.can_edit,
            can_delete: record.can_delete,
        }
        .normalized(),
        granted_at: record.granted_at.to_rfc3339(),
    })
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn slugify(value: &str) -> String {
    let mut slug = value
        .chars()
        .map(|char| match char {
            'a'..='z' | '0'..='9' => char,
            'A'..='Z' => char.to_ascii_lowercase(),
            _ => '-',
        })
        .collect::<String>();

    while slug.contains("--") {
        slug = slug.replace("--", "-");
    }

    let slug = slug.trim_matches('-').to_string();
    if slug.is_empty() {
        format!("group-{}", Uuid::new_v4().simple())
    } else {
        slug
    }
}

fn bad_request_error(message: impl Into<String>) -> (StatusCode, Json<ErrorResponseDto>) {
    (
        StatusCode::BAD_REQUEST,
        Json(ErrorResponseDto {
            error: message.into(),
        }),
    )
}

fn unauthorized_error(message: impl std::fmt::Display) -> (StatusCode, Json<ErrorResponseDto>) {
    (
        StatusCode::UNAUTHORIZED,
        Json(ErrorResponseDto {
            error: message.to_string(),
        }),
    )
}

fn forbidden_error(message: impl Into<String>) -> (StatusCode, Json<ErrorResponseDto>) {
    (
        StatusCode::FORBIDDEN,
        Json(ErrorResponseDto {
            error: message.into(),
        }),
    )
}

fn not_found_error(message: impl Into<String>) -> (StatusCode, Json<ErrorResponseDto>) {
    (
        StatusCode::NOT_FOUND,
        Json(ErrorResponseDto {
            error: message.into(),
        }),
    )
}

fn internal_error(error: impl std::fmt::Display) -> (StatusCode, Json<ErrorResponseDto>) {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(ErrorResponseDto {
            error: error.to_string(),
        }),
    )
}
