use anyhow::Result;
use chrono::{TimeZone, Utc};
use mf4_parser::{CanRecord, Record};

pub struct CapturedFrame {
    pub timestamp: String,
    pub frame: Vec<u8>,
}

pub fn parse_capture_frames(data: &[u8]) -> Result<Vec<CapturedFrame>> {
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
        .map(|pkt| {
            let ts_nanos = pkt.timestamp_nanos();
            let frame_type: u8 = match pkt.link_type {
                pcap_parser::LinkType::Ethernet => 3,
                _ => 0,
            };

            build_captured_frame(ts_nanos, frame_type, 0, pkt.data)
        })
        .collect())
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
