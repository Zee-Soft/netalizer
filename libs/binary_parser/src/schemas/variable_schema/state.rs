use crate::{expression::Number, traits::{SchemaInstance, State}, Buffer, Expression, Hook, Tag, Variable, VariableInstance};

struct VariableSchemaInstance {
	instances: Vec<std::rc::Rc<dyn SchemaInstance>>, 
	state: std::rc::Rc<std::cell::RefCell<dyn State>>
}

impl VariableSchemaInstance {
  fn new(
    location: u64,
  ) -> VariableSchemaInstance {
    VariableSchemaInstance {
      location,
    }
  }
}

impl SchemaInstance for VariableSchemaInstance {
  fn get_start(&self) -> u64 {
    self.location
  }

  fn get_end(&self) -> u64 {
    self.location + self.get_length()
  }

  fn get_length(&self) -> u64 {
    0
  }
  fn get_variable_instance(
    &self,
    _tag: &std::sync::Arc<Tag>,
  ) -> Option<std::rc::Rc<dyn VariableInstance>> {
    None
  }

  fn get_variable_instances(&self) -> Vec<std::rc::Rc<dyn VariableInstance>> {
    vec![]
  }

  fn get_variables(&self) -> std::rc::Rc<Vec<std::rc::Rc<dyn Variable>>> {
    std::rc::Rc::new(vec![])
  }
}


impl State for VariableSchemaInstance {
  fn solve(&self, expression: &std::rc::Rc<Expression>) -> Option<Number> {
    self.state.borrow().solve(expression)
  }

  fn get_buffer(&self) -> std::rc::Rc<Buffer> {
    self.state.borrow().get_buffer()
  }

  fn get_buffer_position(&self) -> u64 {
    self.state.borrow().get_buffer_position()
  }

  fn get_hook(&self, tag: &std::sync::Arc<Tag>) -> Option<std::rc::Rc<Hook>> {
    self.state.borrow().get_hook(tag)
  }

  fn get_hooks(&self) -> std::rc::Rc<std::cell::RefCell<Hooks>> {
    self.state.borrow().get_hooks()
  }

  fn set_buffer_position(&mut self, increment: u64) {
    self.state.borrow_mut().set_buffer_position(increment)
  }

  fn increment_buffer_position(&mut self, increment: u64) {
    self.state.borrow_mut().increment_buffer_position(increment)
  }

  fn decrement_buffer_position(&mut self, decrement: u64) {
    self.state.borrow_mut().decrement_buffer_position(decrement)
  }

  fn get_state_value(&self, tag: &std::sync::Arc<Tag>) -> Option<Number> {
    self.state.borrow().get_state_value(tag)
  }

  fn set_state_value(&mut self, tag: &std::sync::Arc<Tag>, value: Number) {
    self.state.borrow_mut().set_state_value(tag, value)
  }

  fn get_value_range(&self, bit_start: u64, bit_end: u64, big_endian: bool) -> Option<u64> {
    self
      .state
      .borrow()
      .get_value_range(bit_start, bit_end, big_endian)
  }

  fn add_schema_instance(&mut self, inst: std::rc::Rc<dyn SchemaInstance>) {
    self.state.borrow_mut().add_schema_instance(inst)
  }

  fn get_variable_instance(
    &self,
    tag: &std::sync::Arc<Tag>,
  ) -> Option<std::rc::Rc<dyn VariableInstance>> {
    self.state.borrow().get_variable_instance(tag)
  }

  fn get_variable_instances(&self) -> Vec<std::rc::Rc<dyn VariableInstance>> {
    self.state.borrow().get_variable_instances()
  }

  fn get_variable_value(
    &self,
    tag: &std::sync::Arc<Tag>,
    tag_type: &crate::VariableType,
  ) -> Option<crate::expression::Number> {
    self.state.borrow().get_variable_value(tag, tag_type)
  }
}
