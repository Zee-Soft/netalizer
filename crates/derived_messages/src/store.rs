use std::{
  collections::HashMap,
  sync::{Arc, RwLock},
};

use binary_parser::{DerivedMessageBuffer, ProcessedState, RuntimeContext};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct BufferKey {
  family: String,
  components: Vec<u64>,
}

#[derive(Default)]
struct PendingBuffer {
  expected_length: RwLock<Option<usize>>,
  data: RwLock<Vec<u8>>,
}

impl DerivedMessageBuffer for PendingBuffer {
  fn set_expected_length(&self, expected_length: usize) {
    *self.expected_length.write().unwrap() = Some(expected_length);
  }

  fn append_bytes(&self, bytes: &[u8]) {
    self.data.write().unwrap().extend_from_slice(bytes);
  }

  fn set_buffer(&self, bytes: Vec<u8>) {
    *self.data.write().unwrap() = bytes.clone();
    *self.expected_length.write().unwrap() = Some(bytes.len());
  }

  fn clear(&self) {
    self.data.write().unwrap().clear();
    *self.expected_length.write().unwrap() = None;
  }

  fn is_complete(&self) -> bool {
    match *self.expected_length.read().unwrap() {
      Some(expected_length) => self.data.read().unwrap().len() >= expected_length,
      None => false,
    }
  }

  fn get_bytes(&self) -> Vec<u8> {
    self.data.read().unwrap().clone()
  }

  fn get_expected_length(&self) -> Option<usize> {
    *self.expected_length.read().unwrap()
  }

  fn get_length(&self) -> usize {
    self.data.read().unwrap().len()
  }
}

#[derive(Default)]
pub struct DerivedMessageStore {
  buffers: RwLock<HashMap<BufferKey, Arc<PendingBuffer>>>,
  completed_messages: RwLock<Vec<Arc<RwLock<dyn ProcessedState>>>>,
}

impl RuntimeContext for DerivedMessageStore {
  fn get_derived_buffer(
    &self,
    family: &str,
    components: &[u64],
  ) -> Arc<dyn DerivedMessageBuffer> {
    let key = BufferKey {
      family: family.to_string(),
      components: components.to_vec(),
    };

    if let Some(buffer) = self.buffers.read().unwrap().get(&key) {
      return buffer.clone();
    }

    let mut buffers = self.buffers.write().unwrap();
    buffers
      .entry(key)
      .or_insert_with(|| Arc::new(PendingBuffer::default()))
      .clone()
  }

  fn add_completed_message(&self, message: Arc<RwLock<dyn ProcessedState>>) {
    self.completed_messages.write().unwrap().push(message);
  }

  fn take_completed_messages(&self) -> Vec<Arc<RwLock<dyn ProcessedState>>> {
    let mut completed_messages = self.completed_messages.write().unwrap();
    let messages = completed_messages.clone();
    completed_messages.clear();
    messages
  }

  fn clear_completed_messages(&self) {
    self.completed_messages.write().unwrap().clear();
  }
}