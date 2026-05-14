//! Ethernet tap via libpcap.
//!
//! Captures full Layer-2 frames in promiscuous mode and (unless the agent is
//! in read-only mode) injects raw frames received on the TX subject.
//!
//! Requires `CAP_NET_RAW` and `CAP_NET_ADMIN` on Linux.

#![cfg(target_os = "linux")]

use anyhow::{Context, Result};
use async_trait::async_trait;
use std::sync::Arc;
use tokio::sync::Mutex;
use tokio::sync::mpsc;

use crate::andf::FRAME_TYPE_ETHERNET;
use crate::tap::{CapturedFrame, Tap, TapRx, TapTx};

/// `EthernetMeta.fcs_present` — bit 7 of the meta byte. Set when the
/// trailing 4 bytes of the L2 frame are the original 802.3 FCS. libpcap on
/// Linux strips it, so the agent always emits this as 0; we still honour it
/// on TX in case an upstream injector supplies one.
const ETH_META_FCS_PRESENT: u8 = 0b1000_0000;

pub struct EthTap {
    iface: String,
    network: u8,
    cap: Arc<Mutex<pcap::Capture<pcap::Active>>>,
}

impl EthTap {
    pub async fn open(iface: &str, network: u8) -> Result<Self> {
        let iface_name = iface.to_string();
        let cap = tokio::task::spawn_blocking(move || -> Result<pcap::Capture<pcap::Active>> {
            let cap = pcap::Capture::from_device(iface_name.as_str())
                .with_context(|| format!("pcap: device {iface_name}"))?
                .promisc(true)
                .immediate_mode(true)
                .snaplen(65535)
                .timeout(100)
                .open()
                .with_context(|| format!("pcap: open {iface_name}"))?;
            Ok(cap)
        })
        .await
        .context("pcap open task panicked")??;

        Ok(Self {
            iface: iface.to_string(),
            network,
            cap: Arc::new(Mutex::new(cap)),
        })
    }
}

pub struct EthRx {
    iface: String,
    network: u8,
    rx: mpsc::Receiver<Result<CapturedFrame>>,
    _join: tokio::task::JoinHandle<()>,
}

pub struct EthTx {
    cap: Arc<Mutex<pcap::Capture<pcap::Active>>>,
}

impl Tap for EthTap {
    type Rx = EthRx;
    type Tx = EthTx;

    fn split(self) -> (Self::Rx, Self::Tx) {
        let (tx, rx) = mpsc::channel::<Result<CapturedFrame>>(1024);
        let cap = self.cap.clone();
        let iface = self.iface.clone();

        // Blocking capture task. Holding the mutex during `next_packet`
        // serializes RX/TX on the same pcap handle, which libpcap requires.
        let join = tokio::task::spawn_blocking(move || {
            loop {
                let item = {
                    let mut guard = cap.blocking_lock();
                    match guard.next_packet() {
                        Ok(pkt) => {
                            // libpcap on Linux delivers L2 frames without
                            // the 802.3 FCS — emit an EthernetMeta byte of
                            // 0 so decoders know not to expect a trailing
                            // CRC.
                            let mut body = Vec::with_capacity(1 + pkt.data.len());
                            body.push(0u8); // EthernetMeta: fcs_present=0
                            body.extend_from_slice(pkt.data);
                            Ok(CapturedFrame {
                                timestamp_secs: pkt.header.ts.tv_sec as u64,
                                timestamp_nanos: (pkt.header.ts.tv_usec as u64) * 1_000,
                                body,
                            })
                        }
                        Err(pcap::Error::TimeoutExpired) => continue,
                        Err(e) => Err(anyhow::anyhow!("pcap: {e}")),
                    }
                };
                if tx.blocking_send(item).is_err() {
                    break;
                }
            }
            log::debug!("eth pcap thread exiting");
        });

        (
            EthRx {
                iface,
                network: self.network,
                rx,
                _join: join,
            },
            EthTx { cap: self.cap },
        )
    }
}

#[async_trait]
impl TapRx for EthRx {
    fn kind(&self) -> &'static str {
        "eth"
    }
    fn iface(&self) -> &str {
        &self.iface
    }
    fn network(&self) -> u8 {
        self.network
    }
    fn frame_type(&self) -> u8 {
        FRAME_TYPE_ETHERNET
    }
    async fn next(&mut self) -> Option<Result<CapturedFrame>> {
        self.rx.recv().await
    }
}

#[async_trait]
impl TapTx for EthTx {
    async fn send(&mut self, body: &[u8]) -> Result<()> {
        // Body = ETH_Frame: [EthernetMeta:u8] [L2 frame] [optional FCS].
        // Strip meta and any trailing FCS before handing the raw L2 frame
        // to libpcap.
        if body.is_empty() {
            anyhow::bail!("ethernet body missing meta byte");
        }
        let meta = body[0];
        let mut l2 = &body[1..];
        if meta & ETH_META_FCS_PRESENT != 0 {
            if l2.len() < 4 {
                anyhow::bail!("ethernet body claims FCS present but is too short");
            }
            l2 = &l2[..l2.len() - 4];
        }
        let bytes = l2.to_vec();
        let cap = self.cap.clone();
        tokio::task::spawn_blocking(move || -> Result<()> {
            let mut guard = cap.blocking_lock();
            guard.sendpacket(bytes.as_slice()).context("sendpacket")?;
            Ok(())
        })
        .await
        .context("send task panicked")??;
        Ok(())
    }
}
