//! ANDF binary frame encoder/decoder.
//!
//! Implements the wire format described by `data/andf-files/frame.yml`,
//! `data/andf-files/can/can.yml`, and `data/andf-files/ethernet/ethernet.yml`.
//!
//! All multi-byte integers are big-endian, all bit fields are MSB-first
//! within their byte (the ANDF default).
//!
//! ## Frame envelope (19 bytes header + payload)
//!
//! ```text
//!  0:        version           u8   (currently [`FRAME_VERSION`])
//!  1..9:     timestamp.seconds u64  big-endian
//!  9..17:    timestamp.nanos   u64  big-endian
//!  17:       type              u8   1=CAN, 2=LIN, 3=Ethernet
//!  18:       network           u8   probe-local interface index
//!  19..:     payload                kind-specific
//! ```
//!
//! ## CAN payload (6 bytes header + data)
//!
//! ```text
//!  0..4:     arb_id            u32 big-endian (29-bit IDs use the low bits)
//!  4:        flags             u8  MSB-first:
//!              bit 7 extended    bit 6 error      bit 5 remote
//!              bit 4 fd          bit 3 received   bit 2 brs
//!              bit 1 esi         bit 0 reserved (must be 0)
//!  5:        data_length       u8  payload length in **bytes**
//!  6..:      data
//! ```
//!
//! ## Ethernet payload (`ETH_Frame`)
//!
//! ```text
//!  0       EthernetMeta (1 byte today, reserved bits leave room to grow)
//!            bit 7 fcs_present   bits 6..0 reserved (must be 0)
//!  1..     L2 Ethernet frame: dst_mac (6) | src_mac (6) | ethertype (2) |
//!          l2_payload [ | fcs (4) iff meta.fcs_present ]
//! ```
//!
//! Splitting capture metadata from the on-wire frame keeps the `Ethernet`
//! ANDF decoding a pure mirror of IEEE 802.3 — capture-time facts that
//! aren't part of Ethernet itself (FCS-presence today; future: link speed,
//! capture direction, VLAN-stripped flag, …) live in `EthernetMeta`.
//!
//! The `fcs_present` flag exists because pcap (`DLT_EN10MB`) does not
//! specify whether the trailing 32-bit Ethernet FCS is included — it
//! depends on the capture source. libpcap on Linux strips it; hardware
//! taps and many MF4 ETH_Frame producers keep it.

// Most of this module is only consumed by the Linux-only `tap::can` and
// `tap::eth` modules; suppress dead-code warnings on macOS dev builds.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use anyhow::{Result, bail, ensure};

pub const FRAME_VERSION: u8 = 1;

pub const FRAME_TYPE_UNKNOWN: u8 = 0;
pub const FRAME_TYPE_CAN: u8 = 1;
pub const FRAME_TYPE_LIN: u8 = 2;
pub const FRAME_TYPE_ETHERNET: u8 = 3;

pub const FRAME_HEADER_LEN: usize = 1 + 8 + 8 + 1 + 1; // 19
pub const CAN_HEADER_LEN: usize = 4 + 1 + 1; // 6

#[derive(Debug, Clone, Copy)]
pub struct FrameHeader {
    pub timestamp_secs: u64,
    pub timestamp_nanos: u64,
    pub kind: u8,
    pub network: u8,
}

/// Append the 19-byte ANDF Frame envelope around `payload` into `buf`.
pub fn encode_frame_into(buf: &mut Vec<u8>, hdr: &FrameHeader, payload: &[u8]) {
    buf.reserve(FRAME_HEADER_LEN + payload.len());
    buf.push(FRAME_VERSION);
    buf.extend_from_slice(&hdr.timestamp_secs.to_be_bytes());
    buf.extend_from_slice(&hdr.timestamp_nanos.to_be_bytes());
    buf.push(hdr.kind);
    buf.push(hdr.network);
    buf.extend_from_slice(payload);
}

/// Allocate and return an ANDF Frame.
pub fn encode_frame(hdr: &FrameHeader, payload: &[u8]) -> Vec<u8> {
    let mut buf = Vec::with_capacity(FRAME_HEADER_LEN + payload.len());
    encode_frame_into(&mut buf, hdr, payload);
    buf
}

/// Parse an ANDF Frame. Returns the header and a slice into `buf` for the body.
pub fn decode_frame(buf: &[u8]) -> Result<(FrameHeader, &[u8])> {
    ensure!(
        buf.len() >= FRAME_HEADER_LEN,
        "ANDF frame too short ({} < {})",
        buf.len(),
        FRAME_HEADER_LEN
    );
    let version = buf[0];
    if version != FRAME_VERSION {
        bail!("unsupported ANDF frame version {version}");
    }
    let timestamp_secs = u64::from_be_bytes(buf[1..9].try_into().unwrap());
    let timestamp_nanos = u64::from_be_bytes(buf[9..17].try_into().unwrap());
    let kind = buf[17];
    let network = buf[18];
    Ok((
        FrameHeader {
            timestamp_secs,
            timestamp_nanos,
            kind,
            network,
        },
        &buf[FRAME_HEADER_LEN..],
    ))
}

