use std::sync::{Arc, Mutex};

use binary_parser::{Endianess, Expression, Tag, Variable, VariableInstance};

use crate::traits::EditableVariable;

#[derive(Clone)]
pub struct RawEditableVariable {
  tags: Arc<Vec<Arc<Tag>>>,

  endianess: Endianess,

  start: Arc<Mutex<Expression>>,
  length: Arc<Expression>,
}

impl RawEditableVariable {
  pub fn new(
    aliases: Arc<Vec<Arc<Tag>>>,
    tag: Arc<Tag>,
    endianess: Endianess,
    start: Arc<Expression>,
    length: Arc<Expression>,
  ) -> RawEditableVariable {
    let mut tags = (*aliases).clone();
    tags.push(tag.clone());
    RawEditableVariable {
      tags: Arc::new(tags),
      endianess,
      start: Arc::new(Mutex::new(start.as_ref().clone())),
      length,
    }
  }
}

impl EditableVariable for RawEditableVariable {
  fn get_length(&self) -> Arc<Expression> {
    self.length.clone()
  }

  fn as_arc_variable(self: Arc<Self>, add_to_start: Expression) -> Arc<dyn Variable> {
    Arc::new(RawVariable::new(
      self.tags.clone(),
      self.endianess,
      Arc::new(self.start.lock().unwrap().clone().add(&add_to_start)),
      self.length.clone(),
    ))
  }
}

pub struct RawVariable {
  tags: Arc<Vec<Arc<Tag>>>,

  endianess: Endianess,

  start: Arc<Expression>,
  length: Arc<Expression>,
}

impl RawVariable {
  pub fn new(
    tags: Arc<Vec<Arc<Tag>>>,
    endianess: Endianess,
    start: Arc<Expression>,
    length: Arc<Expression>,
  ) -> RawVariable {
    RawVariable {
      tags,
      endianess,
      start,
      length,
    }
  }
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

  fn get_value(&self, inst: &dyn VariableInstance) -> Option<f64> {
    inst.get_raw_value().map(|f| f as f64)
  }

  fn get_value_as_string(&self, inst: &dyn VariableInstance) -> Option<String> {
    Some(self.get_value(inst)?.to_string())
  }
}
