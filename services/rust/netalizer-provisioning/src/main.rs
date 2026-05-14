//! netalizer-provisioning
//!
//! Tiny stateless HTTP service that hands out the next sequential Netalizer
//! Device serial number plus a fresh Wi-Fi AP password. The flash script
//! (`flash-pi-headless.sh`) calls this so operators do not invent serials
//! or AP passwords by hand.
//!
//! Endpoints:
//!
//!   GET  /healthz                              -> "ok"
//!   GET  /provisioning/peek                    -> next serial WITHOUT incrementing
//!   POST /provisioning/next                    -> issue a serial immediately
//!                                                 (counter ++, ledger += issued)
//!
//!   POST /provisioning/reserve                 -> hold the next serial for a TTL.
//!                                                 Returns reservationToken which the
//!                                                 caller must present to commit/release.
//!   POST /provisioning/reservations/:s/commit  -> mark a reservation as flashed
//!   POST /provisioning/reservations/:s/release -> abandon a reservation
//!   GET  /provisioning/reservations            -> list active reservations
//!
//!   GET  /provisioning/devices                 -> JSON array of every ledger event
//!                                                 (optional ?serial= / ?action= / ?limit=)
//!
//! State:
//!   * monotonic counter at `--state-path`
//!   * append-only JSONL ledger at `--ledger-path` with `action` per row
//!     (`reserved` | `issued` | `committed` | `released` | `expired`)
//!   * active reservations snapshot at `--reservations-path`
//!     (rewritten atomically; rebuilt on restart, expired entries flushed to ledger)
//!
//! Counter writes are atomic (tempfile + rename). Ledger writes are append-only
//! with `O_APPEND` + fsync. A background task expires stale reservations.

use std::{
    collections::HashMap,
    net::SocketAddr,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use anyhow::{Context, Result};
use axum::{
    Json, Router,
    extract::{Path as AxPath, Query, State},
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use clap::Parser;
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;
use tower_http::{cors::CorsLayer, trace::TraceLayer};

#[derive(Debug, Parser)]
#[command(
    name = "netalizer-provisioning",
    about = "Hands out the next Netalizer Device serial + Wi-Fi AP password."
)]
struct Args {
    /// `host:port` to bind the HTTP listener to.
    #[arg(long, env = "PROVISIONING_BIND", default_value = "0.0.0.0:9100")]
    bind: SocketAddr,

