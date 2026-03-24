//! The bridge trait between mutable construction-time variables and immutable runtime variables.

use std::sync::Arc;

use binary_parser::{Expression, Variable};

/// A variable under construction that can be finalized into an immutable `Variable`.
///
/// During schema generation, variables have mutable start positions (they accumulate
/// offsets as adjacent variables are laid out). Once the schema is frozen,
/// `as_arc_variable()` adds the final offset and produces an immutable `Variable`.
pub trait EditableVariable {
  /// Returns the bit length expression for this variable.
  fn get_length(&self) -> Arc<Expression>;

  /// Freezes this variable into an immutable `Variable`, adding `add_to_expression`
  /// to its start position. This is the accumulated bit offset from preceding variables.
  fn as_arc_variable(self: Arc<Self>, add_to_expression: Expression) -> Arc<dyn Variable>;
}
