use crate::expression::Expression;
use crate::tags::Tag;
use crate::traits::Schema;

#[derive(Debug)]
pub struct Hook {
  schema: std::sync::Arc<dyn Schema>,
  expression: std::sync::Arc<Expression>,
  location: std::sync::Arc<Tag>,
}

impl Hook {
  pub fn new(
    schema: std::sync::Arc<dyn Schema>,
    expression: std::sync::Arc<Expression>,
    location: std::sync::Arc<Tag>,
  ) -> Hook {
    Hook {
      schema,
      expression,
      location,
    }
  }
  pub fn get_schema(&self) -> std::sync::Arc<dyn Schema> {
    self.schema.clone()
  }

  pub fn get_expression(&self) -> std::sync::Arc<Expression> {
    self.expression.clone()
  }

  pub fn get_location(&self) -> std::sync::Arc<Tag> {
    self.location.clone()
  }
}
