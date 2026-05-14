//! Generic tap abstraction. A *tap* is one network interface that the agent
//! captures from and (optionally) injects into. New hardware types are added
//! by writing a new submodule here that implements [`Tap`].
//!
//! Wire format on NATS is the **ANDF Frame** binary envelope (see
//! [`crate::andf`]). Taps work in terms of the inner *body* bytes (CAN_Frame,
//! raw L2 ethernet, …); the [`rx_loop`] / [`tx_loop`] functions handle
//! wrapping and unwrapping the envelope.

use anyhow::{Context, Result};
use async_trait::async_trait;

use crate::TapCtx;
use crate::andf::{self, FrameHeader};

#[cfg(target_os = "linux")]
pub mod can;
#[cfg(target_os = "linux")]
pub mod eth;

#[cfg(not(target_os = "linux"))]
pub mod can {
    use super::{CapturedFrame, Tap, TapRx, TapTx};
    use anyhow::{Result, bail};
    use async_trait::async_trait;

    pub struct CanTap;
    pub struct CanRx;
    pub struct CanTx;
    impl CanTap {
        pub async fn open(_iface: &str, _network: u8) -> Result<Self> {
            bail!("CAN taps are only supported on Linux")
        }
    }
    impl Tap for CanTap {
        type Rx = CanRx;
        type Tx = CanTx;
        fn split(self) -> (Self::Rx, Self::Tx) {
            (CanRx, CanTx)
        }
    }
    #[async_trait]
    impl TapRx for CanRx {
        fn kind(&self) -> &'static str {
            "can"
        }
        fn iface(&self) -> &str {
            ""
        }
        fn network(&self) -> u8 {
            0
        }
        fn frame_type(&self) -> u8 {
            crate::andf::FRAME_TYPE_CAN
        }
        async fn next(&mut self) -> Option<Result<CapturedFrame>> {
            None
        }
    }
    #[async_trait]
    impl TapTx for CanTx {
        async fn send(&mut self, _: &[u8]) -> Result<()> {
            Ok(())
        }
    }
}

#[cfg(not(target_os = "linux"))]
pub mod eth {
    use super::{CapturedFrame, Tap, TapRx, TapTx};
    use anyhow::{Result, bail};
    use async_trait::async_trait;

    pub struct EthTap;
    pub struct EthRx;
    pub struct EthTx;
    impl EthTap {
        pub async fn open(_iface: &str, _network: u8) -> Result<Self> {
            bail!("Ethernet taps are only supported on Linux")
        }
    }
    impl Tap for EthTap {
        type Rx = EthRx;
        type Tx = EthTx;
        fn split(self) -> (Self::Rx, Self::Tx) {
            (EthRx, EthTx)
        }
    }
    #[async_trait]
    impl TapRx for EthRx {
        fn kind(&self) -> &'static str {
            "eth"
        }
        fn iface(&self) -> &str {
            ""
        }
        fn network(&self) -> u8 {
            0
        }
        fn frame_type(&self) -> u8 {
            crate::andf::FRAME_TYPE_ETHERNET
        }
        async fn next(&mut self) -> Option<Result<CapturedFrame>> {
            None
        }
    }
    #[async_trait]
    impl TapTx for EthTx {
        async fn send(&mut self, _: &[u8]) -> Result<()> {
            Ok(())
        }
    }
}

/// One frame captured off the wire. `body` is the kind-specific bytes that
/// will be placed inside the ANDF Frame envelope (CAN_Frame for CAN, raw L2
/// for Ethernet).
#[derive(Debug, Clone)]
pub struct CapturedFrame {
    pub timestamp_secs: u64,
    pub timestamp_nanos: u64,
    pub body: Vec<u8>,
}

#[async_trait]
pub trait TapRx: Send {
    fn kind(&self) -> &'static str;
    fn iface(&self) -> &str;
    fn network(&self) -> u8;
    /// ANDF frame `type` value (`FRAME_TYPE_CAN`, `FRAME_TYPE_ETHERNET`, …).
    fn frame_type(&self) -> u8;
    async fn next(&mut self) -> Option<Result<CapturedFrame>>;
}

#[async_trait]
pub trait TapTx: Send {
    /// Inject one ANDF body. The frame envelope has already been stripped.
    async fn send(&mut self, body: &[u8]) -> Result<()>;
}

pub trait Tap: Send {
    type Rx: TapRx + 'static;
    type Tx: TapTx + 'static;
    fn split(self) -> (Self::Rx, Self::Tx);
}

/// Pump captured frames from a tap onto NATS.
pub(crate) async fn rx_loop<R: TapRx>(
    ctx: TapCtx,
    kind: &'static str,
    iface: String,
    mut rx: R,
) -> Result<()> {
    let subject = ctx.rx_subject(kind, &iface);
    let frame_type = rx.frame_type();
    let network = rx.network();
    log::info!("[{kind}/{iface}] RX -> {subject} (network={network})");

    let mut scratch: Vec<u8> = Vec::with_capacity(256);

    while let Some(item) = rx.next().await {
        let frame = match item {
            Ok(f) => f,
            Err(e) => {
                log::warn!("[{kind}/{iface}] read error: {e}");
                continue;
            }
        };

        scratch.clear();
        andf::encode_frame_into(
            &mut scratch,
            &FrameHeader {
                timestamp_secs: frame.timestamp_secs,
                timestamp_nanos: frame.timestamp_nanos,
                kind: frame_type,
                network,
            },
            &frame.body,
        );

        if let Err(e) = ctx
            .nats
            .publish(subject.clone(), scratch.clone().into())
            .await
        {
            log::warn!("[{kind}/{iface}] publish error: {e}");
        }
    }

    log::warn!("[{kind}/{iface}] RX stream closed");
    Ok(())
}

/// Pump frames from a NATS subject onto the tap.
pub(crate) async fn tx_loop<T: TapTx>(
    ctx: TapCtx,
    kind: &'static str,
    iface: String,
    expected_frame_type: u8,
    mut tx: T,
) -> Result<()> {
    use futures_util::StreamExt;
    let subject = ctx.tx_subject(kind, &iface);
    let mut sub = ctx
        .nats
        .subscribe(subject.clone())
        .await
        .with_context(|| format!("subscribe {subject}"))?;
    log::info!("[{kind}/{iface}] TX <- {subject}");

    while let Some(msg) = sub.next().await {
        let body = match andf::decode_frame(&msg.payload) {
            Ok((hdr, body)) => {
                if hdr.kind != expected_frame_type {
                    log::warn!(
                        "[{kind}/{iface}] dropping frame with type={} (expected {})",
                        hdr.kind,
                        expected_frame_type
                    );
                    continue;
                }
                body
            }
            Err(e) => {
                log::warn!("[{kind}/{iface}] bad TX payload: {e}");
                continue;
            }
        };

        if let Err(e) = tx.send(body).await {
            log::warn!("[{kind}/{iface}] write error: {e}");
        }
    }
    Ok(())
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn now_timespec() -> (u64, u64) {
    use std::time::{SystemTime, UNIX_EPOCH};
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => (d.as_secs(), d.subsec_nanos() as u64),
        Err(_) => (0, 0),
    }
}