    /// File that stores the monotonic counter (one base-10 integer).
    /// Created with the value of `--start` if it does not exist.
    #[arg(
        long,
        env = "PROVISIONING_STATE_PATH",
        default_value = "/var/lib/netalizer-provisioning/counter"
    )]
    state_path: PathBuf,

    /// Initial counter value used when `--state-path` does not exist yet.
    #[arg(long, env = "PROVISIONING_START", default_value_t = 1)]
    start: u64,

    /// Append-only JSONL file recording every issued device.
    /// One JSON object per line: `{ts, agentId, wifiSsid, operator?, note?}`.
    /// The Wi-Fi password is never written to the ledger.
    #[arg(
        long,
        env = "PROVISIONING_LEDGER_PATH",
        default_value = "/var/lib/netalizer-provisioning/devices.jsonl"
    )]
    ledger_path: PathBuf,

    /// Prefix for generated serials. The serial is `<prefix><N>` where `N`
    /// is the counter zero-padded to `--width` digits.
    #[arg(long, env = "PROVISIONING_PREFIX", default_value = "nz-")]
    prefix: String,

    /// Zero-padding width for the counter portion of the serial.
    #[arg(long, env = "PROVISIONING_WIDTH", default_value_t = 4)]
    width: usize,

    /// Length of the generated Wi-Fi AP password.
    #[arg(long, env = "PROVISIONING_PASSWORD_LEN", default_value_t = 16)]
    password_len: usize,

    /// Snapshot file holding currently-active reservations. Rewritten atomically
    /// on every reserve / commit / release / expiry.
    #[arg(
        long,
        env = "PROVISIONING_RESERVATIONS_PATH",
        default_value = "/var/lib/netalizer-provisioning/reservations.json"
    )]
    reservations_path: PathBuf,

    /// Default reservation TTL in seconds (clients may override per-request).
    #[arg(long, env = "PROVISIONING_RESERVATION_TTL_SECS", default_value_t = 900)]
    reservation_ttl_secs: u64,

    /// How often the background sweeper checks for expired reservations.
    #[arg(long, env = "PROVISIONING_SWEEP_SECS", default_value_t = 30)]
    sweep_secs: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProvisioningResponse {
    /// Next sequential serial, e.g. `nz-0007`.
    agent_id: String,
    /// Suggested Wi-Fi AP SSID (defaults to the serial itself).
    wifi_ssid: String,
    /// Freshly generated WPA2-PSK password (alphanumeric, no confusable chars).
    /// Only populated for `POST /provisioning/next`; `peek` returns null.
    #[serde(skip_serializing_if = "Option::is_none")]
    wifi_password: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ReservationResponse {
    agent_id: String,
    wifi_ssid: String,
    wifi_password: String,
    /// Opaque token the caller must present to commit or release this reservation.
    reservation_token: String,
    expires_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ReservationView {
    agent_id: String,
    wifi_ssid: String,
    expires_at: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none")]
    operator: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<String>,
}

#[derive(Debug, Serialize)]
struct ErrorBody {
    error: String,
}

#[derive(Debug, Deserialize)]
struct NextQuery {
    /// Optional operator id / name to record alongside the issued device.
    operator: Option<String>,
    /// Free-form note (e.g. customer name, batch id).
    note: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
struct ReserveQuery {
    operator: Option<String>,
    note: Option<String>,
    /// Override the default TTL (seconds).
    ttl_secs: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct TokenBody {
    token: String,
    #[serde(default)]
    operator: Option<String>,
    #[serde(default)]
    note: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DevicesQuery {
    /// Filter to a single serial.
    serial: Option<String>,
    /// Filter to a single action (`reserved`/`issued`/`committed`/`released`/`expired`).
    action: Option<String>,
    /// Cap the number of records returned (most recent first).
    limit: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LedgerRecord {
    ts: DateTime<Utc>,
    /// Lifecycle event: `reserved` | `issued` | `committed` | `released` | `expired`.
    /// Older rows without this field are treated as `issued` for backward compat.
    #[serde(default = "default_action")]
    action: String,
    agent_id: String,
    wifi_ssid: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    operator: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    note: Option<String>,
}

fn default_action() -> String {
    "issued".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Reservation {
    agent_id: String,
    wifi_ssid: String,
    /// Plaintext token. The reservations file is intended to be 0600 on disk.
    token: String,
    expires_at: DateTime<Utc>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    operator: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    note: Option<String>,
}

#[derive(Clone)]
struct AppState {
    counter: Arc<Mutex<u64>>,
    state_path: Arc<PathBuf>,
    ledger_path: Arc<PathBuf>,
    ledger_lock: Arc<Mutex<()>>,
    reservations: Arc<Mutex<HashMap<String, Reservation>>>,
    reservations_path: Arc<PathBuf>,
    prefix: Arc<String>,
    width: usize,
    password_len: usize,
    default_ttl: Duration,
}

#[tokio::main]
async fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let args = Args::parse();

    let initial = load_or_init_counter(&args.state_path, args.start)
        .with_context(|| format!("loading counter from {}", args.state_path.display()))?;
    log::info!(
        "provisioning service: counter={} prefix={:?} width={} state_path={}",
        initial,
        args.prefix,
        args.width,
        args.state_path.display()
    );

    if let Some(parent) = args.ledger_path.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    log::info!("ledger path: {}", args.ledger_path.display());
    log::info!("reservations path: {}", args.reservations_path.display());

    let ledger_path_arc = Arc::new(args.ledger_path.clone());
    let reservations_path_arc = Arc::new(args.reservations_path.clone());

    // Load any reservations that survived a restart, then sweep expired ones.
    let mut loaded = load_reservations(&args.reservations_path)
        .with_context(|| format!("loading {}", args.reservations_path.display()))?;
    let now = Utc::now();
    let expired: Vec<Reservation> = loaded
        .iter()
        .filter(|(_, r)| r.expires_at <= now)
        .map(|(_, r)| r.clone())
        .collect();
    loaded.retain(|_, r| r.expires_at > now);
    for r in &expired {
        let rec = LedgerRecord {
            ts: now,
            action: "expired".into(),
            agent_id: r.agent_id.clone(),
            wifi_ssid: r.wifi_ssid.clone(),
            operator: r.operator.clone(),
            note: r.note.clone(),
        };
        if let Err(e) = append_ledger(&args.ledger_path, &rec) {
            log::warn!("failed to log expired reservation {}: {e:#}", r.agent_id);
        }
    }
    if !expired.is_empty() {
        save_reservations(&args.reservations_path, &loaded)?;
        log::info!("swept {} expired reservation(s) on startup", expired.len());
    }

    let state = AppState {
        counter: Arc::new(Mutex::new(initial)),
        state_path: Arc::new(args.state_path.clone()),
        ledger_path: ledger_path_arc.clone(),
        ledger_lock: Arc::new(Mutex::new(())),
        reservations: Arc::new(Mutex::new(loaded)),
        reservations_path: reservations_path_arc.clone(),
        prefix: Arc::new(args.prefix.clone()),
        width: args.width,
        password_len: args.password_len,
        default_ttl: Duration::from_secs(args.reservation_ttl_secs),
    };

    // Background sweeper: expire stale reservations, write `expired` rows.
    {
        let state = state.clone();
        let interval = Duration::from_secs(args.sweep_secs.max(1));
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(interval).await;
                if let Err(e) = sweep_expired(&state).await {
                    log::warn!("sweeper: {e:#}");
                }
            }
        });
    }

    let app = Router::new()
        .route("/healthz", get(|| async { "ok" }))
        .route("/provisioning/peek", get(peek))
        .route("/provisioning/next", post(next))
        .route("/provisioning/reserve", post(reserve))
        .route(
            "/provisioning/reservations/:serial/commit",
            post(commit_reservation),
        )
        .route(
            "/provisioning/reservations/:serial/release",
            post(release_reservation),
        )
        .route("/provisioning/reservations", get(list_reservations))
        .route("/provisioning/devices", get(devices))
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(args.bind)
        .await
        .with_context(|| format!("binding {}", args.bind))?;
    log::info!("netalizer-provisioning listening on http://{}", args.bind);
    axum::serve(listener, app).await?;
    Ok(())
}

async fn peek(State(state): State<AppState>) -> impl IntoResponse {
    let n = *state.counter.lock().await;
    Json(ProvisioningResponse {
        agent_id: format_serial(&state.prefix, state.width, n),
        wifi_ssid: format_serial(&state.prefix, state.width, n),
        wifi_password: None,
    })
}

async fn next(
    State(state): State<AppState>,
    Query(q): Query<NextQuery>,
) -> Result<Json<ProvisioningResponse>, ApiError> {
    let serial = allocate_serial(&state).await?;
    let record = LedgerRecord {
        ts: Utc::now(),
        action: "issued".into(),
        agent_id: serial.clone(),
        wifi_ssid: serial.clone(),
        operator: q.operator,
        note: q.note,
    };
    {
        let _g = state.ledger_lock.lock().await;
        append_ledger(&state.ledger_path, &record)
            .map_err(|e| ApiError::internal(format!("failed to append ledger: {e:#}")))?;
    }
    log::info!("issued {serial}");

    Ok(Json(ProvisioningResponse {
        agent_id: serial.clone(),
        wifi_ssid: serial,
        wifi_password: Some(generate_password(state.password_len)),
    }))
}

async fn reserve(
    State(state): State<AppState>,
    Query(q): Query<ReserveQuery>,
) -> Result<(StatusCode, Json<ReservationResponse>), ApiError> {
    let serial = allocate_serial(&state).await?;
    let token = generate_token(32);
    let ttl = q
        .ttl_secs
        .map(Duration::from_secs)
        .unwrap_or(state.default_ttl);
    let expires_at = Utc::now()
        + chrono::Duration::from_std(ttl)
            .map_err(|e| ApiError::internal(format!("bad ttl: {e}")))?;
    let password = generate_password(state.password_len);

    let res = Reservation {
        agent_id: serial.clone(),
        wifi_ssid: serial.clone(),
        token: token.clone(),
        expires_at,
        operator: q.operator.clone(),
        note: q.note.clone(),
    };

    {
        let mut map = state.reservations.lock().await;
        map.insert(serial.clone(), res);
        save_reservations(&state.reservations_path, &map)
            .map_err(|e| ApiError::internal(format!("failed to persist reservations: {e:#}")))?;
    }

    let record = LedgerRecord {
        ts: Utc::now(),
        action: "reserved".into(),
        agent_id: serial.clone(),
        wifi_ssid: serial.clone(),
        operator: q.operator,
        note: q.note,
    };
    {
        let _g = state.ledger_lock.lock().await;
        append_ledger(&state.ledger_path, &record)
            .map_err(|e| ApiError::internal(format!("failed to append ledger: {e:#}")))?;
    }
    log::info!("reserved {serial} (expires {expires_at})");

    Ok((
        StatusCode::CREATED,
        Json(ReservationResponse {
            agent_id: serial.clone(),
            wifi_ssid: serial,
            wifi_password: password,
            reservation_token: token,
            expires_at,
        }),
    ))
}

async fn commit_reservation(
    State(state): State<AppState>,
    AxPath(serial): AxPath<String>,
    Json(body): Json<TokenBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let res = take_reservation(&state, &serial, &body.token).await?;
    let record = LedgerRecord {
        ts: Utc::now(),
        action: "committed".into(),
        agent_id: res.agent_id.clone(),
        wifi_ssid: res.wifi_ssid.clone(),
        operator: body.operator.or(res.operator),
        note: body.note.or(res.note),
    };
    {
        let _g = state.ledger_lock.lock().await;
        append_ledger(&state.ledger_path, &record)
            .map_err(|e| ApiError::internal(format!("failed to append ledger: {e:#}")))?;
    }
    log::info!("committed {serial}");
    Ok(Json(serde_json::json!({
        "status": "committed",
        "agentId": serial,
    })))
}

async fn release_reservation(
    State(state): State<AppState>,
    AxPath(serial): AxPath<String>,
    Json(body): Json<TokenBody>,
) -> Result<Json<serde_json::Value>, ApiError> {
    let res = take_reservation(&state, &serial, &body.token).await?;
    let record = LedgerRecord {
        ts: Utc::now(),
        action: "released".into(),
        agent_id: res.agent_id.clone(),
        wifi_ssid: res.wifi_ssid.clone(),
        operator: body.operator.or(res.operator),
        note: body.note.or(res.note),
    };
    {
        let _g = state.ledger_lock.lock().await;
        append_ledger(&state.ledger_path, &record)
            .map_err(|e| ApiError::internal(format!("failed to append ledger: {e:#}")))?;
    }
    log::info!("released {serial}");
    Ok(Json(serde_json::json!({
        "status": "released",
        "agentId": serial,
    })))
}

async fn list_reservations(
    State(state): State<AppState>,
) -> Json<Vec<ReservationView>> {
    let map = state.reservations.lock().await;
    let mut out: Vec<ReservationView> = map
        .values()
        .map(|r| ReservationView {
            agent_id: r.agent_id.clone(),
            wifi_ssid: r.wifi_ssid.clone(),
            expires_at: r.expires_at,
            operator: r.operator.clone(),
            note: r.note.clone(),
        })
        .collect();
    out.sort_by(|a, b| a.agent_id.cmp(&b.agent_id));
    Json(out)
}

async fn devices(
    State(state): State<AppState>,
    Query(q): Query<DevicesQuery>,
) -> Result<Json<Vec<LedgerRecord>>, ApiError> {
    let path = state.ledger_path.clone();
    let records = tokio::task::spawn_blocking(move || read_ledger(&path))
        .await
        .map_err(|e| ApiError::internal(format!("join error: {e}")))?
        .map_err(|e| ApiError::internal(format!("failed to read ledger: {e:#}")))?;

    let mut out: Vec<LedgerRecord> = records
        .into_iter()
        .filter(|r| q.serial.as_deref().is_none_or(|s| r.agent_id == s))
        .filter(|r| q.action.as_deref().is_none_or(|a| r.action == a))
        .collect();
    if let Some(limit) = q.limit {
        out.reverse();
        out.truncate(limit);
        out.reverse();
    }
    Ok(Json(out))
}

fn format_serial(prefix: &str, width: usize, n: u64) -> String {
    format!("{}{:0width$}", prefix, n, width = width)
}

/// Bump the counter, persist it, and return the freshly-allocated serial string.
async fn allocate_serial(state: &AppState) -> Result<String, ApiError> {
    let mut guard = state.counter.lock().await;
    let n = *guard;
    persist_counter(&state.state_path, n + 1)
        .map_err(|e| ApiError::internal(format!("failed to persist counter: {e:#}")))?;
    *guard = n + 1;
    Ok(format_serial(&state.prefix, state.width, n))
}

/// Validate token, remove the reservation from the in-memory map and the
/// snapshot file, and return the original `Reservation`. Returns 404 if the
/// serial is unknown, 401 if the token does not match, 410 if it expired.
async fn take_reservation(
    state: &AppState,
    serial: &str,
    token: &str,
) -> Result<Reservation, ApiError> {
    let mut map = state.reservations.lock().await;
    let res = map
        .get(serial)
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "unknown reservation".into()))?
        .clone();
    if res.token != token {
        return Err(ApiError::new(StatusCode::UNAUTHORIZED, "bad token".into()));
    }
    if res.expires_at <= Utc::now() {
        map.remove(serial);
        save_reservations(&state.reservations_path, &map)
            .map_err(|e| ApiError::internal(format!("failed to persist reservations: {e:#}")))?;
        return Err(ApiError::new(
            StatusCode::GONE,
            "reservation expired".into(),
        ));
    }
    map.remove(serial);
    save_reservations(&state.reservations_path, &map)
        .map_err(|e| ApiError::internal(format!("failed to persist reservations: {e:#}")))?;
    Ok(res)
}

/// Background sweeper body: drop expired reservations and append `expired` rows.
async fn sweep_expired(state: &AppState) -> Result<()> {
    let now = Utc::now();
    let expired: Vec<Reservation> = {
        let mut map = state.reservations.lock().await;
        let dead: Vec<String> = map
            .iter()
            .filter(|(_, r)| r.expires_at <= now)
            .map(|(k, _)| k.clone())
            .collect();
        if dead.is_empty() {
            return Ok(());
        }
        let removed: Vec<Reservation> = dead
            .iter()
            .filter_map(|k| map.remove(k))
            .collect();
        save_reservations(&state.reservations_path, &map)?;
        removed
    };
    let _g = state.ledger_lock.lock().await;
    for r in &expired {
        let rec = LedgerRecord {
            ts: now,
            action: "expired".into(),
            agent_id: r.agent_id.clone(),
            wifi_ssid: r.wifi_ssid.clone(),
            operator: r.operator.clone(),
            note: r.note.clone(),
        };
        if let Err(e) = append_ledger(&state.ledger_path, &rec) {
            log::warn!("sweeper: failed to log expired {}: {e:#}", r.agent_id);
        } else {
            log::info!("expired reservation {}", r.agent_id);
        }
    }
    Ok(())
}

/// WPA2-PSK-friendly random password from an unambiguous alphabet
/// (no `0/O`, `1/I/l`) so it's safe to write on a label and read back.
fn generate_password(len: usize) -> String {
    use rand::Rng;
    const ALPHABET: &[u8] =
        b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";
    let mut rng = rand::thread_rng();
    (0..len)
        .map(|_| ALPHABET[rng.gen_range(0..ALPHABET.len())] as char)
        .collect()
}

/// URL-safe opaque reservation token.
fn generate_token(len: usize) -> String {
    use rand::Rng;
    const ALPHABET: &[u8] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
    let mut rng = rand::thread_rng();
    (0..len)
        .map(|_| ALPHABET[rng.gen_range(0..ALPHABET.len())] as char)
        .collect()
}

fn load_or_init_counter(path: &Path, start: u64) -> Result<u64> {
    if path.exists() {
        let raw = std::fs::read_to_string(path)?;
        let trimmed = raw.trim();
        let n: u64 = trimmed
            .parse()
            .with_context(|| format!("counter file {} contains non-integer {trimmed:?}", path.display()))?;
        Ok(n)
    } else {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        persist_counter(path, start)?;
        Ok(start)
    }
}

/// Append a record to the JSONL ledger with `O_APPEND` + fsync.
fn append_ledger(path: &Path, record: &LedgerRecord) -> Result<()> {
    use std::io::Write;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    let line = serde_json::to_string(record)?;
    writeln!(f, "{line}")?;
    f.sync_all()?;
    Ok(())
}

/// Read all records from the JSONL ledger. Missing file -> empty vec.
fn read_ledger(path: &Path) -> Result<Vec<LedgerRecord>> {
    use std::io::{BufRead, BufReader};
    if !path.exists() {
        return Ok(Vec::new());
    }
    let f = std::fs::File::open(path)?;
    let reader = BufReader::new(f);
    let mut out = Vec::new();
    for (i, line) in reader.lines().enumerate() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        match serde_json::from_str::<LedgerRecord>(trimmed) {
            Ok(r) => out.push(r),
            Err(e) => log::warn!("ledger {} line {}: {e}", path.display(), i + 1),
        }
    }
    Ok(out)
}

