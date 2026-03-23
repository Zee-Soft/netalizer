use crate::endian::{read_u16, read_u32};
use crate::error::PcapError;
use crate::link_type::LinkType;
use crate::packet::Packet;

const PCAPNG_BYTE_ORDER_MAGIC: u32 = 0x1A2B3C4D;
const PCAPNG_BYTE_ORDER_MAGIC_SWAPPED: u32 = 0x4D3C2B1A;

// Block types
const BLOCK_TYPE_SHB: u32 = 0x0A0D0D0A; // Section Header Block
const BLOCK_TYPE_IDB: u32 = 0x00000001; // Interface Description Block
const BLOCK_TYPE_EPB: u32 = 0x00000006; // Enhanced Packet Block
const BLOCK_TYPE_SPB: u32 = 0x00000003; // Simple Packet Block

const MIN_BLOCK_SIZE: usize = 12; // type (4) + length (4) + trailer length (4)

/// An interface as defined by an Interface Description Block.
#[derive(Debug, Clone)]
struct Interface {
  link_type: LinkType,
  snap_len: u32,
  ts_resol: u8, // timestamp resolution: power of 10 or 2
  ts_resol_is_power_of_two: bool,
}

impl Interface {
  fn default_ts_resol() -> (u8, bool) {
    (6, false) // 10^-6 = microseconds
  }
}

/// A parsed PCAP-NG file.
#[derive(Debug)]
pub struct PcapNgFile {
  pub packets: Vec<Packet>,
}

/// Parse a PCAP-NG file from a byte buffer.
pub fn parse_pcapng(data: &[u8]) -> Result<PcapNgFile, PcapError> {
  let mut offset = 0;
  let mut little_endian = true;
  let mut interfaces: Vec<Interface> = Vec::new();
  let mut packets: Vec<Packet> = Vec::new();

  while offset + MIN_BLOCK_SIZE <= data.len() {
    let block_type = read_u32(&data[offset..], little_endian);
    let block_total_len = read_u32(&data[offset + 4..], little_endian) as usize;

    if block_total_len < MIN_BLOCK_SIZE || offset + block_total_len > data.len() {
      log::warn!(
        "Block at offset {} has invalid length {}; stopping",
        offset,
        block_total_len
      );
      break;
    }

    // Verify trailing block length matches
    let trailer_len =
      read_u32(&data[offset + block_total_len - 4..], little_endian) as usize;
    if trailer_len != block_total_len {
      return Err(PcapError::BlockLengthMismatch {
        header: block_total_len as u32,
        trailer: trailer_len as u32,
      });
    }

    let block_body = &data[offset + 8..offset + block_total_len - 4];

    match block_type {
      BLOCK_TYPE_SHB => {
        // Section Header Block — determine endianness
        if block_body.len() < 4 {
          return Err(PcapError::UnexpectedEof {
            expected: 4,
            actual: block_body.len(),
          });
        }

        let bom = u32::from_ne_bytes([
          block_body[0],
          block_body[1],
          block_body[2],
          block_body[3],
        ]);

        little_endian = match bom {
          PCAPNG_BYTE_ORDER_MAGIC => true,
          PCAPNG_BYTE_ORDER_MAGIC_SWAPPED => false,
          _ => {
            // Re-read with swapped endianness and retry
            let bom_le = u32::from_le_bytes([
              block_body[0],
              block_body[1],
              block_body[2],
              block_body[3],
            ]);
            if bom_le == PCAPNG_BYTE_ORDER_MAGIC {
              true
            } else {
              false
            }
          }
        };

        // Re-read the block total length with correct endianness
        // (the SHB is special: we might have read it wrong initially)
        let _corrected_len = read_u32(&data[offset + 4..], little_endian) as usize;

        // Clear interfaces for new section
        interfaces.clear();

        if block_body.len() >= 8 {
          let ver_major = read_u16(&block_body[4..], little_endian);
          let ver_minor = read_u16(&block_body[6..], little_endian);
          log::info!("PCAP-NG section version {}.{}", ver_major, ver_minor);
        }
      }

      BLOCK_TYPE_IDB => {
        if block_body.len() < 8 {
          return Err(PcapError::UnexpectedEof {
            expected: 8,
            actual: block_body.len(),
          });
        }

        let lt = read_u16(&block_body[0..], little_endian) as u32;
        let snap_len = read_u32(&block_body[4..], little_endian);

        let (ts_resol, ts_resol_is_pow2) = parse_idb_options(&block_body[8..], little_endian);

        interfaces.push(Interface {
          link_type: LinkType::from(lt),
          snap_len,
          ts_resol,
          ts_resol_is_power_of_two: ts_resol_is_pow2,
        });
      }

      BLOCK_TYPE_EPB => {
        if block_body.len() < 20 {
          return Err(PcapError::UnexpectedEof {
            expected: 20,
            actual: block_body.len(),
          });
        }

        let interface_id = read_u32(&block_body[0..], little_endian);
        let ts_high = read_u32(&block_body[4..], little_endian);
        let ts_low = read_u32(&block_body[8..], little_endian);
        let captured_len = read_u32(&block_body[12..], little_endian);
        let original_len = read_u32(&block_body[16..], little_endian);

        let iface = interfaces
          .get(interface_id as usize)
          .ok_or(PcapError::MissingInterface(interface_id))?;

        let timestamp_raw = ((ts_high as u64) << 32) | ts_low as u64;
        let (ts_secs, ts_subsecs, nano_resolution) =
          resolve_timestamp(timestamp_raw, iface);

        let cap = captured_len as usize;
        if 20 + cap > block_body.len() {
          log::warn!("Truncated EPB packet data; skipping");
          offset += block_total_len;
          continue;
        }

        let pkt_data = block_body[20..20 + cap].to_vec();

        packets.push(Packet {
          timestamp_secs: ts_secs,
          timestamp_subsecs: ts_subsecs,
          nanosecond_resolution: nano_resolution,
          captured_len,
          original_len,
          link_type: iface.link_type,
          data: pkt_data,
        });
      }

      BLOCK_TYPE_SPB => {
        if block_body.len() < 4 {
          offset += block_total_len;
          continue;
        }

        let original_len = read_u32(&block_body[0..], little_endian);
        let iface = interfaces.first().ok_or(PcapError::MissingInterface(0))?;

        let cap = std::cmp::min(original_len as usize, iface.snap_len as usize);
        let available = block_body.len() - 4;
        let actual_cap = std::cmp::min(cap, available);

        let pkt_data = block_body[4..4 + actual_cap].to_vec();

        packets.push(Packet {
          timestamp_secs: 0,
          timestamp_subsecs: 0,
          nanosecond_resolution: false,
          captured_len: actual_cap as u32,
          original_len,
          link_type: iface.link_type,
          data: pkt_data,
        });
      }

      _ => {
        // Skip unknown block types
        log::debug!("Skipping unknown block type 0x{:08X}", block_type);
      }
    }

    offset += block_total_len;
  }

  log::info!("Parsed {} packets from PCAP-NG", packets.len());
  Ok(PcapNgFile { packets })
}

