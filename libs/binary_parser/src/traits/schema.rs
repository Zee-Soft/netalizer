use super::State;
use crate::tags::Tag;
use crate::traits::Variable;
use crate::traits::VariableInstance;

pub trait Schema {
  fn parse(&self, state: std::rc::Rc<std::cell::RefCell<dyn State>>) -> Result<(), &'static str>;
  
  fn get_instance(&self, state: std::rc::Rc<std::cell::RefCell<dyn State>>) -> std::rc::Rc<dyn SchemaInstance>;
}

pub trait SchemaInstance {
  fn has_child(&self, tag: &std::sync::Arc<Tag>) -> bool {
    self.get_variable_instance(tag).is_some()
  }

  fn get_start(&self) -> u64;
  fn get_end(&self) -> u64;
  fn get_length(&self) -> u64;

  fn get_variable_instance(
    &self,
    tag: &std::sync::Arc<Tag>,
  ) -> Option<std::rc::Rc<dyn VariableInstance>>;

  fn get_variable_instances(&self) -> Vec<std::rc::Rc<dyn VariableInstance>>;

  fn get_variables(&self) -> std::rc::Rc<Vec<std::rc::Rc<dyn Variable>>>;
}
