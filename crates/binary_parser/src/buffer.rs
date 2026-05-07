use std::sync::Arc;

use num_bigint::BigInt;

use crate::{Number, number_from_u64};
//use std::assert;

pub struct Buffer {
  data: Arc<Vec<u8>>,
}

impl Buffer {
  pub fn new(data: Arc<Vec<u8>>) -> Buffer {
    Buffer { data }
  }

  fn toggle_bit_counting_method(bit_pos: u64) -> u64 {
    bit_pos + 7 - 2 * (bit_pos % 8)
  }

  fn get_single_bit(&self, bit_pos: u64) -> Option<u64> {
    let byte = *self.data.get((bit_pos / 8) as usize)?;
    let shift = 7 - (bit_pos % 8) as u8;
    Some(((byte >> shift) & 0x1) as u64)
  }

  fn get_value_range_big_endian(&self, bit_start: u64, bit_end: u64) -> Option<Number> {
    let start_byte: usize = (bit_start / 8) as usize;
    let end_byte: usize = (bit_end / 8) as usize + usize::from(!bit_end.is_multiple_of(8));

    debug_assert!(
      end_byte <= self.data.len(),
      "bit range exceeds buffer length"
    );
    if end_byte > self.data.len() {
      return None;
    }

    if start_byte + 1 == end_byte {
      let mut value = self.data[start_byte] as u64;
      if !bit_end.is_multiple_of(8) {
        value >>= 7 - ((bit_end % 8) - 1);
      }
      value &= (1 << (bit_end - bit_start)) - 1;
      Some(number_from_u64(value))
    } else {
      let mut val = BigInt::from((self.data[start_byte] & (0xFF >> (bit_start % 8) as u8)) as u64);

      for i in start_byte + 1..end_byte {
        val <<= 8;
        val |= BigInt::from(self.data[i] as u64);
      }

      if !bit_end.is_multiple_of(8) {
        val >>= 7 - ((bit_end % 8) - 1);
      }
      Some(Number::from_integer(val))
    }
  }

  pub fn get_value_range(&self, bit_start: u64, bit_end: u64, big_endian: bool) -> Option<Number> {
    debug_assert!(bit_start <= bit_end, "bit range must be ordered");
    if bit_end < bit_start {
      return None;
    }

    if big_endian {
      self.get_value_range_big_endian(bit_start, bit_end)
    } else {
      let mut value = 0u64;
      for (shift, bit_pos) in (bit_start..bit_end).enumerate() {
        let physical_bit = Self::toggle_bit_counting_method(bit_pos);
        let bit = self.get_single_bit(physical_bit)?;
        value |= bit << shift;
      }

      Some(number_from_u64(value))
    }
  }

  pub fn get_bytes_range(&self, bit_start: u64, bit_end: u64) -> Option<Vec<u8>> {
    if bit_start > bit_end || !bit_start.is_multiple_of(8) || !bit_end.is_multiple_of(8) {
      return None;
    }

    let start_byte = (bit_start / 8) as usize;
    let end_byte = (bit_end / 8) as usize;
    self.data.get(start_byte..end_byte).map(|bytes| bytes.to_vec())
  }

  pub fn to_vec(&self) -> Vec<u8> {
    self.data.as_ref().clone()
  }

  pub fn get_buffer_byte_size(&self) -> u64 {
    self.data.len() as u64
  }

  pub fn get_buffer_bit_size(&self) -> u64 {
    self.data.len() as u64 * 8
  }
}

#[cfg(test)]
mod tests {
  use std::sync::Arc;

  use num_bigint::BigInt;

  use crate::{Number, number_from_u64};

  use super::Buffer;

  fn buffer(bytes: &[u8]) -> Buffer {
    Buffer::new(Arc::new(bytes.to_vec()))
  }

  #[test]
  fn reads_big_endian_single_byte_range() {
    let buffer = buffer(&[0b1111_0000, 0b1011_0010, 0b0000_1111, 0b0101_0101]);

    assert_eq!(
      buffer.get_value_range(9, 14, true),
      Some(number_from_u64(0b01100))
    );
  }

  #[test]
  fn reads_big_endian_large_aligned_range() {
    let buffer = buffer(&[
      0b1111_0000,
      0b1010_1100,
      0b0101_0011,
      0b1101_0111,
      0b0011_1100,
      0b1001_0110,
    ]);

    assert_eq!(
      buffer.get_value_range(8, 48, true),
      Some(number_from_u64(
        0b1010_1100_0101_0011_1101_0111_0011_1100_1001_0110u64,
      ))
    );
  }

  #[test]
  fn reads_big_endian_large_unaligned_range() {
    let buffer = buffer(&[
      0b0001_0101,
      0b1000_1010,
      0b0111_1010,
      0b1110_0111,
      0b1001_0010,
      0b1100_0000,
    ]);

    assert_eq!(
      buffer.get_value_range(3, 43, true),
      Some(number_from_u64(
        0b1010_1100_0101_0011_1101_0111_0011_1100_1001_0110u64,
      ))
    );
  }

  #[test]
  fn reads_big_endian_range_wider_than_u64() {
    let buffer = buffer(&[0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xde, 0xf0, 0x11]);

    assert_eq!(
      buffer.get_value_range(0, 72, true),
      BigInt::parse_bytes(b"123456789abcdef011", 16).map(Number::from_integer)
    );
  }

  #[test]
  fn reads_little_endian_large_aligned_range() {
    let buffer = buffer(&[
      0b1010_1100,
      0b0101_0011,
      0b1101_0111,
      0b0011_1100,
      0b1001_0110,
      0b0000_0000,
    ]);

    assert_eq!(
      buffer.get_value_range(0, 40, false),
      Some(number_from_u64(
        0b1001_0110_0011_1100_1101_0111_0101_0011_1010_1100u64,
      ))
    );
  }

  #[test]
  fn reads_little_endian_large_aligned_non_byte_multiple_range() {
    let buffer = buffer(&[0b1010_1100, 0b0101_0011, 0b0000_1101, 0b1111_1111]);

    assert_eq!(
      buffer.get_value_range(0, 20, false),
      Some(number_from_u64(0b1101_0101_0011_1010_1100u64))
    );
  }

  #[test]
  fn reads_little_endian_large_unaligned_range() {
    let buffer = buffer(&[
      0b1000_0000,
      0b0111_0101,
      0b1110_1010,
      0b0001_1010,
      0b0000_0000,
    ]);

    assert_eq!(
      buffer.get_value_range(5, 29, false),
      Some(number_from_u64(0b1101_0111_0101_0011_1010_1100u64))
    );
  }

  #[test]
  #[should_panic(expected = "bit range must be ordered")]
  fn panics_for_reversed_range() {
    let buffer = buffer(&[0x12]);

    let _ = buffer.get_value_range(8, 4, true);
  }
}
