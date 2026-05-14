//! SocketCAN tap. Works on any Linux interface that exposes the CAN-FD
//! socket family (e.g. the Waveshare 2-CH CAN FD HAT's `mcp251xfd` channels).

#![cfg(target_os = "linux")]

use anyhow::{Context, Result};
use async_trait::async_trait;
use futures_util::StreamExt;
use socketcan::{
    CanAnyFrame, CanDataFrame, CanFdFrame, EmbeddedFrame, ExtendedId, Frame, Id, StandardId,
    tokio::CanFdSocket,
};

use crate::andf::{self, CanFrame as AndfCan, FRAME_TYPE_CAN};
use crate::tap::{CapturedFrame, Tap, TapRx, TapTx, now_timespec};

pub struct CanTap {
    iface: String,
    network: u8,
    sock: Option<CanFdSocket>,
}

impl CanTap {
    pub async fn open(iface: &str, network: u8) -> Result<Self> {
        let sock = CanFdSocket::open(iface)
            .with_context(|| format!("failed to open CAN-FD socket on {iface}"))?;
        Ok(Self {
            iface: iface.to_string(),
            network,
            sock: Some(sock),
        })
    }
}

pub struct CanRx {
    iface: String,
    network: u8,
    sock: CanFdSocket,
}

pub struct CanTx {
    sock: CanFdSocket,
}

impl Tap for CanTap {
    type Rx = CanRx;
    type Tx = CanTx;

    fn split(mut self) -> (Self::Rx, Self::Tx) {
        // SocketCAN supports concurrent RX/TX on a single fd, but the tokio
        // wrapper consumes ownership for the Stream impl. Open a second
        // socket for the TX side.
        let rx_sock = self.sock.take().expect("socket missing");
        let tx_sock = CanFdSocket::open(&self.iface).expect("reopen CAN socket for TX");
        (
            CanRx {
                iface: self.iface,
                network: self.network,
                sock: rx_sock,
            },
            CanTx { sock: tx_sock },
        )
    }
}

#[async_trait]
impl TapRx for CanRx {
    fn kind(&self) -> &'static str {
        "can"
    }
    fn iface(&self) -> &str {
        &self.iface
    }
    fn network(&self) -> u8 {
        self.network
    }
    fn frame_type(&self) -> u8 {
        FRAME_TYPE_CAN
    }
    async fn next(&mut self) -> Option<Result<CapturedFrame>> {
        let frame = match self.sock.next().await? {
            Ok(f) => f,
            Err(e) => return Some(Err(e.into())),
        };
        let (arb_id, extended) = match frame.id() {
            Id::Standard(s) => (s.as_raw() as u32, false),
            Id::Extended(e) => (e.as_raw(), true),
        };
        let (error, remote, fd, brs, esi, data) = match &frame {
            CanAnyFrame::Normal(f) => (false, false, false, false, false, f.data().to_vec()),
            CanAnyFrame::Remote(f) => (false, true, false, false, false, f.data().to_vec()),
            CanAnyFrame::Error(f) => (true, false, false, false, false, f.data().to_vec()),
            CanAnyFrame::Fd(f) => (
                false,
                false,
                true,
                f.is_brs(),
                f.is_esi(),
                f.data().to_vec(),
            ),
        };
        let andf_frame = AndfCan {
            arb_id,
            extended,
            error,
            remote,
            fd,
            received: true,
            brs,
            esi,
            data,
        };
        let (sec, nsec) = now_timespec();
        Some(Ok(CapturedFrame {
            timestamp_secs: sec,
            timestamp_nanos: nsec,
            body: andf_frame.encode(),
        }))
    }
}

#[async_trait]
impl TapTx for CanTx {
    async fn send(&mut self, body: &[u8]) -> Result<()> {
        let f = andf::CanFrame::decode(body).context("decode CAN_Frame body")?;

        let id: Id = if f.extended {
            Id::Extended(ExtendedId::new(f.arb_id).context("invalid extended id")?)
        } else {
            Id::Standard(StandardId::new(f.arb_id as u16).context("invalid standard id")?)
        };

        let frame: CanAnyFrame = if f.fd {
            let mut fd = CanFdFrame::new(id, &f.data).context("FD frame too large")?;
            fd.set_brs(f.brs);
            fd.set_esi(f.esi);
            CanAnyFrame::Fd(fd)
        } else if f.remote {
            // Build an RTR via raw constructor — `CanFdSocket::write_frame`
            // accepts CanAnyFrame::Remote.
            let dlc = f.data.len();
            let rf =
                socketcan::CanRemoteFrame::new(id, dlc as u8).context("invalid remote frame")?;
            CanAnyFrame::Remote(rf)
        } else {
            CanAnyFrame::Normal(CanDataFrame::new(id, &f.data).context("invalid data frame")?)
        };

        self.sock.write_frame(frame).await.context("write_frame")?;
        Ok(())
    }
}
