use std::{mem, sync::Arc};

use crate::Number;

#[derive(Debug)]
pub struct Buffer {
  data: Arc<Vec<u8>>,
}

impl Buffer {
  pub fn new(data: Arc<Vec<u8>>) -> Buffer {
    Buffer { data }
  }

  pub fn get_value_range(&self, bit_start: u64, bit_end: u64, _big_endian: bool) -> Option<Number> {
    let mut start_byte: usize = (bit_start / 8) as usize;
    let mut end_byte: usize =
      (bit_end / 8) as usize + (if bit_end % 8 != 0 { 1 } else { 0 }) as usize;

    if end_byte < start_byte {
      debug_assert!(false, "end_byte < start_byte");
      mem::swap(&mut start_byte, &mut end_byte);
    }

    let start_byte = start_byte;
    let end_byte = end_byte;

    if end_byte > self.data.len() {
      debug_assert!(false, "end_byte > data.len()");
      return None;
    }

    if start_byte + 1 == end_byte {
      let mut value = self.data[start_byte] as u64;
      if bit_end % 8 != 0 {
        value >>= 7 - ((bit_end % 8) - 1);
      }
      value &= (1 << (bit_end - bit_start)) - 1;
      return Some(value as Number);
    } else {
      let mut val = (self.data[start_byte] & ((1 << (bit_start % 8)) as u8 - 1)) as u64;

      // copy intermediary bytes;
      for i in start_byte + 1..end_byte {
        val <<= 8;
        val |= self.data[i] as u64;
      }

      // remove extra data byes from last byte
      if bit_end % 8 != 0 {
        val >>= 7 - ((bit_end % 8) - 1);
      }
      return Some(val as Number);
    }
  }

  pub fn get_buffer_byte_size(&self) -> u64 {
    self.data.len() as u64
  }

  pub fn get_buffer_bit_size(&self) -> u64 {
    self.data.len() as u64 * 8
  }
}
