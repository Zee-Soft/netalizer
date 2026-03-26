use std::sync::Arc;

use crate::Expression;
use crate::Number;
use crate::tags::Tag;
use crate::traits::VariableInstance;
use crate::traits::{Endianess, Variable};

pub struct RawVariable {
  tags: Arc<Vec<Arc<Tag>>>,

  endianess: Endianess,

  start: Arc<Expression>,
  length: Arc<Expression>,
}

impl RawVariable {
  pub fn new(
    aliases: Arc<Vec<Arc<Tag>>>,
    tag: Arc<Tag>,
    endianess: Endianess,
    start: Arc<Expression>,
    length: Arc<Expression>,
  ) -> RawVariable {
    let mut tags = (*aliases).clone();
    tags.push(tag.clone());
    RawVariable {
      tags: Arc::new(tags),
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

  fn get_value(&self, inst: &dyn VariableInstance) -> Option<Number> {
    inst.get_raw_value()
  }

  fn get_value_as_string(&self, inst: &dyn VariableInstance) -> Option<String> {
    Some(self.get_value(inst)?.to_string())
  }
}
