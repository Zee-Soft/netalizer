use std::rc::Rc;
use std::sync::Arc;

use crate::tags::Tag;
use crate::traits::VariableInstance;
use crate::traits::{Endianess, Variable};
use crate::Expression;

pub struct RawVariable {
  tags: Rc<Vec<Arc<Tag>>>,

  endianess: Endianess,

  start: Rc<Expression>,
  length: Rc<Expression>,
}

impl RawVariable {
  pub fn new(
    aliases: Rc<Vec<Arc<Tag>>>,
    tag: Arc<Tag>,
    endianess: Endianess,
    start: Rc<Expression>,
    length: Rc<Expression>,
  ) -> RawVariable {
    let mut tags = (*aliases).clone();
    tags.push(tag.clone());
    RawVariable {
      tags: Rc::new(tags),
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

  fn get_tags(&self) -> Rc<Vec<Arc<Tag>>> {
    self.tags.clone()
  }

  fn get_endianess(&self) -> Endianess {
    self.endianess
  }

  fn get_start(&self) -> Rc<Expression> {
    self.start.clone()
  }

  fn get_length(&self) -> Rc<Expression> {
    self.length.clone()
  }

  fn get_value(&self, inst: &dyn VariableInstance) -> Option<f64> {
    inst.get_raw_value().map(|f| f as f64)
  }

  fn get_value_as_string(&self, inst: &dyn VariableInstance) -> Option<String> {
    Some(self.get_value(inst)?.to_string())
  }
}
