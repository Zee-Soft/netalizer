use crate::schemas::statics_schema::calculate_length_expression_rec;
use crate::tags::Tag;
use crate::traits::VariableInstance;
use crate::traits::{Endianess, Variable};
use crate::Expression;

pub struct Group {
  pub aliases: std::sync::Arc<Vec<std::sync::Arc<Tag>>>,
  pub tag: std::sync::Arc<Tag>,

  pub endianess: Endianess,
  pub variables: std::sync::Arc<Vec<std::sync::Arc<dyn Variable>>>,

  pub start: std::sync::Arc<Expression>,
  pub length: std::sync::Arc<Expression>,
}

impl Group {
  pub fn new(
    aliases: std::sync::Arc<Vec<std::sync::Arc<Tag>>>,
    tag: std::sync::Arc<Tag>,
    endianess: Endianess,
    variables: std::sync::Arc<Vec<std::sync::Arc<dyn Variable>>>,
    start: std::sync::Arc<Expression>,
    length: Option<std::sync::Arc<Expression>>,
  ) -> Group {
    Group {
      aliases,
      tag,
      endianess,
      variables: variables.clone(),
      start,
      length: length
        .unwrap_or_else(|| std::sync::Arc::new(calculate_length_expression_rec(&variables[..]))),
    }
  }

  pub fn get_variables(&self) -> std::sync::Arc<Vec<std::sync::Arc<dyn Variable>>> {
    self.variables.clone()
  }
}

impl Variable for Group {
  fn is_using_tag(&self, tag: &std::sync::Arc<Tag>) -> bool {
    self.tag == *tag
  }

  fn get_tags(&self) -> std::sync::Arc<Vec<std::sync::Arc<Tag>>> {
    self.aliases.clone()
  }

  fn get_endianess(&self) -> Endianess {
    self.endianess
  }

  fn get_start(&self) -> std::sync::Arc<Expression> {
    self.start.clone()
  }

  fn get_length(&self) -> std::sync::Arc<Expression> {
    self.length.clone()
  }

  fn get_value(&self, inst: &dyn VariableInstance) -> Option<f64> {
    inst.get_raw_value().map(|f| f as f64)
  }

  fn get_value_as_string(&self, inst: &dyn VariableInstance) -> Option<String> {
    Some(self.get_value(inst)?.to_string())
  }
}
