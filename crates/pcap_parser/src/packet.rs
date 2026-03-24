use crate::link_type::LinkType;

/// A parsed packet from either PCAP or PCAP-NG format.
#[derive(Debug, Clone)]
pub struct Packet {
  /// Timestamp in seconds since Unix epoch.
  pub timestamp_secs: u32,
  /// Sub-second component: microseconds or nanoseconds depending on the file.
  pub timestamp_subsecs: u32,
  /// Whether the sub-second field is nanoseconds (true) or microseconds (false).
  pub nanosecond_resolution: bool,
  /// Number of bytes captured (may be less than original).
  pub captured_len: u32,
  /// Original length of the packet on the wire.
  pub original_len: u32,
  /// Link-layer type for this packet.
  pub link_type: LinkType,
  /// The captured packet data.
  pub data: Vec<u8>,
}

impl Packet {
  /// Returns the timestamp as fractional seconds since Unix epoch.
  pub fn timestamp_f64(&self) -> f64 {
    let subsec_divisor = if self.nanosecond_resolution {
      1_000_000_000.0
    } else {
      1_000_000.0
    };
    self.timestamp_secs as f64 + self.timestamp_subsecs as f64 / subsec_divisor
  }

  /// Returns the timestamp in nanoseconds since Unix epoch.
  pub fn timestamp_nanos(&self) -> u64 {
    let nanos_subsec = if self.nanosecond_resolution {
      self.timestamp_subsecs as u64
    } else {
      self.timestamp_subsecs as u64 * 1000
    };
    self.timestamp_secs as u64 * 1_000_000_000 + nanos_subsec
  }
}