/// Atomic write: tmp file in the same directory + rename.
fn persist_counter(path: &Path, value: u64) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let mut tmp = tempfile_in(dir)?;
    use std::io::Write;
    writeln!(tmp.file, "{value}")?;
    tmp.file.sync_all()?;
    std::fs::rename(&tmp.path, path)?;
    tmp.persisted = true;
    Ok(())
}

/// Load reservations snapshot. Missing file -> empty map.
fn load_reservations(path: &Path) -> Result<HashMap<String, Reservation>> {
    if !path.exists() {
        return Ok(HashMap::new());
    }
    let raw = std::fs::read_to_string(path)?;
    if raw.trim().is_empty() {
        return Ok(HashMap::new());
    }
    let map: HashMap<String, Reservation> = serde_json::from_str(&raw)
        .with_context(|| format!("parsing reservations file {}", path.display()))?;
    Ok(map)
}

/// Atomically rewrite the reservations snapshot.
fn save_reservations(path: &Path, map: &HashMap<String, Reservation>) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let body = serde_json::to_vec_pretty(map)?;
    let mut tmp = tempfile_in(dir)?;
    use std::io::Write;
    tmp.file.write_all(&body)?;
    tmp.file.write_all(b"\n")?;
    tmp.file.sync_all()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp.path, std::fs::Permissions::from_mode(0o600));
    }
    std::fs::rename(&tmp.path, path)?;
    tmp.persisted = true;
    Ok(())
}

