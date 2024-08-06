use std::vec;

use crate::tags::Tag;
use crate::traits::{State, StringFormat};
use crate::Token;
use crate::{Endianess, Expression, Variable, VariableInstance};

#[derive(Debug)]
pub struct GroupVariable {
  aliases: std::rc::Rc<Vec<std::sync::Arc<Tag>>>,
  tag: std::sync::Arc<Tag>,

  start: Option<std::rc::Rc<Expression>>,
}

impl GroupVariable {
  pub fn new(
    aliases: std::rc::Rc<Vec<std::sync::Arc<Tag>>>,
    tag: std::sync::Arc<Tag>,
    start: Option<std::rc::Rc<Expression>>,
  ) -> GroupVariable {
    GroupVariable {
      aliases,
      tag,
      start,
    }
  }
}

impl Variable for GroupVariable {
  fn is_using_tag(&self, tag: &std::sync::Arc<Tag>) -> bool {
    self.tag == *tag
  }

  fn get_tags(&self) -> std::rc::Rc<Vec<std::sync::Arc<Tag>>> {
    self.aliases.clone()
  }

  fn get_endianess(&self) -> Endianess {
    Endianess::BigEndian
  }

  fn get_start(&self) -> std::rc::Rc<Expression> {
    self
      .start
      .as_ref()
      .unwrap_or(&std::rc::Rc::new(Expression::new(vec![Token::Constant(
        0.0,
      )])))
      .clone()
  }

  fn get_length(&self) -> std::rc::Rc<Expression> {
    std::rc::Rc::new(Expression::new(vec![Token::Constant(0.0)])).clone()
  }

  fn get_value(&self, inst: &dyn VariableInstance) -> Option<f64> {
    inst.get_raw_value().map(|f| f as f64)
  }

  fn get_value_as_string(&self, inst: &dyn VariableInstance) -> Option<String> {
    Some(self.get_value(inst)?.to_string())
  }
}

#[derive(Clone)]
pub struct GroupVariableInstance {
  state: std::rc::Rc<std::cell::RefCell<dyn State>>,
  start_location: u64,
  end_location: Option<u64>,
  schema: std::rc::Rc<GroupVariable>,
}

impl GroupVariableInstance {
  pub fn new(
    state: &std::rc::Rc<std::cell::RefCell<dyn State>>,
    schema: &std::rc::Rc<GroupVariable>,
  ) -> GroupVariableInstance {
    let start_location = state.borrow().get_buffer_position()
      + state.borrow().solve(&schema.get_start()).unwrap_or(0.0) as u64;
    GroupVariableInstance {
      state: state.clone(),
      start_location: start_location,
      end_location: None,
      schema: schema.clone(),
    }
  }

  pub fn set_end_location(&mut self, end_location: u64) {
    self.end_location = Some(end_location)
  }
}

impl VariableInstance for GroupVariableInstance {
  fn get_variable(&self) -> std::rc::Rc<dyn Variable> {
    self.schema.clone()
  }

  fn get_start(&self) -> u64 {
    self.start_location
  }

  fn get_end(&self) -> u64 {
    self.start_location + self.get_length()
  }

  fn get_length(&self) -> u64 {
    self.end_location.map_or_else(
      || self.state.borrow().get_buffer_position() - self.start_location,
      |v| v - self.start_location,
    )
  }

  fn get_raw_value(&self) -> Option<u64> {
    self
      .end_location
      .map_or_else(|| None, |v| Some(v - self.start_location))
  }

  fn get_value(&self) -> Option<f64> {
    self.get_raw_value().map(|v| v as f64)
  }

  fn get_value_as_string(&self, _format: StringFormat) -> Option<String> {
    self.get_value().map(|v| v.to_string())
  }

  fn get_child(&self, tag: &std::sync::Arc<Tag>) -> Option<std::rc::Rc<dyn VariableInstance>> {
    let start = self.get_start();
    let end = self.get_end();

    if start == end {
      None
    } else {
      self
        .state
        .borrow()
        .get_variable_instance_within_range(tag, start, end)
    }
  }

  fn get_children(&self) -> Vec<std::rc::Rc<dyn VariableInstance>> {
    let start = self.get_start();
    let end = self.get_end();

    if start == end {
      vec![]
    } else {
      self
        .state
        .borrow()
        .get_variable_instances_within_range(start, end)
    }
  }
}
