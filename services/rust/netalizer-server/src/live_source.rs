//! In-memory registry of live Netalizer Devices, fed by NATS.
//!
//! The device agent publishes two kinds of messages under
//! `<prefix>.devices.<agent_id>.*`:
//!
//! - `*.heartbeat`: periodic JSON [`HeartbeatPayload`] describing the agent
//!   and its currently advertised interfaces.
//! - `*.frames.<kind>.<iface>`: one JSON [`LiveFramePayload`] per captured
//!   frame on a given interface.
//!
//! This module keeps the most recent snapshot per device in memory so the
//! HTTP API can answer `/devices` quickly, and exposes a tokio broadcast
//! channel per device so the WebSocket endpoint can stream incoming frames
//! to subscribed clients without re-hitting NATS for each connection.
//!
//! All state is best-effort and resets when the server restarts.

use std::collections::HashMap;
use std::sync::Arc;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use tokio::sync::{Mutex, broadcast};

/// Per-interface live status. Mirrored to `DeviceLiveInterfaceDto`.
#[derive(Debug, Clone, Serialize)]
pub struct LiveInterfaceSnapshot {
    pub kind: String,
    pub iface: String,
    pub network: Option<u8>,
    pub last_seen: DateTime<Utc>,
    pub frame_count: u64,
}

/// In-memory snapshot of a single device. Mirrors `DeviceLiveStateDto`.
#[derive(Debug, Clone, Serialize)]
pub struct LiveDeviceSnapshot {
    pub device_id: String,
    pub last_seen: DateTime<Utc>,
    pub agent_version: Option<String>,
    pub interfaces: Vec<LiveInterfaceSnapshot>,
}

/// One live frame, broadcast on the per-device channel and serialized
/// directly to WebSocket clients.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveFrame {
    pub kind: String,
    pub iface: String,
    #[serde(default)]
    pub network: Option<u8>,
    pub timestamp: DateTime<Utc>,
    /// Raw frame payload (hex-encoded by the agent for transport safety).
    #[serde(default)]
    pub data_hex: String,
    /// Optional decoded CAN/Ethernet fields. Kept as a generic JSON value so
    /// the device agent can extend the schema without churning the server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meta: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct HeartbeatInterface {
    kind: String,
    iface: String,
    #[serde(default)]
    network: Option<u8>,
    #[serde(default)]
    frame_count: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct HeartbeatPayload {
    #[serde(default)]
    agent_version: Option<String>,
    #[serde(default)]
    interfaces: Vec<HeartbeatInterface>,
}

const FRAME_BROADCAST_CAPACITY: usize = 256;

#[derive(Debug)]
struct DeviceEntry {
    snapshot: LiveDeviceSnapshot,
    sender: broadcast::Sender<LiveFrame>,
}

impl DeviceEntry {
    fn new(device_id: String) -> Self {
        let (tx, _) = broadcast::channel(FRAME_BROADCAST_CAPACITY);
        Self {
            snapshot: LiveDeviceSnapshot {
                device_id,
                last_seen: Utc::now(),
                agent_version: None,
                interfaces: Vec::new(),
            },
            sender: tx,
        }
    }
}

#[derive(Debug, Default)]
struct Inner {
    devices: HashMap<String, DeviceEntry>,
}

/// Public handle held by `AppState`. Cheap to clone.
#[derive(Debug, Clone)]
pub struct LiveSource {
    inner: Arc<Mutex<Inner>>,
}

impl LiveSource {
    /// Connect to NATS (if `nats_url` is provided) and start background
    /// tasks consuming heartbeats + frames under `<prefix>.devices.>`.
    ///
    /// When `nats_url` is `None`, the registry stays empty and all reads
    /// return empty snapshots. This keeps local dev / test runs working
    /// without a live NATS connection.
    pub async fn start(nats_url: Option<&str>, subject_prefix: &str) -> Result<Self> {
        let source = Self {
            inner: Arc::new(Mutex::new(Inner::default())),
        };

        let Some(url) = nats_url else {
            log::info!("live_source: no NATS_URL configured; live device data disabled");
            return Ok(source);
        };

        let client = async_nats::connect(url)
            .await
            .with_context(|| format!("failed to connect to NATS at {url}"))?;

        let prefix = subject_prefix.trim_end_matches('.').to_string();
        let heartbeat_subject = format!("{prefix}.devices.*.heartbeat");
        let frames_subject = format!("{prefix}.devices.*.frames.>");

        spawn_subscription(
            client.clone(),
            heartbeat_subject,
            source.clone(),
            handle_heartbeat,
        )
        .await?;

        spawn_subscription(client, frames_subject, source.clone(), handle_frame).await?;

        Ok(source)
    }

