use anyhow::{Context, Result};
use chrono::{TimeZone, Utc};
use mf4_parser::{CanRecord, Record};

pub struct CapturedFrame {
    pub timestamp: String,
    pub frame: Vec<u8>,
}

/// Zstandard magic bytes (little-endian frame magic 0xFD2FB528).
const ZSTD_MAGIC: [u8; 4] = [0x28, 0xB5, 0x2F, 0xFD];

/// Parse an uploaded capture into a stream of frames in the wire format the
/// runtime parser expects.
///
/// Supported inputs:
/// - MF4 (raw)
/// - PCAP / PCAPng with Ethernet or SocketCAN link types
/// - Any of the above wrapped in a Zstandard (`.zst`) frame — auto-detected
///   by magic bytes, decompressed in-memory, then dispatched recursively.
pub fn parse_capture_frames(data: &[u8]) -> Result<Vec<CapturedFrame>> {
    // Auto-decompress zstd-wrapped uploads so `.pcap.zst` / `.mf4.zst` /
    // comma.ai `rlog.zst` (when re-packaged as PCAP) all work without the
    // caller having to pre-process them.
    if data.len() >= ZSTD_MAGIC.len() && data[..ZSTD_MAGIC.len()] == ZSTD_MAGIC {
        let decompressed = zstd::stream::decode_all(data)
            .context("failed to decompress zstd capture upload")?;
        return parse_capture_frames(&decompressed);
    }

    if mf4_parser::is_mf4(data) {
        return Ok(mf4_parser::parse(data)?
            .into_iter()
            .map(|record| match record {
                Record::Ethernet(record) => {
                    build_captured_frame(record.timestamp_nanos, 3, 0, record.frame)
                }
                Record::Can(record) => {
                    build_captured_frame(record.timestamp_nanos, 1, 0, build_can_payload(record))
                }
            })
            .collect());
    }

    let packets = pcap_parser::parse(data)?;

    Ok(packets
        .into_iter()
        .filter_map(|pkt| match pkt.link_type {
            pcap_parser::LinkType::Ethernet => {
                Some(build_captured_frame(pkt.timestamp_nanos(), 3, 0, pkt.data))
            }
            pcap_parser::LinkType::CanSocketcan => socketcan_packet_to_frame(pkt),
            _ => Some(build_captured_frame(pkt.timestamp_nanos(), 0, 0, pkt.data)),
        })
        .collect())
}

/// Convert one `LINKTYPE_CAN_SOCKETCAN` PCAP packet (16-byte classic or
/// 72-byte FD record) into the runtime's CAN frame payload (frame_type=1).
///
/// Mirrors the equivalent helper in `tools/rust/file_reader/src/source.rs`
/// so live and uploaded captures decode identically.
fn socketcan_packet_to_frame(pkt: pcap_parser::Packet) -> Option<CapturedFrame> {
    if pkt.data.len() < 16 {
        return None;
    }

    // SocketCAN classic frames carry the can_id in big-endian. The high bit
    // marks an extended (29-bit) identifier; the lower 29 bits are the id.
    let raw_id = u32::from_be_bytes([pkt.data[0], pkt.data[1], pkt.data[2], pkt.data[3]]);
    let is_extended = (raw_id & 0x8000_0000) != 0;
    let message_id = raw_id & 0x1FFF_FFFF;

    let dlc = pkt.data[4];
    let data_len = (dlc as usize).min(pkt.data.len() - 8);
    let data = &pkt.data[8..8 + data_len];

    let mut flags = 0u8;
    if is_extended {
        flags |= 1 << 7;
    }
    // CAN-FD records are 72 bytes; the flag byte at offset 5 carries
    // FDF/BRS/ESI bits in SocketCAN's wire layout.
    if pkt.data.len() >= 72 {
        let fd_flags = pkt.data[5];
        flags |= 1 << 4; // fd_present
        if fd_flags & 0x01 != 0 {
            flags |= 1 << 2; // BRS
        }
        if fd_flags & 0x02 != 0 {
            flags |= 1 << 1; // ESI
        }
    }

    let mut payload = Vec::with_capacity(6 + data.len());
    payload.extend_from_slice(&message_id.to_be_bytes());
    payload.push(flags);
    payload.push(dlc);
    payload.extend_from_slice(data);

    Some(build_captured_frame(pkt.timestamp_nanos(), 1, 0, payload))
}

fn build_captured_frame(
    timestamp_nanos: u64,
    frame_type: u8,
    network: u8,
    payload: Vec<u8>,
) -> CapturedFrame {
    let ts_secs = timestamp_nanos / 1_000_000_000;
    let ts_sub = timestamp_nanos % 1_000_000_000;
    let timestamp = Utc
        .timestamp_opt(ts_secs as i64, ts_sub as u32)
        .single()
        .map(|dt| dt.to_rfc3339())
        .unwrap_or_else(|| Utc::now().to_rfc3339());

    let mut frame = Vec::with_capacity(19 + payload.len());
    frame.push(1);
    frame.extend_from_slice(&ts_secs.to_be_bytes());
    frame.extend_from_slice(&ts_sub.to_be_bytes());
    frame.push(frame_type);
    frame.push(network);
    frame.extend_from_slice(&payload);

    CapturedFrame { timestamp, frame }
}

fn build_can_payload(record: CanRecord) -> Vec<u8> {
    let mut payload = Vec::with_capacity(6 + record.data.len());
    payload.extend_from_slice(&record.message_id.to_be_bytes());

    let mut flags = 0u8;
    if record.is_extended {
        flags |= 1 << 7;
    }
    if record.fd_flags.is_some() {
        flags |= 1 << 4;
    }
    if record.fd_flags.unwrap_or_default() & 0x01 != 0 {
        flags |= 1 << 2;
    }
    if record.fd_flags.unwrap_or_default() & 0x02 != 0 {
        flags |= 1 << 1;
    }

    payload.push(flags);
    payload.push(record.dlc);
    payload.extend_from_slice(&record.data);
    payload
}
