//! NATS bridge for the **Netalizer Device** fleet.
//!
//! This module owns one long-lived async-nats client connection for the
//! whole server. It does three jobs:
//!
//! 1. **Device registry** — observes both `<prefix>.<device>.heartbeat`
//!    inventory pings and live `<prefix>.<device>.bus.<kind>.<iface>.rx`
//!    traffic, builds an in-memory inventory of devices and their
//!    interfaces, and exposes it via [`LiveSource::devices`]. New devices
//!    appear as soon as they send their first heartbeat or frame after
//!    the server boots.
//!
//! 2. **Live frame fan-out** — provides per-device broadcast channels that
//!    HTTP handlers can subscribe to in order to stream decoded frames out
//!    to a client over a WebSocket. Each frame is decoded (ANDF binary
//!    `Frame` envelope → typed [`LiveFrame`]) once at ingestion and then
//!    fanned out to every interested subscriber.
//!
//! 3. **Subject scheme** — the central server speaks a single hierarchical
//!    namespace that is identical whether the device is local or reached
//!    over a NATS leaf link:
//!
//!    ```text
//!      netalizer.device.<device_id>.bus.<kind>.<iface>.rx
//!      netalizer.device.<device_id>.bus.<kind>.<iface>.tx
//!      netalizer.device.<device_id>.heartbeat
//!    ```
//!
//! The full DBC/database parsing pipeline is **not** wired up here yet —
//! that will plug in on top once we bind live sessions to a vehicle's
//! protocol databases. For now, downstream consumers see raw arb_id /
//! payload bytes plus ANDF metadata (network, timestamp, frame type).

use std::collections::BTreeMap;
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use async_nats::Subject;
use chrono::{DateTime, Utc};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use tokio::sync::{RwLock, broadcast};

const FRAME_HEADER_LEN: usize = 1 + 8 + 8 + 1 + 1; // 19 bytes
const FRAME_VERSION: u8 = 1;
const FRAME_TYPE_CAN: u8 = 1;
const FRAME_TYPE_LIN: u8 = 2;
const FRAME_TYPE_ETHERNET: u8 = 3;

const LIVE_BROADCAST_CAPACITY: usize = 1024;

/// Snapshot of one interface seen on the bus. Returned to the HTTP API.
#[derive(Debug, Clone, Serialize)]
pub struct LiveDeviceInterface {
    pub kind: String,
    pub iface: String,
    /// ANDF Frame `network` byte if known (from heartbeat or the most
    /// recently observed frame).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub network: Option<u8>,
    pub last_seen: DateTime<Utc>,
    pub frame_count: u64,
}

/// Snapshot of one device and all of its interfaces.
#[derive(Debug, Clone, Serialize)]
pub struct LiveDeviceSnapshot {
    pub device_id: String,
    pub last_seen: DateTime<Utc>,
    /// Most recently reported agent version, when the device has sent at
    /// least one heartbeat.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub agent_version: Option<String>,
    pub interfaces: Vec<LiveDeviceInterface>,
}

/// One captured frame, decoded from ANDF and ready to broadcast.
#[derive(Debug, Clone, Serialize)]
pub struct LiveFrame {
    pub device_id: String,
    pub kind: String,
    pub iface: String,
    pub timestamp_secs: u64,
    pub timestamp_nanos: u64,
    pub network: u8,
    pub frame_type: u8,
    /// Hex-encoded body bytes (the inner ANDF payload — `CAN_Frame`,
    /// `ETH_Frame`, …).
    pub body_hex: String,
    /// Convenience parse of the CAN body when `frame_type == FRAME_TYPE_CAN`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub can: Option<LiveCanFrame>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LiveCanFrame {
    pub arb_id: u32,
    pub extended: bool,
    pub error: bool,
    pub remote: bool,
    pub fd: bool,
    pub received: bool,
    pub brs: bool,
    pub esi: bool,
    pub data_hex: String,
}

#[derive(Debug, Default)]
struct InterfaceState {
    network: Option<u8>,
    last_seen: Option<DateTime<Utc>>,
    frame_count: u64,
}

#[derive(Debug, Default)]
struct DeviceState {
    last_seen: Option<DateTime<Utc>>,
    agent_version: Option<String>,
    /// Keyed by `(kind, iface)`.
    interfaces: BTreeMap<(String, String), InterfaceState>,
    /// Lazily-created broadcast channel used to fan frames out to
    /// websockets subscribed to this device.
    sender: Option<broadcast::Sender<LiveFrame>>,
}