/// Tiny tempfile helper without pulling in an extra crate.
struct ScopedTempFile {
    file: std::fs::File,
    path: PathBuf,
    persisted: bool,
}
impl Drop for ScopedTempFile {
    fn drop(&mut self) {
        if !self.persisted {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}
fn tempfile_in(dir: &Path) -> Result<ScopedTempFile> {
    use rand::Rng;
    let mut rng = rand::thread_rng();
    for _ in 0..10 {
        let suffix: u64 = rng.r#gen();
        let p = dir.join(format!(".counter.tmp.{suffix:x}"));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&p)
        {
            Ok(f) => {
                return Ok(ScopedTempFile {
                    file: f,
                    path: p,
                    persisted: false,
                });
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    anyhow::bail!("could not create unique tempfile in {}", dir.display())
}

struct ApiError {
    status: StatusCode,
    message: String,
}

impl ApiError {
    fn new(status: StatusCode, message: String) -> Self {
        Self { status, message }
    }
    fn internal(message: String) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, message)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> axum::response::Response {
        if self.status.is_server_error() {
            log::error!("{}", self.message);
        } else {
            log::warn!("{} {}", self.status, self.message);
        }
        (
            self.status,
            Json(ErrorBody {
                error: self.message,
            }),
        )
            .into_response()
    }
}
