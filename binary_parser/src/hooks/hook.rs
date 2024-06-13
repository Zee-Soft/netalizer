use crate::expression::Expression;
use crate::tags::Tag;
use crate::traits::Schema;

pub struct Hook {
  schema: std::rc::Rc<dyn Schema>,
  expression: std::rc::Rc<Expression>,
  location: std::sync::Arc<Tag>,
}

impl Hook {
  pub fn new(
    schema: std::rc::Rc<dyn Schema>,
    expression: std::rc::Rc<Expression>,
    location: std::sync::Arc<Tag>,
  ) -> Hook {
    Hook {
      schema,
      expression,
      location,
    }
  }
  pub fn get_schema(&self) -> std::rc::Rc<dyn Schema> {
    self.schema.clone()
  }

  pub fn get_expression(&self) -> std::rc::Rc<Expression> {
    self.expression.clone()
  }

  pub fn get_location(&self) -> std::sync::Arc<Tag> {
    self.location.clone()
  }
}
