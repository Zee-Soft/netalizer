use std::sync::Arc;

use binary_parser::{Expression, Variable};

pub trait EditableVariable {
  fn get_length(&self) -> Arc<Expression>;

  fn as_arc_variable(self: Arc<Self>, add_to_expression: Expression) -> Arc<dyn Variable>;
}

impl std::fmt::Debug for dyn EditableVariable {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "EditableVariable")
  }
}
