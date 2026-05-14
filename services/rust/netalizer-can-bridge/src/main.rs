//! netalizer-can-bridge
//!
//! Bridges Linux SocketCAN interfaces (e.g. the two channels exposed by the
//! Waveshare 2-CH CAN FD HAT) to a NATS server.
//!
//! - RX: every frame received on each configured CAN interface is serialized
//!   as JSON and published to `<prefix>.rx.<iface>`.
//! - TX: subscribes to `<prefix>.tx.<iface>` and writes any matching JSON
//!   frame onto that interface.
//!
//! Default subject prefix is `netalizer.can`, so for `can0`/`can1` you get:
//!   netalizer.can.rx.can0
//!   netalizer.can.rx.can1
//!   netalizer.can.tx.can0
//!   netalizer.can.tx.can1

use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, anyhow};
use clap::Parser;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use socketcan::{
    CanAnyFrame, CanDataFrame, CanFdFrame, EmbeddedFrame, ExtendedId, Frame, Id, StandardId,
    tokio::CanFdSocket,
};
use tokio::task::JoinSet;

#[derive(Debug, Parser)]
#[command(name = "netalizer-can-bridge", version, about)]
struct Args {
    /// CAN interfaces to bridge. Repeat per channel: `--iface can0 --iface can1`.
    #[arg(short, long, value_name = "IFACE", required = true)]
    iface: Vec<String>,

    /// NATS server URL.
    #[arg(long, env = "NATS_URL", default_value = "nats://127.0.0.1:4222")]
    nats_url: String,

    /// Subject prefix. Frames are published to `<prefix>.rx.<iface>` and TX
    /// requests are consumed from `<prefix>.tx.<iface>`.
    #[arg(long, env = "NATS_SUBJECT_PREFIX", default_value = "netalizer.can")]
    subject_prefix: String,
}

/// Wire format for a single CAN/CAN-FD frame on NATS.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct CanMessage {
    /// Source/target interface name (e.g. `"can0"`).
    iface: String,
    /// Microseconds since the unix epoch when the frame was observed (RX only).
    #[serde(skip_serializing_if = "Option::is_none", default)]
    ts_us: Option<u64>,
    /// CAN identifier (11- or 29-bit).
    id: u32,
    /// True if the identifier is 29-bit extended.
    extended: bool,
    /// CAN-FD frame.
    #[serde(default)]
    fd: bool,
    /// Bit-rate switch (FD only).
    #[serde(default)]
    brs: bool,
    /// Error-state-indicator (FD only).
    #[serde(default)]
    esi: bool,
    /// Payload bytes, hex-encoded for human-friendly NATS payloads.
    #[serde(with = "serde_bytes_hex")]
    data: Vec<u8>,
}

mod serde_bytes_hex {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(bytes: &[u8], s: S) -> Result<S::Ok, S::Error> {
        let mut out = String::with_capacity(bytes.len() * 2);
        for b in bytes {
            use std::fmt::Write;
            let _ = write!(&mut out, "{:02x}", b);
        }
        s.serialize_str(&out)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        let s = String::deserialize(d)?;
        if s.len() % 2 != 0 {
            return Err(serde::de::Error::custom("hex string has odd length"));
        }
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(serde::de::Error::custom))
            .collect()
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    if std::env::var_os("RUST_LOG").is_none() {
        // SAFETY: single-threaded at startup.
        unsafe { std::env::set_var("RUST_LOG", "info") };
    }
    env_logger::init();

    let args = Args::parse();
    log::info!(
        "connecting to NATS at {} (prefix={}, ifaces={:?})",
        args.nats_url,
        args.subject_prefix,
        args.iface
    );

    let nats = async_nats::connect(&args.nats_url)
        .await
        .with_context(|| format!("failed to connect to NATS at {}", args.nats_url))?;

