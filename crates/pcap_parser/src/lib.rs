mod endian;
pub mod error;
pub mod link_type;
pub mod packet;
pub mod pcap;
pub mod pcapng;

use error::PcapError;

pub use link_type::LinkType;
pub use packet::Packet;
pub use pcap::{PcapFile, PcapHeader, PcapReader};
pub use pcapng::PcapNgFile;

/// Parse a capture file (auto-detecting PCAP vs PCAP-NG) and return all packets.
pub fn parse(data: &[u8]) -> Result<Vec<Packet>, PcapError> {
  if pcapng::is_pcapng(data) {
    let file = pcapng::parse_pcapng(data)?;
    Ok(file.packets)
  } else {
    let file = pcap::parse_pcap(data)?;
    Ok(file.packets)
  }
}

/// Parse a capture file from a file path.
pub fn parse_file(path: &str) -> anyhow::Result<Vec<Packet>> {
  let data = std::fs::read(path)?;
  let packets = parse(&data)?;
  Ok(packets)
}

#[cfg(test)]
mod tests {
  use super::*;

  fn make_pcap_le(packets_data: &[&[u8]]) -> Vec<u8> {
    let mut buf = Vec::new();

    // Global header (little-endian, microsecond resolution)
    buf.extend_from_slice(&0xA1B2C3D4u32.to_le_bytes()); // magic
    buf.extend_from_slice(&2u16.to_le_bytes()); // version major
    buf.extend_from_slice(&4u16.to_le_bytes()); // version minor
    buf.extend_from_slice(&0i32.to_le_bytes()); // thiszone
    buf.extend_from_slice(&0u32.to_le_bytes()); // sigfigs
    buf.extend_from_slice(&65535u32.to_le_bytes()); // snaplen
    buf.extend_from_slice(&1u32.to_le_bytes()); // network (Ethernet)

    for (i, pkt) in packets_data.iter().enumerate() {
      let ts_sec = 1_700_000_000u32 + i as u32;
      let ts_usec = (i as u32) * 1000;
      buf.extend_from_slice(&ts_sec.to_le_bytes());
      buf.extend_from_slice(&ts_usec.to_le_bytes());
      buf.extend_from_slice(&(pkt.len() as u32).to_le_bytes()); // captured len
      buf.extend_from_slice(&(pkt.len() as u32).to_le_bytes()); // original len
      buf.extend_from_slice(pkt);
    }

    buf
  }

  #[test]
  fn test_parse_empty_pcap() {
    let data = make_pcap_le(&[]);
    let packets = parse(&data).unwrap();
    assert!(packets.is_empty());
  }

  #[test]
  fn test_parse_single_packet() {
    let pkt_data: &[u8] = &[0xFF; 64];
    let data = make_pcap_le(&[pkt_data]);
    let packets = parse(&data).unwrap();
    assert_eq!(packets.len(), 1);
    assert_eq!(packets[0].data.len(), 64);
    assert_eq!(packets[0].captured_len, 64);
    assert_eq!(packets[0].link_type, LinkType::Ethernet);
    assert!(!packets[0].nanosecond_resolution);
  }

  #[test]
  fn test_parse_multiple_packets() {
    let pkt1: &[u8] = &[0xAA; 32];
    let pkt2: &[u8] = &[0xBB; 100];
    let pkt3: &[u8] = &[0xCC; 14];
    let data = make_pcap_le(&[pkt1, pkt2, pkt3]);
    let packets = parse(&data).unwrap();
    assert_eq!(packets.len(), 3);
    assert_eq!(packets[0].data, vec![0xAA; 32]);
    assert_eq!(packets[1].data, vec![0xBB; 100]);
    assert_eq!(packets[2].data, vec![0xCC; 14]);
  }

  #[test]
  fn test_pcap_reader_iterator() {
    let pkt1: &[u8] = &[1, 2, 3, 4];
    let pkt2: &[u8] = &[5, 6, 7, 8, 9];
    let data = make_pcap_le(&[pkt1, pkt2]);

    let reader = PcapReader::new(&data).unwrap();
    assert_eq!(reader.header().link_type, LinkType::Ethernet);

    let packets: Vec<_> = reader.map(|r| r.unwrap()).collect();
    assert_eq!(packets.len(), 2);
    assert_eq!(packets[0].data, vec![1, 2, 3, 4]);
    assert_eq!(packets[1].data, vec![5, 6, 7, 8, 9]);
  }

