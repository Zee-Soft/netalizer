use std::sync::{Arc, RwLock};

use crate::ProcessedState;

pub trait DerivedMessageBuffer: Send + Sync {
  fn set_expected_length(&self, expected_length: usize);
  fn append_bytes(&self, bytes: &[u8]);
  fn set_buffer(&self, bytes: Vec<u8>);
  fn clear(&self);
  fn is_complete(&self) -> bool;
  fn get_bytes(&self) -> Vec<u8>;
  fn get_expected_length(&self) -> Option<usize>;
  fn get_length(&self) -> usize;
}

pub trait RuntimeContext: Send + Sync {
  fn get_derived_buffer(
    &self,
    family: &str,
    components: &[u64],
  ) -> Arc<dyn DerivedMessageBuffer>;

  fn add_completed_message(&self, message: Arc<RwLock<dyn ProcessedState>>);

  fn take_completed_messages(&self) -> Vec<Arc<RwLock<dyn ProcessedState>>>;

  fn clear_completed_messages(&self);
}