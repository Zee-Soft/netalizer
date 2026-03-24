mod response;
mod source;

use std::{
    collections::BTreeMap,
    collections::HashMap,
    env,
    path::{Path, PathBuf},
    sync::Arc,
};

use anyhow::{Context, Result};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Multipart, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
};
use binary_parser::{Buffer, ProcessedState};
use chrono::Utc;
use indexmap::IndexMap;
use message_parser::MessageParser;
use protocol_to_hook::{ExpressionValue, gen_expression};
use response::{
    ErrorResponseDto, EvaluateExpressionRequestDto, EvaluateExpressionResponseDto,
    ExpressionFilterMessageDto, HealthResponseDto, ParseCaptureRequestDto, ParsedCaptureDto,
    ParsedMessageDto, ProtocolSummaryDto, SignalNodeDto, SignalValueDto,
};
use source::parse_pcap_frames;
use tower_http::cors::CorsLayer;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

#[derive(Clone)]
struct AppState {
    parser: Arc<MessageParser>,
}

#[derive(OpenApi)]
#[openapi(
    paths(health, parse_capture, evaluate_expression),
    components(schemas(
        HealthResponseDto,
        ErrorResponseDto,
        ParseCaptureRequestDto,
        ParsedCaptureDto,
        ParsedMessageDto,
        ProtocolSummaryDto,
        SignalNodeDto,
        SignalValueDto,
        ExpressionFilterMessageDto,
        EvaluateExpressionRequestDto,
        EvaluateExpressionResponseDto
    )),
    tags(
        (name = "netalizer_server", description = "Capture parsing API backed by the Rust parser stack")
    )
)]
struct ApiDoc;

#[tokio::main]
async fn main() -> Result<()> {
    env_logger::init();

    let parser = Arc::new(build_message_parser()?);
    let state = AppState { parser };

    let app = Router::new()
        .route("/health", get(health))
        .route("/parse-capture", post(parse_capture))
        .route("/evaluate-expression", post(evaluate_expression))
        .merge(SwaggerUi::new("/docs").url("/openapi.json", ApiDoc::openapi()))
        .layer(DefaultBodyLimit::max(1024 * 1024 * 1024))
        .layer(CorsLayer::permissive())
        .with_state(state);

    let bind = env::var("NETALIZER_SERVER_BIND").unwrap_or_else(|_| "0.0.0.0:9002".to_string());
    let listener = tokio::net::TcpListener::bind(&bind)
        .await
        .with_context(|| format!("Failed to bind to {bind}"))?;

    log::info!("netalizer_server listening on http://{bind}");
    axum::serve(listener, app).await?;
    Ok(())
}

#[utoipa::path(
    get,
    path = "/health",
    tag = "netalizer_server",
    responses(
        (status = 200, description = "Server health status", body = HealthResponseDto)
    )
)]
async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!(HealthResponseDto {
        ok: true,
        service: "netalizer_server".to_string(),
    }))
}

#[utoipa::path(
    post,
    path = "/parse-capture",
    tag = "netalizer_server",
    request_body(
        content = ParseCaptureRequestDto,
        content_type = "multipart/form-data",
        description = "Upload a PCAP/PCAPNG capture file"
    ),
    responses(
        (status = 200, description = "Parsed capture response", body = ParsedCaptureDto),
        (status = 400, description = "Missing or invalid upload", body = ErrorResponseDto),
        (status = 500, description = "Parser or server error", body = ErrorResponseDto)
    )
)]
async fn parse_capture(
    State(state): State<AppState>,
    mut multipart: Multipart,
) -> Result<impl IntoResponse, (StatusCode, Json<ErrorResponseDto>)> {
    let mut file_name: Option<String> = None;
    let mut file_bytes: Option<Vec<u8>> = None;

    while let Some(field) = multipart.next_field().await.map_err(internal_error)? {
        if field.name() == Some("file") {
            file_name = field.file_name().map(|name| name.to_string());
            file_bytes = Some(field.bytes().await.map_err(internal_error)?.to_vec());
            break;
        }
    }

    let file_name = file_name.unwrap_or_else(|| "capture.pcap".to_string());
    let file_bytes = file_bytes.ok_or_else(|| {
        (
            StatusCode::BAD_REQUEST,
            Json(ErrorResponseDto {
                error: "multipart field `file` is required".to_string(),
            }),
        )
    })?;

    let capture =
        build_capture_response(&state.parser, &file_name, &file_bytes).map_err(internal_error)?;
    Ok((StatusCode::OK, Json(capture)))
}

