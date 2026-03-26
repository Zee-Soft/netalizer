use std::io::Write;
use std::path::Path;

use mdf4_rs::{DecodedValue, MDF};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EthernetRecord {
  pub timestamp_nanos: u64,
  pub source_name: String,
  pub frame: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanRecord {
  pub timestamp_nanos: u64,
  pub source_name: String,
  pub message_id: u32,
  pub is_extended: bool,
  pub dlc: u8,
  pub fd_flags: Option<u8>,
  pub data: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Record {
  Ethernet(EthernetRecord),
  Can(CanRecord),
}

#[derive(Debug)]
pub enum Error {
  Io(std::io::Error),
  Parse(String),
  InvalidFormat(&'static str),
}

impl std::fmt::Display for Error {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self {
      Error::Io(error) => write!(f, "{error}"),
      Error::Parse(message) => write!(f, "{message}"),
      Error::InvalidFormat(message) => write!(f, "{message}"),
    }
  }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
  fn from(value: std::io::Error) -> Self {
    Error::Io(value)
  }
}

impl From<mdf4_rs::Error> for Error {
  fn from(value: mdf4_rs::Error) -> Self {
    Error::Parse(value.to_string())
  }
}

pub type Result<T> = std::result::Result<T, Error>;

pub fn is_mf4(data: &[u8]) -> bool {
  data.len() >= 8 && &data[..3] == b"MDF"
}

pub fn parse(data: &[u8]) -> Result<Vec<Record>> {
  if !is_mf4(data) {
    return Err(Error::InvalidFormat("input does not look like an MF4/MDF4 file"));
  }

  let mut temp_file = tempfile::NamedTempFile::new()?;
  temp_file.write_all(data)?;
  temp_file.flush()?;

  parse_file(temp_file.path())
}

pub fn parse_file(path: impl AsRef<Path>) -> Result<Vec<Record>> {
  let path = path.as_ref();
  let path_string = path.to_string_lossy();
  let mdf = MDF::from_file(path_string.as_ref())
    .map_err(|error| Error::Parse(format!("failed to parse MF4 file {}: {error}", path.display())))?;

  let mut records = Vec::new();

  for group in mdf.channel_groups() {
    let Some(group_name) = group
      .name()
      .map_err(|error| Error::Parse(format!("failed to read MF4 channel group name: {error}")))?
    else {
      continue;
    };

    let mut timestamp_channel = None;
    let mut data_channel = None;

    for channel in group.channels() {
      let Some(channel_name) = channel
        .name()
        .map_err(|error| Error::Parse(format!("failed to read MF4 channel name in {group_name}: {error}")))?
      else {
        continue;
      };

      match channel_name.as_str() {
        "Timestamp" => timestamp_channel = Some(channel),
        "ETH_Frame" | "CAN_DataFrame" => data_channel = Some(channel),
        _ => {}
      }
    }

    let (Some(timestamp_channel), Some(data_channel)) = (timestamp_channel, data_channel) else {
      continue;
    };

    let source_name = trim_group_suffix(&group_name).to_string();
    let timestamp_values = timestamp_channel
      .iter_values()
      .map_err(|error| Error::Parse(format!("failed to iterate timestamps for {group_name}: {error}")))?;
    let data_values = data_channel
      .iter_values()
      .map_err(|error| Error::Parse(format!("failed to iterate frame data for {group_name}: {error}")))?;

    if group_name.ends_with("_ETH_Frame") || group_name.ends_with("_ETH_Frame_Jumbo") {
      for (timestamp_value, data_value) in timestamp_values.zip(data_values) {
        let Some(timestamp_nanos) = decode_timestamp_nanos(timestamp_value?) else {
          continue;
        };
        let Some(frame) = decode_ethernet_frame(data_value?) else {
          continue;
        };
        records.push(Record::Ethernet(EthernetRecord {
          timestamp_nanos,
          source_name: source_name.clone(),
          frame,
        }));
      }
      continue;
    }

    if is_can_group(&group_name) {
      for (timestamp_value, data_value) in timestamp_values.zip(data_values) {
        let Some(timestamp_nanos) = decode_timestamp_nanos(timestamp_value?) else {
          continue;
        };
        let Some((message_id, is_extended, dlc, fd_flags, data)) = decode_can_frame(data_value?) else {
          continue;
        };
        records.push(Record::Can(CanRecord {
          timestamp_nanos,
          source_name: source_name.clone(),
          message_id,
          is_extended,
          dlc,
          fd_flags,
          data,
        }));
      }
    }
  }

  records.sort_by_key(|record| match record {
    Record::Ethernet(record) => record.timestamp_nanos,
    Record::Can(record) => record.timestamp_nanos,
  });

  Ok(records)
}

fn trim_group_suffix(group_name: &str) -> &str {
  for suffix in [
    "_ETH_Frame_Jumbo",
    "_ETH_Frame",
    "_DataFrame_FD_IDE_DLC_over_8",
    "_DataFrame_FD_DLC_over_8",
    "_DataFrame_FD_IDE",
    "_DataFrame_FD",
    "_DataFrame_IDE",
    "_DataFrame",
  ] {
    if let Some(stripped) = group_name.strip_suffix(suffix) {
      return stripped;
    }
  }

  group_name
}

fn is_can_group(group_name: &str) -> bool {
  group_name.ends_with("_DataFrame")
    || group_name.ends_with("_DataFrame_IDE")
    || group_name.ends_with("_DataFrame_FD")
    || group_name.ends_with("_DataFrame_FD_IDE")
    || group_name.ends_with("_DataFrame_FD_DLC_over_8")
    || group_name.ends_with("_DataFrame_FD_IDE_DLC_over_8")
}

fn decode_timestamp_nanos(value: Option<DecodedValue>) -> Option<u64> {
  match value? {
    DecodedValue::Float(seconds) if seconds.is_finite() && seconds >= 0.0 => {
      Some((seconds * 1_000_000_000.0).round() as u64)
    }
    DecodedValue::UnsignedInteger(value) => Some(value),
    DecodedValue::SignedInteger(value) if value >= 0 => Some(value as u64),
    _ => None,
  }
}

fn decode_ethernet_frame(value: Option<DecodedValue>) -> Option<Vec<u8>> {
  let bytes = match value? {
    DecodedValue::ByteArray(bytes) | DecodedValue::MimeSample(bytes) | DecodedValue::MimeStream(bytes) => bytes,
    _ => return None,
  };

  if bytes.len() < 3 {
    return None;
  }

  let frame_len = u16::from_le_bytes([bytes[1], bytes[2]]) as usize;
  let available = bytes.len().saturating_sub(3);
  let frame_len = frame_len.min(available);
  Some(bytes[3..3 + frame_len].to_vec())
}

fn decode_can_frame(value: Option<DecodedValue>) -> Option<(u32, bool, u8, Option<u8>, Vec<u8>)> {
  let bytes = match value? {
    DecodedValue::ByteArray(bytes) | DecodedValue::MimeSample(bytes) | DecodedValue::MimeStream(bytes) => bytes,
    _ => return None,
  };

  if bytes.len() < 13 {
    return None;
  }

  let raw_id = u32::from_le_bytes(bytes[..4].try_into().ok()?);
  let is_extended = raw_id & 0x8000_0000 != 0;
  let message_id = raw_id & 0x1FFF_FFFF;
  let dlc = bytes[4];
  let payload_len = can_payload_length(dlc);
  let (fd_flags, payload_offset, payload_capacity) = if payload_len > 8 && bytes.len() > 6 {
    (Some(bytes[5]), 6usize, 64usize)
  } else {
    (None, 5usize, 8usize)
  };

  if bytes.len() < payload_offset {
    return None;
  }

  let payload_len = payload_len.min(payload_capacity).min(bytes.len().saturating_sub(payload_offset));
  Some((
    message_id,
    is_extended,
    dlc,
    fd_flags,
    bytes[payload_offset..payload_offset + payload_len].to_vec(),
  ))
}

fn can_payload_length(dlc: u8) -> usize {
  match dlc {
    0..=8 => dlc as usize,
    9 => 12,
    10 => 16,
    11 => 20,
    12 => 24,
    13 => 32,
    14 => 48,
    _ => 64,
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  use mdf4_rs::can::{FdFlags, RawCanLogger};
  use mdf4_rs::ethernet::{EthernetFrame, MacAddress, RawEthernetLogger, ethertype};

  #[test]
  fn detects_mf4_header() {
    assert!(is_mf4(b"MDF     4.10"));
    assert!(!is_mf4(b"\xD4\xC3\xB2\xA1"));
  }

  #[test]
  fn parses_ethernet_records() {
    let mut logger = RawEthernetLogger::with_source_name("eth0").expect("creates Ethernet logger");
    let frame = EthernetFrame::new(
      MacAddress::broadcast(),
      MacAddress::new([0x00, 0x11, 0x22, 0x33, 0x44, 0x55]),
      ethertype::IPV4,
      vec![0xde, 0xad, 0xbe, 0xef],
    );
    assert!(logger.log_frame(1_500_000, frame));
    let data = logger.finalize().expect("finalizes MF4 data");

    let records = parse(&data).expect("parses Ethernet MF4 data");
    assert_eq!(records.len(), 1);

    let Record::Ethernet(record) = &records[0] else {
      panic!("expected Ethernet record");
    };

    assert_eq!(record.source_name, "eth0");
    assert_eq!(record.timestamp_nanos, 1_500_000_000);
    assert_eq!(&record.frame[..14], &[0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00, 0x11, 0x22, 0x33, 0x44, 0x55, 0x08, 0x00]);
    assert_eq!(&record.frame[14..], &[0xde, 0xad, 0xbe, 0xef]);
  }

  #[test]
  fn parses_can_records() {
    let mut logger = RawCanLogger::with_bus_name("can0").expect("creates CAN logger");
    assert!(logger.log(0x123, 250_000, &[0x01, 0x02, 0x03, 0x04]));
    assert!(logger.log_fd(0x456, 500_000, &[0xaa; 12], FdFlags::new(true, false)));
    let data = logger.finalize().expect("finalizes MF4 data");

    let records = parse(&data).expect("parses CAN MF4 data");
    assert_eq!(records.len(), 2);

    let Record::Can(first) = &records[0] else {
      panic!("expected CAN record");
    };
    assert_eq!(first.source_name, "can0");
    assert_eq!(first.timestamp_nanos, 250_000_000);
    assert_eq!(first.message_id, 0x123);
    assert!(!first.is_extended);
    assert_eq!(first.dlc, 4);
    assert_eq!(first.fd_flags, None);
    assert_eq!(first.data, vec![0x01, 0x02, 0x03, 0x04]);

    let Record::Can(second) = &records[1] else {
      panic!("expected CAN record");
    };
    assert_eq!(second.source_name, "can0");
    assert_eq!(second.timestamp_nanos, 500_000_000);
    assert_eq!(second.message_id, 0x456);
    assert!(!second.is_extended);
    assert_eq!(second.dlc, 9);
    assert_eq!(second.fd_flags, Some(0x01));
    assert_eq!(second.data, vec![0xaa; 12]);
  }
}