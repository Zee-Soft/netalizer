use anyhow::Result;
use chrono::{TimeZone, Utc};

pub struct CapturedFrame {
    pub timestamp: String,
    pub frame: Vec<u8>,
}

pub fn parse_pcap_frames(data: &[u8]) -> Result<Vec<CapturedFrame>> {
    let packets = pcap_parser::parse(data)?;

    Ok(packets
        .into_iter()
        .map(|pkt| {
            let ts_nanos = pkt.timestamp_nanos();
            let ts_secs = ts_nanos / 1_000_000_000;
            let ts_sub = ts_nanos % 1_000_000_000;
            let timestamp = Utc
                .timestamp_opt(ts_secs as i64, ts_sub as u32)
                .single()
                .map(|dt| dt.to_rfc3339())
                .unwrap_or_else(|| Utc::now().to_rfc3339());

            let frame_type: u8 = match pkt.link_type {
                pcap_parser::LinkType::Ethernet => 2,
                _ => 255,
            };

            let mut frame = Vec::with_capacity(19 + pkt.data.len());
            frame.push(1);
            frame.extend_from_slice(&(ts_secs as u64).to_le_bytes());
            frame.extend_from_slice(&ts_sub.to_le_bytes());
            frame.push(frame_type);
            frame.push(0);
            frame.extend_from_slice(&pkt.data);

            CapturedFrame { timestamp, frame }
        })
        .collect())
}
