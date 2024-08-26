use std::sync::Arc;

use binary_parser::{Expression, Variable};

pub trait EditableVariable {
  fn get_length(&self) -> Arc<Expression>;

  fn as_arc_variable(self: Arc<Self>, add_to_expression: Expression) -> Arc<dyn Variable>;
}
