use std::path::Path;

use anyhow::{Context, Result};
use log::info;
use mf4_parser::{CanRecord, Record};

use pcap_parser::LinkType;

/// Supported capture file formats.
#[derive(Debug, Clone, Copy)]
pub enum FileFormat {
  Pcap,
  Mf4,
  Vsb,
}

impl FileFormat {
  /// Detect file format from extension.
  pub fn detect(path: &Path) -> Option<FileFormat> {
    path.extension().and_then(|ext| match ext.to_str()? {
      "pcap" | "pcapng" | "cap" => Some(FileFormat::Pcap),
      "mf4" | "mdf4" => Some(FileFormat::Mf4),
      "vsb" => Some(FileFormat::Vsb),
      _ => None,
    })
  }
}

/// A source that produces framed byte vectors ready for the binary parser.
pub enum FrameSource {
  Pcap(Vec<pcap_parser::Packet>),
  Mf4(Vec<mf4_parser::Record>),
  #[cfg(feature = "vsb")]
  Vsb {
    path: std::ffi::CString,
  },
}

impl FrameSource {
  pub fn open(path: &Path, format: FileFormat) -> Result<Self> {
    match format {
      FileFormat::Pcap => {
        let data = std::fs::read(path)
          .with_context(|| format!("Failed to read file: {}", path.display()))?;
        let packets = pcap_parser::parse(&data)?;
        info!("Loaded {} packets from PCAP", packets.len());
        Ok(FrameSource::Pcap(packets))
      }
      FileFormat::Mf4 => {
        let records = mf4_parser::parse_file(path)?;
        info!("Loaded {} records from MF4", records.len());
        Ok(FrameSource::Mf4(records))
      }
      FileFormat::Vsb => {
        #[cfg(feature = "vsb")]
        {
          let path_str = path.to_str().context("Path contains invalid UTF-8")?;
          let c_path = std::ffi::CString::new(path_str).context("Path contains null byte")?;
          return Ok(FrameSource::Vsb { path: c_path });
        }
        #[cfg(not(feature = "vsb"))]
        {
          anyhow::bail!(
            "VSB support not enabled. Rebuild with: cargo build -p file_reader --features vsb"
          )
        }
      }
    }
  }

  /// Convert the source into a list of framed byte vectors matching the frame.yml format:
  ///   version (1 byte) | timestamp (16 bytes) | type (1 byte) | network (1 byte) | payload
  pub fn into_frames(self) -> Result<Vec<Vec<u8>>> {
    match self {
      FrameSource::Pcap(packets) => Ok(pcap_to_frames(packets)),
      FrameSource::Mf4(records) => Ok(mf4_to_frames(records)),
      #[cfg(feature = "vsb")]
      FrameSource::Vsb { path } => vsb_to_frames(&path),
    }
  }
}

/// Wrap PCAP packets into the frame.yml wire format.
fn pcap_to_frames(packets: Vec<pcap_parser::Packet>) -> Vec<Vec<u8>> {
  packets
    .into_iter()
    .map(|pkt| {
      let frame_type: u8 = match pkt.link_type {
        LinkType::Ethernet => 3,
        _ => 0, // Unknown
      };

      let ts_nanos = pkt.timestamp_nanos();
      let ts_secs = ts_nanos / 1_000_000_000;
      let ts_sub = ts_nanos % 1_000_000_000;

      let mut frame = Vec::with_capacity(19 + pkt.data.len());
      frame.push(1); // version
      frame.extend_from_slice(&ts_secs.to_le_bytes()); // 8 bytes
      frame.extend_from_slice(&ts_sub.to_le_bytes()); // 8 bytes
      frame.push(frame_type); // type
      frame.push(0); // network
      frame.extend_from_slice(&pkt.data);
      frame
    })
    .collect()
}

fn mf4_to_frames(records: Vec<mf4_parser::Record>) -> Vec<Vec<u8>> {
  records
    .into_iter()
    .map(|record| match record {
      Record::Ethernet(record) => build_frame(record.timestamp_nanos, 3, 0, record.frame),
      Record::Can(record) => build_frame(record.timestamp_nanos, 1, 0, build_can_payload(record)),
    })
    .collect()
}

fn build_frame(timestamp_nanos: u64, frame_type: u8, network: u8, payload: Vec<u8>) -> Vec<u8> {
  let ts_secs = timestamp_nanos / 1_000_000_000;
  let ts_sub = timestamp_nanos % 1_000_000_000;

  let mut frame = Vec::with_capacity(19 + payload.len());
  frame.push(1);
  frame.extend_from_slice(&ts_secs.to_le_bytes());
  frame.extend_from_slice(&ts_sub.to_le_bytes());
  frame.push(frame_type);
  frame.push(network);
  frame.extend_from_slice(&payload);
  frame
}

fn build_can_payload(record: CanRecord) -> Vec<u8> {
  let mut payload = Vec::with_capacity(6 + record.data.len());
  payload.extend_from_slice(&record.message_id.to_le_bytes());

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

/// Read VSB file and wrap messages into the frame.yml wire format.
#[cfg(feature = "vsb")]
fn vsb_to_frames(path: &std::ffi::CString) -> Result<Vec<Vec<u8>>> {
  let mut frames = Vec::new();

  // SAFETY: vsb_io FFI calls require valid handle and message pointer.
  // We check for null returns and close handles on all paths.
  unsafe {
    let handle = vsb_io::ReadVSB(path.as_ptr());
    if handle.is_null() {
      anyhow::bail!("Failed to open VSB file");
    }

    let msg_ptr = vsb_io::VSBIOMalloc(vsb_io::min_message_size());
    if msg_ptr.is_null() {
      vsb_io::ReadClose(handle);
      anyhow::bail!("Failed to allocate VSB message buffer");
    }

    let mut returned_len: u32 = 0;

    loop {
      let result = vsb_io::ReadNextMessage(
        handle,
        msg_ptr,
        vsb_io::min_message_size(),
        &mut returned_len,
      );

      if result != 0 {
        break;
      }

      let msg = &*msg_ptr;

      let ts_nanos = vsb_io::time::get_time_in_nanoseconds(msg_ptr);
      let ts_secs = ts_nanos / 1_000_000_000;
      let ts_sub = ts_nanos % 1_000_000_000;

      let data_len = msg.number_bytes_data as usize;
      let data = &msg.data[..data_len.min(8)];

      let frame_type: u8 = 1; // CAN
      let network = msg.network_id;

      let mut frame = Vec::with_capacity(19 + data_len);
      frame.push(1); // version
      frame.extend_from_slice(&ts_secs.to_le_bytes()); // 8 bytes
      frame.extend_from_slice(&ts_sub.to_le_bytes()); // 8 bytes
      frame.push(frame_type); // type = CAN
      frame.push(network); // network
      frame.extend_from_slice(data);
      frames.push(frame);
    }

    vsb_io::VSBIOFree(msg_ptr);
    vsb_io::ReadClose(handle);
  }

  info!("Loaded {} frames from VSB", frames.len());
  Ok(frames)
}
