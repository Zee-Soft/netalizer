use std::sync::Arc;

use crate::Number;
//use std::assert;

pub struct Buffer {
  data: Arc<Vec<u8>>,
}

impl Buffer {
  pub fn new(data: Arc<Vec<u8>>) -> Buffer {
    Buffer { data }
  }

  pub fn get_value_range(&self, bit_start: u64, bit_end: u64, _big_endian: bool) -> Option<Number> {
    debug_assert!(bit_start <= bit_end, "bit range must be ordered");
    if bit_end < bit_start {
      return None;
    }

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
      Some(value as Number)
    } else {
      let mut val = (self.data[start_byte] & (0xFF >> (bit_start % 8) as u8)) as u64;

      // copy intermediary bytes;
      for i in start_byte + 1..end_byte {
        val <<= 8;
        val |= self.data[i] as u64;
      }

      // remove extra data byes from last byte
      if !bit_end.is_multiple_of(8) {
        val >>= 7 - ((bit_end % 8) - 1);
      }
      Some(val as Number)
    }
  }

  pub fn get_buffer_byte_size(&self) -> u64 {
    self.data.len() as u64
  }

  pub fn get_buffer_bit_size(&self) -> u64 {
    self.data.len() as u64 * 8
  }
}
