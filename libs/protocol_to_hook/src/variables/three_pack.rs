use std::sync::{Arc, Mutex};

use binary_parser::{Expression, Tag, ThreePackVariable, Variable};

use crate::traits::EditableVariable;

use std::sync::LazyLock;

#[derive(Debug, Clone)]
pub struct ThreePackEditableVariable {
  tags: Arc<Vec<Arc<Tag>>>,

  start: Arc<Mutex<Expression>>,
  case: u32,
}

static THREE_PACK_LENGTH: LazyLock<Arc<Expression>> =
  LazyLock::new(|| Arc::new(Expression::Constant(8.0)));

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