#[utoipa::path(
    post,
    path = "/evaluate-expression",
    tag = "netalizer_server",
    request_body = EvaluateExpressionRequestDto,
    responses(
        (status = 200, description = "Expression evaluated against provided messages", body = EvaluateExpressionResponseDto),
        (status = 400, description = "Invalid expression request", body = ErrorResponseDto)
    )
)]
async fn evaluate_expression(
    Json(request): Json<EvaluateExpressionRequestDto>,
) -> Result<impl IntoResponse, (StatusCode, Json<ErrorResponseDto>)> {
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

fn build_message_parser() -> Result<MessageParser> {
    let mut parser = MessageParser::new().context("Failed to initialize MessageParser")?;
    let protocol_root = protocol_root();
    load_protocol_dir(&protocol_root, &mut parser)?;
    Ok(parser)
}

fn evaluate_message_expression(
    expression: &binary_parser::Expression,
    message: &ExpressionFilterMessageDto,
) -> bool {
    expression
        .solve(
            |tag, _var_type| {
                message
                    .flattened_signals
                    .get(tag.get_name())
                    .and_then(signal_value_to_number)
            },
            |_| None,
        )
        .is_some_and(|value| value != 0.0)
}

fn signal_value_to_number(value: &SignalValueDto) -> Option<f64> {
    match value {
        SignalValueDto::Number(number) => Some(*number),
        SignalValueDto::Bool(flag) => Some(if *flag { 1.0 } else { 0.0 }),
        SignalValueDto::Text(text) => text.parse::<f64>().ok(),
    }
}

fn protocol_root() -> PathBuf {
    if let Ok(root) = env::var("NETALIZER_PROTOCOL_ROOT") {
        return PathBuf::from(root);
    }

    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("data")
        .join("andf-files")
}

fn load_protocol_dir(dir: &Path, parser: &mut MessageParser) -> Result<()> {
    for entry in std::fs::read_dir(dir)
        .with_context(|| format!("Failed to read protocol dir {}", dir.display()))?
    {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            load_protocol_dir(&path, parser)?;
            continue;
        }

        let Some(ext) = path.extension().and_then(|ext| ext.to_str()) else {
            continue;
        };

        if matches!(ext, "yml" | "dbc" | "vsdb") {
            if let Err(error) = parser.load_file(path.clone()) {
                log::warn!("Skipping protocol file {}: {error:#}", path.display());
            }
        }
    }

    Ok(())
}

fn build_capture_response(
    parser: &MessageParser,
    file_name: &str,
    file_bytes: &[u8],
) -> Result<ParsedCaptureDto> {
    let captured_frames = parse_pcap_frames(file_bytes)?;
    let messages = captured_frames
        .into_iter()
        .enumerate()
        .filter_map(|(index, captured)| {
            let buffer = Arc::new(Buffer::new(Arc::new(captured.frame.clone())));
            let result = parser.parse_buffer(buffer)?;
            let state = result.read().ok()?;
            Some(build_message_response(
                index,
                &captured.timestamp,
                captured.frame,
                &*state,
            ))
        })
        .collect::<Vec<_>>();

    let mut protocol_counts = BTreeMap::<String, usize>::new();
    for message in &messages {
        *protocol_counts.entry(message.protocol.clone()).or_insert(0) += 1;
    }

    let protocols = protocol_counts
        .into_iter()
        .map(|(name, count)| ProtocolSummaryDto { name, count })
        .collect::<Vec<_>>();

    Ok(ParsedCaptureDto {
        id: format!("{}-{}", file_name, file_bytes.len()),
        file_name: file_name.to_string(),
        file_size: file_bytes.len(),
        ingested_at: Utc::now().to_rfc3339(),
        messages,
        protocols,
    })
}

fn build_message_response(
    index: usize,
    timestamp: &str,
    frame: Vec<u8>,
    state: &dyn ProcessedState,
) -> ParsedMessageDto {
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

        if let Some(fmt) = variable.get_format() {
            signal_formats.insert(tag_name.to_string(), fmt.to_string());
        }

        if let Some(value) = inst.get_value() {
            ordered_signals.insert(tag_name.to_string(), SignalValueDto::Number(value));
        }
    }

    signal_formats = expand_signal_formats(&ordered_signals, &signal_formats);

    let signal_tree = build_signal_tree(&ordered_signals, &signal_formats);
    let protocol = infer_protocol(ordered_signals.keys().map(|key| key.as_str()));
    let flattened_signals: BTreeMap<String, SignalValueDto> = ordered_signals.into_iter().collect();
    let signal_count = flattened_signals.len();

    ParsedMessageDto {
        id: format!("msg-{index}"),
        index,
        timestamp: timestamp.to_string(),
        protocol: protocol.clone(),
        summary: format!("{protocol} · {signal_count} signals"),
        size_bytes: frame.len(),
        raw_hex: frame
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<Vec<_>>()
            .join(" "),
        flattened_signals,
        signal_formats,
        signal_tree,
    }
}

fn is_visible_tag(tag: &str) -> bool {
    !tag.starts_with("parser.")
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
    format: Option<String>,
    children: IndexMap<String, SignalTreeBuilder>,
}

fn build_signal_tree(
    flattened: &IndexMap<String, SignalValueDto>,
    formats: &BTreeMap<String, String>,
) -> Vec<SignalNodeDto> {
    let mut root = IndexMap::<String, SignalTreeBuilder>::new();

    for (path, value) in flattened {
        let mut current = &mut root;
        let parts = path.split('.').collect::<Vec<_>>();

        for (index, part) in parts.iter().enumerate() {
            let node = current.entry((*part).to_string()).or_default();
            if index == parts.len() - 1 {
                node.value = Some(value.clone());
                node.format = resolve_signal_format(formats, path);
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
        id: path.clone(),
        name,
        path,
        value: builder.value,
        format: builder.format,
        children,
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

fn internal_error(error: impl std::fmt::Display) -> (StatusCode, Json<ErrorResponseDto>) {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(ErrorResponseDto {
            error: error.to_string(),
        }),
    )
}