#[derive(Debug, Default)]
struct Registry {
    devices: BTreeMap<String, DeviceState>,
}

#[derive(Debug, Clone)]
pub struct LiveSource {
    inner: Arc<LiveSourceInner>,
}

#[derive(Debug)]
struct LiveSourceInner {
    registry: RwLock<Registry>,
    subject_prefix: String,
}

impl LiveSource {
    /// Connect to NATS and start the background subscriptions. Returns a
    /// handle that HTTP routes can clone freely. If `nats_url` is `None`
    /// the source is "disabled" and serves an empty registry.
    pub async fn start(nats_url: Option<&str>, subject_prefix: &str) -> Result<Self> {
        let inner = Arc::new(LiveSourceInner {
            registry: RwLock::new(Registry::default()),
            subject_prefix: subject_prefix.to_string(),
        });

        let Some(url) = nats_url else {
            log::info!("live source: NATS_URL not set; live capture disabled");
            return Ok(Self { inner });
        };

        let client = async_nats::connect(url)
            .await
            .with_context(|| format!("connect to NATS at {url}"))?;
        log::info!("live source: connected to NATS at {url}");

        // Bus traffic: <prefix>.*.bus.*.*.rx
        let bus_pattern = format!("{}.*.bus.*.*.rx", subject_prefix);
        let mut bus_sub = client
            .subscribe(Subject::from(bus_pattern.clone()))
            .await
            .with_context(|| format!("subscribe to {bus_pattern}"))?;
        log::info!("live source: subscribing to {bus_pattern}");

        // Heartbeats: <prefix>.*.heartbeat
        let hb_pattern = format!("{}.*.heartbeat", subject_prefix);
        let mut hb_sub = client
            .subscribe(Subject::from(hb_pattern.clone()))
            .await
            .with_context(|| format!("subscribe to {hb_pattern}"))?;
        log::info!("live source: subscribing to {hb_pattern}");

        let inner_bus = inner.clone();
        tokio::spawn(async move {
            while let Some(msg) = bus_sub.next().await {
                if let Err(e) = inner_bus.ingest_frame(&msg.subject, &msg.payload).await {
                    log::debug!("live source: dropping frame on {}: {e}", msg.subject);
                }
            }
            log::warn!("live source: bus subscription stream ended");
        });

        let inner_hb = inner.clone();
        tokio::spawn(async move {
            while let Some(msg) = hb_sub.next().await {
                if let Err(e) = inner_hb.ingest_heartbeat(&msg.subject, &msg.payload).await {
                    log::debug!("live source: dropping heartbeat on {}: {e}", msg.subject);
                }
            }
            log::warn!("live source: heartbeat subscription stream ended");
        });

        Ok(Self { inner })
    }

    /// Snapshot of every device and interface observed since startup.
    pub async fn devices(&self) -> Vec<LiveDeviceSnapshot> {
        let reg = self.inner.registry.read().await;
        reg.devices
            .iter()
            .map(|(device_id, state)| LiveDeviceSnapshot {
                device_id: device_id.clone(),
                last_seen: state.last_seen.unwrap_or_else(Utc::now),
                agent_version: state.agent_version.clone(),
                interfaces: state
                    .interfaces
                    .iter()
                    .map(|((kind, iface), iface_state)| LiveDeviceInterface {
                        kind: kind.clone(),
                        iface: iface.clone(),
                        network: iface_state.network,
                        last_seen: iface_state.last_seen.unwrap_or_else(Utc::now),
                        frame_count: iface_state.frame_count,
                    })
                    .collect(),
            })
            .collect()
    }

    /// Subscribe to live decoded frames for one device id. The receiver
    /// returns frames captured by *any* interface on that device; consumers
    /// can filter further by kind/iface client-side.
    ///
    /// Returns `Err` if the device has not been seen yet.
    pub async fn subscribe_device(
        &self,
        device_id: &str,
    ) -> Result<broadcast::Receiver<LiveFrame>> {
        let mut reg = self.inner.registry.write().await;
        let state = reg
            .devices
            .get_mut(device_id)
            .with_context(|| format!("device {device_id} has not been seen yet"))?;
        let sender = state
            .sender
            .get_or_insert_with(|| broadcast::channel(LIVE_BROADCAST_CAPACITY).0);
        Ok(sender.subscribe())
    }
}

