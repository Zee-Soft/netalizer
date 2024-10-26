use std::sync::{Arc, Mutex};

use binary_parser::{
  Endianess, Expression, RawVariable, Tag, ThreePackVariable, Variable, VariableInstance,
};

use crate::traits::EditableVariable;

#[derive(Clone)]
pub struct ThreePackEditableVariable {
  tags: Arc<Vec<Arc<Tag>>>,

  start: Arc<Mutex<Expression>>,
  case: u32,
}

lazy_static::lazy_static! {
  static ref THREE_PACK_LENGTH: Arc<Expression> = Arc::new(Expression::Constant(8.0));
}

impl ThreePackEditableVariable {
  pub fn new(
    tags: Arc<Vec<Arc<Tag>>>,
    start: Arc<Expression>,
    case: u32,
  ) -> ThreePackEditableVariable {
    ThreePackEditableVariable {
      tags,

      start: Arc::new(Mutex::new(start.as_ref().clone())),
      case,
    }
  }
}

impl EditableVariable for ThreePackEditableVariable {
  fn get_length(&self) -> Arc<Expression> {
    THREE_PACK_LENGTH.clone()
  }

  fn as_arc_variable(self: Arc<Self>, add_to_start: Expression) -> Arc<dyn Variable> {
    Arc::new(ThreePackVariable::new(
      self.tags.clone(),
      Arc::new(self.start.lock().unwrap().clone().add(&add_to_start)),
      self.case.clone(),
    ))
  }
}
