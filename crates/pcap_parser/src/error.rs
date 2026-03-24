use thiserror::Error;

#[derive(Error, Debug)]
pub enum PcapError {
  #[error("Invalid magic number: 0x{0:08X}")]
  InvalidMagic(u32),

  #[error("Unsupported PCAP version {major}.{minor}")]
  UnsupportedVersion { major: u16, minor: u16 },

  #[error("Unexpected end of file: expected {expected} bytes, got {actual}")]
  UnexpectedEof { expected: usize, actual: usize },

  #[error("Invalid block type: 0x{0:08X}")]
  InvalidBlockType(u32),

  #[error("Block length mismatch: header says {header}, trailer says {trailer}")]
  BlockLengthMismatch { header: u32, trailer: u32 },

  #[error("No interface description found for interface {0}")]
  MissingInterface(u32),

  #[error("I/O error: {0}")]
  Io(#[from] std::io::Error),
}