#[derive(Debug, Deserialize)]
struct HeartbeatPayload {
    #[serde(default)]
    device_id: Option<String>,
    #[serde(default)]
    agent_version: Option<String>,
    #[serde(default)]
    interfaces: Vec<HeartbeatInterface>,
}

#[derive(Debug, Deserialize)]
struct HeartbeatInterface {
    kind: String,
    iface: String,
    #[serde(default)]
    network: Option<u8>,
}

impl LiveSourceInner {
    async fn ingest_frame(&self, subject: &str, payload: &[u8]) -> Result<()> {
        let (device_id, kind, iface) = parse_bus_subject(subject, &self.subject_prefix)?;
        let header = decode_frame_header(payload)?;
        let body = &payload[FRAME_HEADER_LEN..];

        let now = Utc::now();
        let frame = LiveFrame {
            device_id: device_id.to_string(),
            kind: kind.to_string(),
            iface: iface.to_string(),
            timestamp_secs: header.timestamp_secs,
            timestamp_nanos: header.timestamp_nanos,
            network: header.network,
            frame_type: header.kind,
            body_hex: hex_encode(body),
            can: if header.kind == FRAME_TYPE_CAN {
                decode_can_body(body).ok()
            } else {
                None
            },
        };

        // Update registry + fan-out under one write lock.
        let mut reg = self.registry.write().await;
        let device_state = reg.devices.entry(device_id.to_string()).or_default();
        device_state.last_seen = Some(now);
        let iface_state = device_state
            .interfaces
            .entry((kind.to_string(), iface.to_string()))
            .or_default();
        iface_state.last_seen = Some(now);
        iface_state.network = Some(header.network);
        iface_state.frame_count = iface_state.frame_count.saturating_add(1);

        if let Some(sender) = device_state.sender.as_ref() {
            // Send is best-effort. `Err` only happens when there are no
            // receivers; we don't care.
            let _ = sender.send(frame);
        }

        Ok(())
    }

    async fn ingest_heartbeat(&self, subject: &str, payload: &[u8]) -> Result<()> {
        let device_id_from_subject = parse_heartbeat_subject(subject, &self.subject_prefix)?;
        let parsed: HeartbeatPayload = serde_json::from_slice(payload)
            .with_context(|| format!("invalid heartbeat JSON on {subject}"))?;

        // Trust the subject over the payload for routing — the subject is
        // what NATS authority is enforced against — but use the payload's
        // device_id as a sanity check.
        let device_id = device_id_from_subject;
        if let Some(p) = parsed.device_id.as_deref()
            && p != device_id
        {
            log::warn!(
                "heartbeat subject device_id={device_id} disagrees with payload {p}; using subject"
            );
        }

        let now = Utc::now();
        let mut reg = self.registry.write().await;
        let device_state = reg.devices.entry(device_id.to_string()).or_default();
        device_state.last_seen = Some(now);
        if let Some(v) = parsed.agent_version {
            device_state.agent_version = Some(v);
        }
        for hi in parsed.interfaces {
            let iface_state = device_state
                .interfaces
                .entry((hi.kind, hi.iface))
                .or_default();
            iface_state.last_seen = Some(now);
            if hi.network.is_some() {
                iface_state.network = hi.network;
            }
        }
        Ok(())
    }
}

/// Parse `<prefix>.<device>.bus.<kind>.<iface>.rx` into its components.
fn parse_bus_subject<'a>(
    subject: &'a str,
    prefix: &str,
) -> Result<(&'a str, &'a str, &'a str)> {
    let rest = subject
        .strip_prefix(prefix)
        .and_then(|s| s.strip_prefix('.'))
        .with_context(|| format!("subject {subject} missing prefix {prefix}"))?;
    let parts: Vec<&str> = rest.split('.').collect();
    // Expect: device_id, "bus", kind, iface, "rx"
    if parts.len() != 5 || parts[1] != "bus" || parts[4] != "rx" {
        bail!("unexpected bus subject layout: {subject}");
    }
    Ok((parts[0], parts[2], parts[3]))
}

/// Parse `<prefix>.<device>.heartbeat` into the device id.
fn parse_heartbeat_subject<'a>(subject: &'a str, prefix: &str) -> Result<&'a str> {
    let rest = subject
        .strip_prefix(prefix)
        .and_then(|s| s.strip_prefix('.'))
        .with_context(|| format!("subject {subject} missing prefix {prefix}"))?;
    let parts: Vec<&str> = rest.split('.').collect();
    if parts.len() != 2 || parts[1] != "heartbeat" {
        bail!("unexpected heartbeat subject layout: {subject}");
    }
    Ok(parts[0])
}

