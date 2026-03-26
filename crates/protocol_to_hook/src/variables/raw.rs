use std::sync::{Arc, Mutex};

use binary_parser::{format_number_with_signal_format, Endianess, Expression, Number, SignalFormat, Tag, Variable, VariableInstance};

use crate::traits::EditableVariable;

#[derive(Clone)]
pub struct RawEditableVariable {
  tags: Arc<Vec<Arc<Tag>>>,

  endianess: Endianess,

  start: Arc<Mutex<Expression>>,
  length: Arc<Expression>,
  format: Option<SignalFormat>,
}

impl RawEditableVariable {
  pub fn new(
    aliases: Arc<Vec<Arc<Tag>>>,
    tag: Arc<Tag>,
    endianess: Endianess,
    start: Arc<Expression>,
    length: Arc<Expression>,
    format: Option<SignalFormat>,
  ) -> RawEditableVariable {
    let mut tags = (*aliases).clone();
    tags.push(tag.clone());
    RawEditableVariable {
      tags: Arc::new(tags),
      endianess,
      start: Arc::new(Mutex::new(start.as_ref().clone())),
      length,
      format,
    }
  }
}

impl EditableVariable for RawEditableVariable {
  fn get_length(&self) -> Arc<Expression> {
    self.length.clone()
  }

  fn as_arc_variable(self: Arc<Self>, add_to_start: Expression) -> Arc<dyn Variable> {
    Arc::new(RawVariable {
      tags: self.tags.clone(),
      endianess: self.endianess,
      start: Arc::new(self.start.lock().unwrap().clone().add_expression(&add_to_start)),
      length: self.length.clone(),
      format: self.format,
    })
  }
}

pub struct RawVariable {
  tags: Arc<Vec<Arc<Tag>>>,

  endianess: Endianess,

  start: Arc<Expression>,
  length: Arc<Expression>,
  format: Option<SignalFormat>,
}

impl Variable for RawVariable {
  fn is_using_tag(&self, tag: &Arc<Tag>) -> bool {
    self.tags.contains(tag)
  }

  fn get_tags(&self) -> Arc<Vec<Arc<Tag>>> {
    self.tags.clone()
  }

  fn get_endianess(&self) -> Endianess {
    self.endianess
  }

  fn get_start(&self) -> Arc<Expression> {
    self.start.clone()
  }

  fn get_length(&self) -> Arc<Expression> {
    self.length.clone()
  }

  fn get_format(&self) -> Option<SignalFormat> {
    self.format
  }

  fn get_value(&self, inst: &dyn VariableInstance) -> Option<Number> {
    inst.get_raw_value()
  }

  fn get_value_as_string(&self, inst: &dyn VariableInstance) -> Option<String> {
    Some(format_number_with_signal_format(&self.get_value(inst)?, self.format))
  }
}
