use std::sync::Arc;
use std::sync::RwLock;

use core::fmt::Debug;

use super::State;
use crate::tags::Tag;
use crate::traits::Variable;
use crate::traits::VariableInstance;
use crate::Hooks;

use anyhow::Result;

pub trait SchemaInitializer: Send {
  fn init(&self) -> Arc<dyn Schema>;
}

pub trait Schema: Send + Sync + Debug {
  fn parse(&self, state: &Arc<RwLock<dyn State>>, hooks: &Arc<RwLock<Hooks>>) -> Result<()>;

  fn get_instance(&self, state: &Arc<RwLock<dyn State>>) -> Arc<RwLock<dyn SchemaInstance>>;
}

pub trait SchemaInstance: Send + Sync {
  fn has_child(&self, tag: &Arc<Tag>) -> bool {
    self.get_variable_instance(tag).is_some()
  }

  fn get_start(&self) -> u64;
  fn get_end(&self) -> u64;
  fn get_length(&self) -> u64;

  fn get_variable_instance(&self, tag: &Arc<Tag>) -> Option<Arc<dyn VariableInstance>>;

  fn get_variable_instances(&self) -> Vec<Arc<dyn VariableInstance>>;

  fn get_variables(&self) -> Arc<Vec<Arc<dyn Variable>>>;
}

impl Debug for dyn SchemaInstance {
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    f.debug_struct("SchemaInstance")
      .field("Instances", &self.get_variable_instances())
      .field("Length", &self.get_length())
      .finish()
  }
}
