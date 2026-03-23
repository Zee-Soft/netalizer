/// Read a u16 from a byte slice with the given endianness.
pub fn read_u16(data: &[u8], little_endian: bool) -> u16 {
  if little_endian {
    u16::from_le_bytes([data[0], data[1]])
  } else {
    u16::from_be_bytes([data[0], data[1]])
  }
}

/// Read a u32 from a byte slice with the given endianness.
pub fn read_u32(data: &[u8], little_endian: bool) -> u32 {
  if little_endian {
    u32::from_le_bytes([data[0], data[1], data[2], data[3]])
  } else {
    u32::from_be_bytes([data[0], data[1], data[2], data[3]])
  }
}

/// Read a u64 from a byte slice with the given endianness.
pub fn read_u64(data: &[u8], little_endian: bool) -> u64 {
  if little_endian {
    u64::from_le_bytes([
      data[0], data[1], data[2], data[3], data[4], data[5], data[6], data[7],
    ])
  } else {
    u64::from_be_bytes([
      data[0], data[1], data[2], data[3], data[4], data[5], data[6], data[7],
    ])
  }
}
