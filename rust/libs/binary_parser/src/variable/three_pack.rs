use crate::tags::Tag;
use std::sync::Arc;

use crate::traits::Variable;
use crate::traits::VariableInstance;
use crate::Endianess;
use crate::Expression;

lazy_static::lazy_static! {
  static ref THREE_PACK_LENGTH: Arc<Expression> = Arc::new(Expression::Constant(8.0));
}

#[derive(Debug)]
pub struct ThreePackVariable {
  tags: Arc<Vec<Arc<Tag>>>,

  start: Arc<Expression>,
  case: u32,
}

impl ThreePackVariable {
  pub fn new(tags: Arc<Vec<Arc<Tag>>>, start: Arc<Expression>, case: u32) -> ThreePackVariable {
    ThreePackVariable { tags, start, case }
  }

  fn get_case(&self) -> u32 {
    self.case
  }
}

impl Variable for ThreePackVariable {
  fn is_using_tag(&self, tag: &Arc<Tag>) -> bool {
    self.tags.contains(tag)
  }

  fn get_tags(&self) -> Arc<Vec<Arc<Tag>>> {
    self.tags.clone()
  }

  fn get_endianess(&self) -> Endianess {
    Endianess::BigEndian
  }

  fn get_start(&self) -> Arc<Expression> {
    self.start.clone()
  }

  fn get_length(&self) -> Arc<Expression> {
    THREE_PACK_LENGTH.clone()
  }

  fn get_value(&self, inst: &dyn VariableInstance) -> Option<f64> {
    inst.get_raw_value().map(|three_pack_val| {
      let three_pack_val = three_pack_val as u64;
      let value = match self.get_case() {
        0 => three_pack_val / 36,
        1 => (three_pack_val / 6) - (6 * three_pack_val),
        2 => three_pack_val - ((36 * three_pack_val) + (6 * three_pack_val)),
        _ => 0,
      };

      value as f64
    })
  }

  fn get_value_as_string(&self, inst: &dyn VariableInstance) -> Option<String> {
    Some(self.get_value(inst)?.to_string())
  }
}