    let mut tasks: JoinSet<Result<()>> = JoinSet::new();
    for iface in args.iface.clone() {
        let nats_rx = nats.clone();
        let nats_tx = nats.clone();
        let prefix_rx = args.subject_prefix.clone();
        let prefix_tx = args.subject_prefix.clone();
        let iface_rx = iface.clone();
        let iface_tx = iface;

        tasks.spawn(async move { run_rx(iface_rx, prefix_rx, nats_rx).await });
        tasks.spawn(async move { run_tx(iface_tx, prefix_tx, nats_tx).await });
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

/// Receive frames from `iface` and publish them to `<prefix>.rx.<iface>`.
async fn run_rx(iface: String, prefix: String, nats: async_nats::Client) -> Result<()> {
    let subject = format!("{prefix}.rx.{iface}");
    let mut sock = CanFdSocket::open(&iface)
        .with_context(|| format!("failed to open CAN-FD socket on {iface}"))?;
    log::info!("[{iface}] RX -> {subject}");

    loop {
        let frame = match sock.next().await {
            Some(Ok(f)) => f,
            Some(Err(e)) => {
                log::warn!("[{iface}] read error: {e}");
                continue;
            }
            None => {
                log::warn!("[{iface}] socket closed");
                return Ok(());
            }
        };

        let msg = frame_to_message(&iface, &frame);
        let payload = match serde_json::to_vec(&msg) {
            Ok(b) => b,
            Err(e) => {
                log::warn!("[{iface}] serialize error: {e}");
                continue;
            }
        };

        if let Err(e) = nats.publish(subject.clone(), payload.into()).await {
            log::warn!("[{iface}] publish error: {e}");
        }
    }
}

/// Subscribe to `<prefix>.tx.<iface>` and write incoming JSON frames to `iface`.
async fn run_tx(iface: String, prefix: String, nats: async_nats::Client) -> Result<()> {
    let subject = format!("{prefix}.tx.{iface}");
    let mut sub = nats
        .subscribe(subject.clone())
        .await
        .with_context(|| format!("failed to subscribe to {subject}"))?;
    let sock = CanFdSocket::open(&iface)
        .with_context(|| format!("failed to open CAN-FD socket on {iface}"))?;
    log::info!("[{iface}] TX <- {subject}");

    while let Some(nats_msg) = sub.next().await {
        let parsed: CanMessage = match serde_json::from_slice(&nats_msg.payload) {
            Ok(m) => m,
            Err(e) => {
                log::warn!("[{iface}] bad TX payload: {e}");
                continue;
            }
        };

        let frame = match message_to_frame(&parsed) {
            Ok(f) => f,
            Err(e) => {
                log::warn!("[{iface}] cannot build frame: {e}");
                continue;
            }
        };

        if let Err(e) = sock.write_frame(frame).await {
            log::warn!("[{iface}] write error: {e}");
        }
    }

    Ok(())
}

fn frame_to_message(iface: &str, frame: &CanAnyFrame) -> CanMessage {
    let ts_us = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| d.as_micros() as u64);

    let (id, extended) = match frame.id() {
        Id::Standard(s) => (s.as_raw() as u32, false),
        Id::Extended(e) => (e.as_raw(), true),
    };

    let (fd, brs, esi, data) = match frame {
        CanAnyFrame::Normal(f) => (false, false, false, f.data().to_vec()),
        CanAnyFrame::Remote(f) => (false, false, false, f.data().to_vec()),
        CanAnyFrame::Error(f) => (false, false, false, f.data().to_vec()),
        CanAnyFrame::Fd(f) => (true, f.is_brs(), f.is_esi(), f.data().to_vec()),
    };

    CanMessage {
        iface: iface.to_string(),
        ts_us,
        id,
        extended,
        fd,
        brs,
        esi,
        data,
    }
}

fn message_to_frame(msg: &CanMessage) -> Result<CanAnyFrame> {
    let id: Id = if msg.extended {
        Id::Extended(ExtendedId::new(msg.id).context("invalid extended CAN id")?)
    } else {
        Id::Standard(StandardId::new(msg.id as u16).context("invalid standard CAN id")?)
    };

    if msg.fd {
        let mut f = CanFdFrame::new(id, &msg.data).context("FD frame too large")?;
        f.set_brs(msg.brs);
        f.set_esi(msg.esi);
        Ok(CanAnyFrame::Fd(f))
    } else {
        Ok(CanAnyFrame::Normal(
            CanDataFrame::new(id, &msg.data).context("invalid data frame")?,
        ))
    }
}