#[derive(Debug, Clone, Copy)]
struct FrameHeader {
    timestamp_secs: u64,
    timestamp_nanos: u64,
    kind: u8,
    network: u8,
}

fn decode_frame_header(buf: &[u8]) -> Result<FrameHeader> {
    if buf.len() < FRAME_HEADER_LEN {
        bail!("frame too short ({} bytes)", buf.len());
    }
    let version = buf[0];
    if version != FRAME_VERSION {
        bail!("unsupported frame version {version}");
    }
    let timestamp_secs = u64::from_be_bytes(buf[1..9].try_into().unwrap());
    let timestamp_nanos = u64::from_be_bytes(buf[9..17].try_into().unwrap());
    let kind = buf[17];
    let network = buf[18];
    if !matches!(
        kind,
        FRAME_TYPE_CAN | FRAME_TYPE_LIN | FRAME_TYPE_ETHERNET
    ) {
        // Accept unknown kinds — just won't be CAN-decoded.
    }
    Ok(FrameHeader {
        timestamp_secs,
        timestamp_nanos,
        kind,
        network,
    })
}

fn decode_can_body(body: &[u8]) -> Result<LiveCanFrame> {
    if body.len() < 6 {
        bail!("CAN body too short ({} bytes)", body.len());
    }
    let arb_id = u32::from_be_bytes(body[0..4].try_into().unwrap());
    let flags = body[4];
    let extended = flags & 0b1000_0000 != 0;
    let error = flags & 0b0100_0000 != 0;
    let remote = flags & 0b0010_0000 != 0;
    let fd = flags & 0b0001_0000 != 0;
    let received = flags & 0b0000_1000 != 0;
    let brs = flags & 0b0000_0100 != 0;
    let esi = flags & 0b0000_0010 != 0;
    let data_len = body[5] as usize;
    if body.len() < 6 + data_len {
        bail!(
            "CAN body declares {data_len} data bytes but only {} available",
            body.len() - 6
        );
    }
    Ok(LiveCanFrame {
        arb_id,
        extended,
        error,
        remote,
        fd,
        received,
        brs,
        esi,
        data_hex: hex_encode(&body[6..6 + data_len]),
    })
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_bus_subject() {
        let (device, kind, iface) = parse_bus_subject(
            "netalizer.device.lab-pi-1.bus.can.can0.rx",
            "netalizer.device",
        )
        .unwrap();
        assert_eq!(device, "lab-pi-1");
        assert_eq!(kind, "can");
        assert_eq!(iface, "can0");
    }

    #[test]
    fn parses_heartbeat_subject() {
        let device = parse_heartbeat_subject(
            "netalizer.device.lab-pi-1.heartbeat",
            "netalizer.device",
        )
        .unwrap();
        assert_eq!(device, "lab-pi-1");
    }

    #[test]
    fn rejects_old_subject_layout() {
        assert!(
            parse_bus_subject("netalizer.probe.lab-pi-1.rx.can.can0", "netalizer.device")
                .is_err()
        );
    }

    #[test]
    fn decodes_can_frame() {
        // Build a CAN body: arb_id=0x123, extended=false, fd=true, brs=true,
        // 4 bytes of data 0xdeadbeef.
        let mut body = Vec::new();
        body.extend_from_slice(&0x123u32.to_be_bytes());
        body.push(0b0001_0100); // fd | brs
        body.push(4);
        body.extend_from_slice(&[0xde, 0xad, 0xbe, 0xef]);
        let f = decode_can_body(&body).unwrap();
        assert_eq!(f.arb_id, 0x123);
        assert!(f.fd);
        assert!(f.brs);
        assert!(!f.extended);
        assert_eq!(f.data_hex, "deadbeef");
    }

    #[test]
    fn decodes_frame_header() {
        let mut buf = Vec::new();
        buf.push(FRAME_VERSION);
        buf.extend_from_slice(&1_700_000_000u64.to_be_bytes()); // secs
        buf.extend_from_slice(&123_456_789u64.to_be_bytes()); // nanos
        buf.push(FRAME_TYPE_CAN);
        buf.push(2); // network
        let h = decode_frame_header(&buf).unwrap();
        assert_eq!(h.timestamp_secs, 1_700_000_000);
        assert_eq!(h.timestamp_nanos, 123_456_789);
        assert_eq!(h.kind, FRAME_TYPE_CAN);
        assert_eq!(h.network, 2);
    }
}