  #[test]
  fn test_nano_resolution() {
    let mut buf = Vec::new();
    // Nano magic
    buf.extend_from_slice(&0xA1B23C4Du32.to_le_bytes());
    buf.extend_from_slice(&2u16.to_le_bytes());
    buf.extend_from_slice(&4u16.to_le_bytes());
    buf.extend_from_slice(&0i32.to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes());
    buf.extend_from_slice(&65535u32.to_le_bytes());
    buf.extend_from_slice(&1u32.to_le_bytes());

    // One packet
    buf.extend_from_slice(&100u32.to_le_bytes()); // ts_sec
    buf.extend_from_slice(&500_000_000u32.to_le_bytes()); // ts_nsec
    buf.extend_from_slice(&4u32.to_le_bytes()); // cap len
    buf.extend_from_slice(&4u32.to_le_bytes()); // orig len
    buf.extend_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF]);

    let packets = parse(&buf).unwrap();
    assert_eq!(packets.len(), 1);
    assert!(packets[0].nanosecond_resolution);
    assert_eq!(packets[0].timestamp_secs, 100);
    assert_eq!(packets[0].timestamp_subsecs, 500_000_000);
    assert_eq!(packets[0].timestamp_nanos(), 100_500_000_000);
  }

  #[test]
  fn test_big_endian_pcap() {
    let mut buf = Vec::new();
    // Big-endian magic
    buf.extend_from_slice(&0xA1B2C3D4u32.to_be_bytes());
    buf.extend_from_slice(&2u16.to_be_bytes());
    buf.extend_from_slice(&4u16.to_be_bytes());
    buf.extend_from_slice(&0i32.to_be_bytes());
    buf.extend_from_slice(&0u32.to_be_bytes());
    buf.extend_from_slice(&65535u32.to_be_bytes());
    buf.extend_from_slice(&1u32.to_be_bytes());

    // One packet
    buf.extend_from_slice(&1u32.to_be_bytes());
    buf.extend_from_slice(&0u32.to_be_bytes());
    buf.extend_from_slice(&2u32.to_be_bytes());
    buf.extend_from_slice(&2u32.to_be_bytes());
    buf.extend_from_slice(&[0xAB, 0xCD]);

    let packets = parse(&buf).unwrap();
    assert_eq!(packets.len(), 1);
    assert_eq!(packets[0].data, vec![0xAB, 0xCD]);
  }

  #[test]
  fn test_invalid_magic() {
    let data = vec![0x00; 24];
    let result = parse(&data);
    assert!(result.is_err());
  }

  #[test]
  fn test_timestamp_f64() {
    let pkt = packet::Packet {
      timestamp_secs: 1_700_000_000,
      timestamp_subsecs: 500_000,
      nanosecond_resolution: false,
      captured_len: 0,
      original_len: 0,
      link_type: LinkType::Ethernet,
      data: vec![],
    };
    let ts = pkt.timestamp_f64();
    assert!((ts - 1_700_000_000.5).abs() < 0.001);
  }

  fn make_pcapng_le(pkt_data: &[u8]) -> Vec<u8> {
    let mut buf = Vec::new();

    // Section Header Block
    let shb_body_len = 16; // BOM(4) + ver(4) + section_len(8)
    let shb_total = 12 + shb_body_len; // type(4) + len(4) + body + trailer(4)
    buf.extend_from_slice(&0x0A0D0D0Au32.to_le_bytes()); // block type
    buf.extend_from_slice(&(shb_total as u32).to_le_bytes()); // block length
    buf.extend_from_slice(&0x1A2B3C4Du32.to_le_bytes()); // BOM
    buf.extend_from_slice(&1u16.to_le_bytes()); // version major
    buf.extend_from_slice(&0u16.to_le_bytes()); // version minor
    buf.extend_from_slice(&(-1i64).to_le_bytes()); // section length (unspecified)
    buf.extend_from_slice(&(shb_total as u32).to_le_bytes()); // trailing length

    // Interface Description Block
    let idb_body_len = 8; // linktype(2) + reserved(2) + snaplen(4)
    let idb_total = 12 + idb_body_len;
    buf.extend_from_slice(&1u32.to_le_bytes()); // block type
    buf.extend_from_slice(&(idb_total as u32).to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes()); // link type: Ethernet
    buf.extend_from_slice(&0u16.to_le_bytes()); // reserved
    buf.extend_from_slice(&65535u32.to_le_bytes()); // snap len
    buf.extend_from_slice(&(idb_total as u32).to_le_bytes());

    // Enhanced Packet Block
    let pkt_padded = (pkt_data.len() + 3) & !3;
    let epb_body_len = 20 + pkt_padded;
    let epb_total = 12 + epb_body_len;
    buf.extend_from_slice(&6u32.to_le_bytes()); // block type
    buf.extend_from_slice(&(epb_total as u32).to_le_bytes());
    buf.extend_from_slice(&0u32.to_le_bytes()); // interface ID
    buf.extend_from_slice(&0u32.to_le_bytes()); // timestamp high
    buf.extend_from_slice(&1_000_000u32.to_le_bytes()); // timestamp low (1 sec in µs)
    buf.extend_from_slice(&(pkt_data.len() as u32).to_le_bytes()); // captured len
    buf.extend_from_slice(&(pkt_data.len() as u32).to_le_bytes()); // original len
    buf.extend_from_slice(pkt_data);
    // Pad to 4-byte boundary
    let pad = pkt_padded - pkt_data.len();
    for _ in 0..pad {
      buf.push(0);
    }
    buf.extend_from_slice(&(epb_total as u32).to_le_bytes());

    buf
  }

  #[test]
  fn test_pcapng_parse() {
    let pkt_data = vec![0xDE, 0xAD, 0xBE, 0xEF, 0xCA, 0xFE];
    let data = make_pcapng_le(&pkt_data);
    let packets = parse(&data).unwrap();
    assert_eq!(packets.len(), 1);
    assert_eq!(packets[0].data, pkt_data);
    assert_eq!(packets[0].link_type, LinkType::Ethernet);
  }

  #[test]
  fn test_is_pcapng_detection() {
    let pcapng_data = make_pcapng_le(&[0x01, 0x02]);
    assert!(pcapng::is_pcapng(&pcapng_data));

    let pcap_data = make_pcap_le(&[&[0x01, 0x02]]);
    assert!(!pcapng::is_pcapng(&pcap_data));
  }
}