    /// Snapshot of every currently known device. Cheap copy of in-memory
    /// state; safe to call from request handlers.
    pub async fn devices(&self) -> Vec<LiveDeviceSnapshot> {
        let inner = self.inner.lock().await;
        inner
            .devices
            .values()
            .map(|entry| entry.snapshot.clone())
            .collect()
    }

    /// Subscribe to the per-device frame stream. Returns an error when the
    /// device has not been seen yet (so we don't allocate a channel for
    /// devices that may never connect).
    pub async fn subscribe_device(
        &self,
        agent_id: &str,
    ) -> Result<broadcast::Receiver<LiveFrame>> {
        let inner = self.inner.lock().await;
        let entry = inner
            .devices
            .get(agent_id)
            .with_context(|| format!("device {agent_id:?} has not connected yet"))?;
        Ok(entry.sender.subscribe())
    }
}

// ---------------------------------------------------------------------------
// NATS plumbing
// ---------------------------------------------------------------------------

async fn spawn_subscription<F>(
    client: async_nats::Client,
    subject: String,
    source: LiveSource,
    handler: F,
) -> Result<()>
where
    F: Fn(LiveSource, async_nats::Message) + Send + Sync + 'static,
{
    let mut subscriber = client
        .subscribe(subject.clone())
        .await
        .with_context(|| format!("failed to subscribe to NATS subject {subject}"))?;

    tokio::spawn(async move {
        while let Some(msg) = subscriber.next().await {
            handler(source.clone(), msg);
        }
        log::warn!("live_source: subscription on {subject} ended");
    });

    Ok(())
}

fn extract_device_id(subject: &str) -> Option<&str> {
    // Expected layouts:
    //   <prefix>.devices.<agent_id>.heartbeat
    //   <prefix>.devices.<agent_id>.frames.<kind>.<iface>
    let mut parts = subject.split('.').collect::<Vec<_>>();
    while let Some(part) = parts.first() {
        if *part == "devices" {
            break;
        }
        parts.remove(0);
    }
    if parts.first().copied() != Some("devices") {
        return None;
    }
    parts.get(1).copied()
}

fn handle_heartbeat(source: LiveSource, msg: async_nats::Message) {
    let Some(device_id) = extract_device_id(msg.subject.as_str()).map(str::to_string) else {
        return;
    };
    let payload: HeartbeatPayload = match serde_json::from_slice(&msg.payload) {
        Ok(p) => p,
        Err(err) => {
            log::warn!("live_source: invalid heartbeat for {device_id}: {err}");
            return;
        }
    };

    tokio::spawn(async move {
        let mut inner = source.inner.lock().await;
        let entry = inner
            .devices
            .entry(device_id.clone())
            .or_insert_with(|| DeviceEntry::new(device_id.clone()));
        let now = Utc::now();
        entry.snapshot.last_seen = now;
        entry.snapshot.agent_version = payload.agent_version;
        entry.snapshot.interfaces = payload
            .interfaces
            .into_iter()
            .map(|iface| LiveInterfaceSnapshot {
                kind: iface.kind,
                iface: iface.iface,
                network: iface.network,
                last_seen: now,
                frame_count: iface.frame_count.unwrap_or(0),
            })
            .collect();
    });
}

fn handle_frame(source: LiveSource, msg: async_nats::Message) {
    let Some(device_id) = extract_device_id(msg.subject.as_str()).map(str::to_string) else {
        return;
    };
    let frame: LiveFrame = match serde_json::from_slice(&msg.payload) {
        Ok(f) => f,
        Err(err) => {
            log::warn!("live_source: invalid frame for {device_id}: {err}");
            return;
        }
    };

    tokio::spawn(async move {
        let mut inner = source.inner.lock().await;
        let entry = inner
            .devices
            .entry(device_id.clone())
            .or_insert_with(|| DeviceEntry::new(device_id.clone()));

        let now = Utc::now();
        entry.snapshot.last_seen = now;

        let iface_match = entry
            .snapshot
            .interfaces
            .iter_mut()
            .find(|i| i.kind == frame.kind && i.iface == frame.iface);
        if let Some(iface) = iface_match {
            iface.last_seen = now;
            iface.frame_count = iface.frame_count.saturating_add(1);
            if iface.network.is_none() {
                iface.network = frame.network;
            }
        } else {
            entry.snapshot.interfaces.push(LiveInterfaceSnapshot {
                kind: frame.kind.clone(),
                iface: frame.iface.clone(),
                network: frame.network,
                last_seen: now,
                frame_count: 1,
            });
        }

        // Best-effort broadcast. Lagging subscribers handle their own errors.
        let _ = entry.sender.send(frame);
    });
}