/// Parse IDB options to extract timestamp resolution (option code 9).
fn parse_idb_options(data: &[u8], little_endian: bool) -> (u8, bool) {
  let mut offset = 0;

  while offset + 4 <= data.len() {
    let opt_code = read_u16(&data[offset..], little_endian);
    let opt_len = read_u16(&data[offset + 2..], little_endian) as usize;
    offset += 4;

    if opt_code == 0 {
      break; // opt_endofopt
    }

    if offset + opt_len > data.len() {
      break;
    }

    if opt_code == 9 && opt_len >= 1 {
      // if_tsresol
      let val = data[offset];
      let is_pow2 = (val & 0x80) != 0;
      let resol = val & 0x7F;
      return (resol, is_pow2);
    }

    // Pad option value to 4-byte boundary
    let padded = (opt_len + 3) & !3;
    offset += padded;
  }

  Interface::default_ts_resol()
}

/// Convert a raw timestamp into (seconds, subseconds, is_nanosecond).
fn resolve_timestamp(raw: u64, iface: &Interface) -> (u32, u32, bool) {
  let divisor: u64 = if iface.ts_resol_is_power_of_two {
    1u64 << iface.ts_resol
  } else {
    10u64.pow(iface.ts_resol as u32)
  };

  if divisor == 0 {
    return (0, 0, false);
  }

  let secs = (raw / divisor) as u32;
  let remainder = raw % divisor;

  // Convert remainder to nanoseconds
  let nanos = remainder * 1_000_000_000 / divisor;

  (secs, nanos as u32, true)
}

/// Detect whether bytes begin with a PCAP-NG Section Header Block.
pub fn is_pcapng(data: &[u8]) -> bool {
  if data.len() < 12 {
    return false;
  }
  let block_type = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
  if block_type != BLOCK_TYPE_SHB {
    return false;
  }
  // BOM is at byte offset 8 (after block_type + block_length)
  let bom = u32::from_le_bytes([data[8], data[9], data[10], data[11]]);
  bom == PCAPNG_BYTE_ORDER_MAGIC || bom == PCAPNG_BYTE_ORDER_MAGIC_SWAPPED
}
