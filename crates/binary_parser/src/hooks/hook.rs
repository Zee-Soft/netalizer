use std::sync::Arc;

use crate::expression::Expression;
use crate::tags::Tag;
use crate::traits::{Schema, SchemaInitializer};

#[derive(Debug)]
pub struct Hook {
  schema: Arc<dyn Schema>,
  expression: Arc<Expression>,
  location: Arc<Tag>,
}

impl Hook {
  pub fn new(
    schema: Arc<dyn SchemaInitializer>,
    expression: Arc<Expression>,
    location: Arc<Tag>,
  ) -> Hook {
    Hook {
      schema: schema.init(),
      expression,
      location,
    }
  }
  pub fn get_schema(&self) -> Arc<dyn Schema> {
    self.schema.clone()
  }

  pub fn get_expression(&self) -> Arc<Expression> {
    self.expression.clone()
  }

  pub fn get_location(&self) -> Arc<Tag> {
    self.location.clone()
  }
}
