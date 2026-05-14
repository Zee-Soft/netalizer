//! `netalizer-device-agent`
//!
//! Runs on a **Netalizer Device** and bridges every configured network
//! interface to a NATS server using the **ANDF Frame** binary envelope as
//! the on-wire format. See [`andf`] and `data/andf-files/frame.yml` for the
//! exact byte layout.
//!
//! ## Subjects
//!
//! ```text
//!   netalizer.device.<device_id>.bus.<kind>.<iface>.rx        captured frames
//!   netalizer.device.<device_id>.bus.<kind>.<iface>.tx        frames to inject
//!   netalizer.device.<device_id>.heartbeat                    JSON inventory ping
//! ```
//!
//! `<kind>` is `can` or `eth` today; new tap modules add new kinds.
//!
//! In production the local `nats-server` on the device is configured as a
//! NATS **leaf node** of the central cluster; this agent stays pointed at
//! `127.0.0.1:4222` and the leaf link handles fan-out to the central
//! `netalizer-server`.

mod andf;
mod tap;

use std::time::Duration;

use anyhow::{Context, Result, anyhow};
use clap::Parser;
use serde::Serialize;
use tokio::task::JoinSet;

use crate::tap::{Tap, TapRx};

#[derive(Debug, Parser)]
#[command(name = "netalizer-device-agent", version, about)]
struct Args {
    /// Stable identifier for this device. Defaults to the system hostname.
    #[arg(long, env = "DEVICE_ID")]
    device_id: Option<String>,

    /// SocketCAN interface to bridge. Repeat per channel. Optional `:N`
    /// suffix sets the ANDF Frame `network` byte (defaults to per-kind
    /// auto-index): `--can can0` or `--can can0:0 --can can1:1`.
    #[arg(long = "can", value_name = "IFACE[:NETWORK]")]
    can: Vec<String>,

    /// Ethernet interface to bridge via libpcap. Same `:N` syntax as `--can`.
    #[arg(long = "eth", value_name = "IFACE[:NETWORK]")]
    eth: Vec<String>,

    /// NATS server URL. Typically `nats://127.0.0.1:4222` (the device's
    /// local nats-server, which is a leaf of the central cluster).
    #[arg(long, env = "NATS_URL", default_value = "nats://127.0.0.1:4222")]
    nats_url: String,

    /// Subject prefix. Must match what the central server expects.
    #[arg(long, env = "NATS_SUBJECT_PREFIX", default_value = "netalizer.device")]
    subject_prefix: String,

    /// Heartbeat interval in seconds. The agent publishes a JSON inventory
    /// ping on `<prefix>.<device_id>.heartbeat` at this cadence so the
    /// server can list the device in `/devices` even before any traffic
    /// flows. Set to 0 to disable.
    #[arg(long, env = "HEARTBEAT_INTERVAL_SECS", default_value_t = 5)]
    heartbeat_interval_secs: u64,

    /// Disable injecting frames (pure capture mode).
    #[arg(long, env = "DEVICE_READ_ONLY")]
    read_only: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    if std::env::var_os("RUST_LOG").is_none() {
        // SAFETY: single-threaded at startup.
        unsafe { std::env::set_var("RUST_LOG", "info") };
    }
    env_logger::init();

    let args = Args::parse();
    if args.can.is_empty() && args.eth.is_empty() {
        return Err(anyhow!(
            "at least one --can or --eth interface must be specified"
        ));
    }

    let device_id = args
        .device_id
        .clone()
        .or_else(|| {
            hostname()
                .map(|h| h.trim().to_string())
                .filter(|h| !h.is_empty())
        })
        .unwrap_or_else(|| "device".to_string());

    let can_taps = parse_iface_specs(&args.can)?;
    let eth_taps = parse_iface_specs(&args.eth)?;

    log::info!(
        "device_id={} nats={} prefix={} can={:?} eth={:?} read_only={}",
        device_id,
        args.nats_url,
        args.subject_prefix,
        can_taps,
        eth_taps,
        args.read_only,
    );

    let nats = async_nats::connect(&args.nats_url)
        .await
        .with_context(|| format!("failed to connect to NATS at {}", args.nats_url))?;

    let interfaces: Vec<HeartbeatInterface> = can_taps
        .iter()
        .map(|(iface, network)| HeartbeatInterface {
            kind: "can".to_string(),
            iface: iface.clone(),
            network: *network,
        })
        .chain(eth_taps.iter().map(|(iface, network)| HeartbeatInterface {
            kind: "eth".to_string(),
            iface: iface.clone(),
            network: *network,
        }))
        .collect();

    let ctx = TapCtx {
        nats: nats.clone(),
        device_id: device_id.clone(),
        subject_prefix: args.subject_prefix.clone(),
        read_only: args.read_only,
    };

    let mut tasks: JoinSet<Result<()>> = JoinSet::new();

    if args.heartbeat_interval_secs > 0 {
        let hb_ctx = ctx.clone();
        let hb_interfaces = interfaces.clone();
        let interval = args.heartbeat_interval_secs;
        tasks.spawn(async move { heartbeat_loop(hb_ctx, hb_interfaces, interval).await });
    }

