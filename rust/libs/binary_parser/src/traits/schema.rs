use std::rc::Rc;
use std::cell::RefCell;

use super::State;
use crate::tags::Tag;
use crate::traits::Variable;
use crate::traits::VariableInstance;

pub trait Schema {
  fn parse(&self, state: &Rc<RefCell<dyn State>>) -> Result<(), &'static str>;

  fn get_instance(&self, state: &Rc<RefCell<dyn State>>) -> Rc<RefCell<dyn SchemaInstance>>;
}

pub trait SchemaInstance {
  fn has_child(&self, tag: &std::sync::Arc<Tag>) -> bool {
    self.get_variable_instance(tag).is_some()
  }

  fn get_start(&self) -> u64;
  fn get_end(&self) -> u64;
  fn get_length(&self) -> u64;

  fn get_variable_instance(&self, tag: &std::sync::Arc<Tag>) -> Option<Rc<dyn VariableInstance>>;

  fn get_variable_instances(&self) -> Vec<Rc<dyn VariableInstance>>;

  fn get_variables(&self) -> Rc<Vec<Rc<dyn Variable>>>;
}