#[derive(Debug, Clone)]
pub struct CanFrame {
    pub arb_id: u32,
    pub extended: bool,
    pub error: bool,
    pub remote: bool,
    pub fd: bool,
    /// True for received frames; false for echoes of locally-injected frames.
    pub received: bool,
    pub brs: bool,
    pub esi: bool,
    pub data: Vec<u8>,
}

impl CanFrame {
    /// Encode as a CAN_Frame body (no Frame envelope).
    pub fn encode(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(CAN_HEADER_LEN + self.data.len());
        buf.extend_from_slice(&self.arb_id.to_be_bytes());
        let flags: u8 = (u8::from(self.extended) << 7)
            | (u8::from(self.error) << 6)
            | (u8::from(self.remote) << 5)
            | (u8::from(self.fd) << 4)
            | (u8::from(self.received) << 3)
            | (u8::from(self.brs) << 2)
            | (u8::from(self.esi) << 1);
        buf.push(flags);
        // CAN payloads are bounded (8 classic, 64 FD); the cast is safe.
        buf.push(self.data.len() as u8);
        buf.extend_from_slice(&self.data);
        buf
    }

    /// Decode a CAN_Frame body (the bytes inside `Frame.payload`).
    pub fn decode(buf: &[u8]) -> Result<Self> {
        ensure!(
            buf.len() >= CAN_HEADER_LEN,
            "CAN body too short ({} < {})",
            buf.len(),
            CAN_HEADER_LEN
        );
        let arb_id = u32::from_be_bytes(buf[0..4].try_into().unwrap());
        let flags = buf[4];
        let dlc = buf[5] as usize;
        ensure!(
            buf.len() >= CAN_HEADER_LEN + dlc,
            "CAN data shorter than data_length ({} < {})",
            buf.len() - CAN_HEADER_LEN,
            dlc
        );
        Ok(Self {
            arb_id,
            extended: flags & 0b1000_0000 != 0,
            error: flags & 0b0100_0000 != 0,
            remote: flags & 0b0010_0000 != 0,
            fd: flags & 0b0001_0000 != 0,
            received: flags & 0b0000_1000 != 0,
            brs: flags & 0b0000_0100 != 0,
            esi: flags & 0b0000_0010 != 0,
            data: buf[CAN_HEADER_LEN..CAN_HEADER_LEN + dlc].to_vec(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_roundtrip() {
        let hdr = FrameHeader {
            timestamp_secs: 0x0102_0304_0506_0708,
            timestamp_nanos: 0x1112_1314_1516_1718,
            kind: FRAME_TYPE_CAN,
            network: 7,
        };
        let body = b"hello";
        let bytes = encode_frame(&hdr, body);
        assert_eq!(bytes[0], FRAME_VERSION);
        assert_eq!(&bytes[1..9], &hdr.timestamp_secs.to_be_bytes());
        assert_eq!(&bytes[9..17], &hdr.timestamp_nanos.to_be_bytes());
        assert_eq!(bytes[17], hdr.kind);
        assert_eq!(bytes[18], hdr.network);
        assert_eq!(&bytes[FRAME_HEADER_LEN..], body);
        let (decoded_hdr, decoded_body) = decode_frame(&bytes).unwrap();
        assert_eq!(decoded_hdr.timestamp_secs, hdr.timestamp_secs);
        assert_eq!(decoded_hdr.timestamp_nanos, hdr.timestamp_nanos);
        assert_eq!(decoded_hdr.kind, hdr.kind);
        assert_eq!(decoded_hdr.network, hdr.network);
        assert_eq!(decoded_body, body);
    }

    #[test]
    fn can_roundtrip_classic() {
        let f = CanFrame {
            arb_id: 0x123,
            extended: false,
            error: false,
            remote: false,
            fd: false,
            received: true,
            brs: false,
            esi: false,
            data: vec![0xDE, 0xAD, 0xBE, 0xEF],
        };
        let bytes = f.encode();
        // arb_id big-endian
        assert_eq!(&bytes[0..4], &[0x00, 0x00, 0x01, 0x23]);
        // received flag is bit 3
        assert_eq!(bytes[4], 0b0000_1000);
        assert_eq!(bytes[5], 4);
        let d = CanFrame::decode(&bytes).unwrap();
        assert_eq!(d.arb_id, f.arb_id);
        assert!(d.received);
        assert_eq!(d.data, f.data);
    }

    #[test]
    fn can_flags_roundtrip_fd() {
        let f = CanFrame {
            arb_id: 0x1FFF_FFFF,
            extended: true,
            error: false,
            remote: false,
            fd: true,
            received: false,
            brs: true,
            esi: true,
            data: vec![0; 64],
        };
        let bytes = f.encode();
        // extended | fd | brs | esi = 0b1001_0110
        assert_eq!(bytes[4], 0b1001_0110);
        assert_eq!(bytes[5], 64);
        let d = CanFrame::decode(&bytes).unwrap();
        assert!(d.extended && d.fd && d.brs && d.esi);
        assert!(!d.received && !d.error && !d.remote);
        assert_eq!(d.arb_id, 0x1FFF_FFFF);
    }
}