    for (iface, network) in can_taps {
        let ctx = ctx.clone();
        tasks.spawn(async move {
            let tap = tap::can::CanTap::open(&iface, network).await?;
            run_tap(ctx, tap, andf::FRAME_TYPE_CAN).await
        });
    }

    for (iface, network) in eth_taps {
        let ctx = ctx.clone();
        tasks.spawn(async move {
            let tap = tap::eth::EthTap::open(&iface, network).await?;
            run_tap(ctx, tap, andf::FRAME_TYPE_ETHERNET).await
        });
    }

    while let Some(joined) = tasks.join_next().await {
        match joined {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                log::error!("worker exited with error: {e:#}");
                return Err(e);
            }
            Err(e) => {
                log::error!("worker panicked: {e}");
                return Err(anyhow!(e));
            }
        }
    }

    Ok(())
}

#[derive(Clone)]
pub(crate) struct TapCtx {
    pub nats: async_nats::Client,
    pub device_id: String,
    pub subject_prefix: String,
    pub read_only: bool,
}

impl TapCtx {
    /// `<prefix>.<device_id>.bus.<kind>.<iface>.rx`
    pub fn rx_subject(&self, kind: &str, iface: &str) -> String {
        format!(
            "{}.{}.bus.{}.{}.rx",
            self.subject_prefix, self.device_id, kind, iface
        )
    }

    /// `<prefix>.<device_id>.bus.<kind>.<iface>.tx`
    pub fn tx_subject(&self, kind: &str, iface: &str) -> String {
        format!(
            "{}.{}.bus.{}.{}.tx",
            self.subject_prefix, self.device_id, kind, iface
        )
    }

    /// `<prefix>.<device_id>.heartbeat`
    pub fn heartbeat_subject(&self) -> String {
        format!("{}.{}.heartbeat", self.subject_prefix, self.device_id)
    }
}

#[derive(Debug, Clone, Serialize)]
struct HeartbeatInterface {
    kind: String,
    iface: String,
    network: u8,
}

#[derive(Debug, Serialize)]
struct HeartbeatPayload<'a> {
    device_id: &'a str,
    agent_version: &'a str,
    uptime_secs: u64,
    interval_secs: u64,
    interfaces: &'a [HeartbeatInterface],
}

/// Periodically publishes a JSON inventory ping so the server-side
/// registry can list this device even before any bus traffic flows.
async fn heartbeat_loop(
    ctx: TapCtx,
    interfaces: Vec<HeartbeatInterface>,
    interval_secs: u64,
) -> Result<()> {
    let subject = ctx.heartbeat_subject();
    let started = std::time::Instant::now();
    let mut ticker = tokio::time::interval(Duration::from_secs(interval_secs));
    log::info!("heartbeat -> {subject} every {interval_secs}s");
    loop {
        ticker.tick().await;
        let payload = HeartbeatPayload {
            device_id: &ctx.device_id,
            agent_version: env!("CARGO_PKG_VERSION"),
            uptime_secs: started.elapsed().as_secs(),
            interval_secs,
            interfaces: &interfaces,
        };
        let body = match serde_json::to_vec(&payload) {
            Ok(v) => v,
            Err(e) => {
                log::warn!("heartbeat: serialize failed: {e}");
                continue;
            }
        };
        if let Err(e) = ctx.nats.publish(subject.clone(), body.into()).await {
            log::warn!("heartbeat: publish failed: {e}");
        }
    }
}

/// Parse `--can can0` / `--can can0:7` specs into `(iface, network)` pairs,
/// auto-assigning `0..n` to entries without an explicit `:N`.
fn parse_iface_specs(specs: &[String]) -> Result<Vec<(String, u8)>> {
    let mut out = Vec::with_capacity(specs.len());
    let mut auto: u8 = 0;
    for s in specs {
        let (iface, network) = match s.split_once(':') {
            None => {
                let n = auto;
                auto = auto.checked_add(1).context("too many auto-indexed taps")?;
                (s.clone(), n)
            }
            Some((iface, n)) => (
                iface.to_string(),
                n.parse::<u8>()
                    .with_context(|| format!("invalid network index in {s:?}"))?,
            ),
        };
        out.push((iface, network));
    }
    Ok(out)
}

async fn run_tap<T: Tap + 'static>(ctx: TapCtx, tap: T, frame_type: u8) -> Result<()> {
    let (rx_half, tx_half) = tap.split();
    let kind = rx_half.kind();
    let iface = rx_half.iface().to_string();

    let mut set: JoinSet<Result<()>> = JoinSet::new();

    let rx_ctx = ctx.clone();
    let rx_iface = iface.clone();
    set.spawn(async move { tap::rx_loop(rx_ctx, kind, rx_iface, rx_half).await });

    if !ctx.read_only {
        let tx_ctx = ctx.clone();
        let tx_iface = iface.clone();
        set.spawn(async move { tap::tx_loop(tx_ctx, kind, tx_iface, frame_type, tx_half).await });
    }

    while let Some(j) = set.join_next().await {
        match j {
            Ok(Ok(())) => {}
            Ok(Err(e)) => return Err(e),
            Err(e) => return Err(anyhow!(e)),
        }
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn hostname() -> Option<String> {
    std::fs::read_to_string("/etc/hostname").ok()
}

#[cfg(not(target_os = "linux"))]
fn hostname() -> Option<String> {
    std::env::var("HOSTNAME").ok()
}
