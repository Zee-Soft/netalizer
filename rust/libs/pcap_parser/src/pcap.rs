use crate::endian::{read_u16, read_u32};
use crate::error::PcapError;
use crate::link_type::LinkType;
use crate::packet::Packet;

const PCAP_MAGIC_MICRO: u32 = 0xA1B2C3D4;
const PCAP_MAGIC_NANO: u32 = 0xA1B23C4D;
const PCAP_MAGIC_MICRO_SWAPPED: u32 = 0xD4C3B2A1;
const PCAP_MAGIC_NANO_SWAPPED: u32 = 0x4D3CB2A1;

const GLOBAL_HEADER_SIZE: usize = 24;
const PACKET_HEADER_SIZE: usize = 16;

/// PCAP global file header.
#[derive(Debug, Clone)]
pub struct PcapHeader {
  pub little_endian: bool,
  pub nanosecond_resolution: bool,
  pub version_major: u16,
  pub version_minor: u16,
  pub thiszone: i32,
  pub sigfigs: u32,
  pub snaplen: u32,
  pub link_type: LinkType,
}

/// A parsed classic PCAP file.
#[derive(Debug)]
pub struct PcapFile {
  pub header: PcapHeader,
  pub packets: Vec<Packet>,
}

/// Parse a classic PCAP file from a byte buffer.
pub fn parse_pcap(data: &[u8]) -> Result<PcapFile, PcapError> {
  if data.len() < GLOBAL_HEADER_SIZE {
    return Err(PcapError::UnexpectedEof {
      expected: GLOBAL_HEADER_SIZE,
      actual: data.len(),
    });
  }

  let header = parse_global_header(&data[..GLOBAL_HEADER_SIZE])?;
  let packets = parse_packets(&data[GLOBAL_HEADER_SIZE..], &header)?;

  Ok(PcapFile { header, packets })
}

fn parse_global_header(data: &[u8]) -> Result<PcapHeader, PcapError> {
  let raw_magic = u32::from_ne_bytes([data[0], data[1], data[2], data[3]]);

  let (little_endian, nanosecond_resolution) = match raw_magic {
    PCAP_MAGIC_MICRO => (true, false),
    PCAP_MAGIC_NANO => (true, true),
    PCAP_MAGIC_MICRO_SWAPPED => (false, false),
    PCAP_MAGIC_NANO_SWAPPED => (false, true),
    other => return Err(PcapError::InvalidMagic(other)),
  };

  let le = little_endian;
  let version_major = read_u16(&data[4..], le);
  let version_minor = read_u16(&data[6..], le);

  if version_major != 2 || version_minor != 4 {
    return Err(PcapError::UnsupportedVersion {
      major: version_major,
      minor: version_minor,
    });
  }

  let thiszone = read_u32(&data[8..], le) as i32;
  let sigfigs = read_u32(&data[12..], le);
  let snaplen = read_u32(&data[16..], le);
  let network = read_u32(&data[20..], le);

  Ok(PcapHeader {
    little_endian,
    nanosecond_resolution,
    version_major,
    version_minor,
    thiszone,
    sigfigs,
    snaplen,
    link_type: LinkType::from(network),
  })
}

fn parse_packets(data: &[u8], header: &PcapHeader) -> Result<Vec<Packet>, PcapError> {
  let mut packets = Vec::new();
  let mut offset = 0;
  let le = header.little_endian;

  while offset < data.len() {
    if offset + PACKET_HEADER_SIZE > data.len() {
      // Truncated trailing header — stop gracefully
      log::warn!(
        "Truncated packet header at offset {}; stopping",
        offset + GLOBAL_HEADER_SIZE
      );
      break;
    }

    let ts_sec = read_u32(&data[offset..], le);
    let ts_subsec = read_u32(&data[offset + 4..], le);
    let captured_len = read_u32(&data[offset + 8..], le);
    let original_len = read_u32(&data[offset + 12..], le);

    offset += PACKET_HEADER_SIZE;

    let cap_len = captured_len as usize;
    if offset + cap_len > data.len() {
      log::warn!(
        "Truncated packet data at offset {}; stopping",
        offset + GLOBAL_HEADER_SIZE
      );
      break;
    }

    let packet_data = data[offset..offset + cap_len].to_vec();
    offset += cap_len;

    packets.push(Packet {
      timestamp_secs: ts_sec,
      timestamp_subsecs: ts_subsec,
      nanosecond_resolution: header.nanosecond_resolution,
      captured_len,
      original_len,
      link_type: header.link_type,
      data: packet_data,
    });
  }

  log::info!("Parsed {} packets from PCAP", packets.len());
  Ok(packets)
}

/// Iterator-based PCAP packet reader that doesn't load all packets into memory.
pub struct PcapReader<'a> {
  data: &'a [u8],
  offset: usize,
  header: PcapHeader,
}

impl<'a> PcapReader<'a> {
  /// Create a new reader from a byte buffer containing a complete PCAP file.
  pub fn new(data: &'a [u8]) -> Result<Self, PcapError> {
    if data.len() < GLOBAL_HEADER_SIZE {
      return Err(PcapError::UnexpectedEof {
        expected: GLOBAL_HEADER_SIZE,
        actual: data.len(),
      });
    }

    let header = parse_global_header(&data[..GLOBAL_HEADER_SIZE])?;

    Ok(PcapReader {
      data,
      offset: GLOBAL_HEADER_SIZE,
      header,
    })
  }

  pub fn header(&self) -> &PcapHeader {
    &self.header
  }
}

impl<'a> Iterator for PcapReader<'a> {
  type Item = Result<Packet, PcapError>;

  fn next(&mut self) -> Option<Self::Item> {
    if self.offset >= self.data.len() {
      return None;
    }

    if self.offset + PACKET_HEADER_SIZE > self.data.len() {
      return None;
    }

    let le = self.header.little_endian;
    let ts_sec = read_u32(&self.data[self.offset..], le);
    let ts_subsec = read_u32(&self.data[self.offset + 4..], le);
    let captured_len = read_u32(&self.data[self.offset + 8..], le);
    let original_len = read_u32(&self.data[self.offset + 12..], le);

    self.offset += PACKET_HEADER_SIZE;

    let cap_len = captured_len as usize;
    if self.offset + cap_len > self.data.len() {
      return Some(Err(PcapError::UnexpectedEof {
        expected: cap_len,
        actual: self.data.len() - self.offset,
      }));
    }

    let packet_data = self.data[self.offset..self.offset + cap_len].to_vec();
    self.offset += cap_len;

    Some(Ok(Packet {
      timestamp_secs: ts_sec,
      timestamp_subsecs: ts_subsec,
      nanosecond_resolution: self.header.nanosecond_resolution,
      captured_len,
      original_len,
      link_type: self.header.link_type,
      data: packet_data,
    }))
  }
}
