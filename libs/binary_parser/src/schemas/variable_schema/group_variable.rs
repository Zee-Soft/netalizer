use std::vec;

use crate::traits::{SchemaInstance, State, StringFormat};
use crate::{Endianess, Expression, Variable, VariableInstance};
use crate::Token;
use crate::tags::Tag;

pub struct GroupVariable {
  aliases: std::rc::Rc<Vec<std::sync::Arc<Tag>>>,
  tag: std::sync::Arc<Tag>,
  
  start: std::rc::Rc<Expression>,
	length: std::rc::Rc<Expression>,
}

impl GroupVariable {
  pub fn new(
    aliases: std::rc::Rc<Vec<std::sync::Arc<Tag>>>,
    tag: std::sync::Arc<Tag>,
    start: std::rc::Rc<Expression>,
  ) -> GroupVariable {
    GroupVariable {
      aliases,
      tag,
      start,
			length: std::rc::Rc::new(Expression::new(vec![Token::Constant(0.0)])),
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
    self.start.clone()
  }

  fn get_length(&self) -> std::rc::Rc<Expression> {
		self.length.clone()
  }

  fn get_value(&self, inst: &dyn VariableInstance) -> Option<f64> {
    inst.get_raw_value().map(|f| f as f64)
  }

  fn get_value_as_string(&self, inst: &dyn VariableInstance) -> Option<String> {
    Some(self.get_value(inst)?.to_string())
  }
}

pub struct GroupVariableInstance {
  state: std::rc::Rc<std::cell::RefCell<dyn State>>,
  start_location: u64,
	end_location: Option<u64>,
  schema: std::rc::Rc<GroupVariable>,
}

impl GroupVariableInstance {
  fn new(
    state: std::rc::Rc<std::cell::RefCell<dyn State>>,
    start_location: u64,
    schema: std::rc::Rc<GroupVariable>,
  ) -> GroupVariableInstance {
    GroupVariableInstance {
      state,
      start_location,
			end_location: None,
      schema,
    }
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
		self.end_location.map_or_else(|| 0, |v| v - self.start_location)
	}

	fn get_raw_value(&self) -> Option<u64> {
		None
	}

	fn get_value(&self) -> Option<f64> {
		None
	}

	fn get_value_as_string(&self, _format: StringFormat) -> Option<String> {
		None
	}

	fn get_child(&self, tag: &std::sync::Arc<Tag>) -> Option<std::rc::Rc<dyn VariableInstance>> {
		None
	}

	fn get_children(&self) -> Vec<std::rc::Rc<dyn VariableInstance>> {
		vec![]
	}
}

struct GroupSchemaInstance {
	state: std::rc::Rc<GroupVariableInstance>,
}

impl SchemaInstance for GroupSchemaInstance {
  fn get_start(&self) -> u64 {
    self.state.get_start()
  }

  fn get_end(&self) -> u64 {
    self.state.get_end()
  }

  fn get_length(&self) -> u64 {
    self.state.get_length()
  }

  fn get_variable_instance(
    &self,
    tag: &std::sync::Arc<Tag>,
  ) -> Option<std::rc::Rc<dyn VariableInstance>> {
    if self.state.get_variable().is_using_tag(tag) {
			Some(self.state.clone() as std::rc::Rc<dyn VariableInstance>)
		} else {
			None
    }
  }

  fn get_variable_instances(&self) -> Vec<std::rc::Rc<dyn VariableInstance>> {
    vec![self.state.clone() as std::rc::Rc<dyn VariableInstance>]
  }

  fn get_variables(&self) -> std::rc::Rc<Vec<std::rc::Rc<dyn Variable>>> {
    self.schema.variables.clone()
  }
}
