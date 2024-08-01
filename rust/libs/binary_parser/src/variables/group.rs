use crate::schemas::statics_schema::calculate_length_expression_rec;
use crate::tags::Tag;
use crate::traits::VariableInstance;
use crate::traits::{Endianess, Variable};
use crate::Expression;

pub struct Group {
  pub aliases: std::rc::Rc<Vec<std::sync::Arc<Tag>>>,
  pub tag: std::sync::Arc<Tag>,

  pub endianess: Endianess,
  pub variables: std::rc::Rc<Vec<std::rc::Rc<dyn Variable>>>,

  pub start: std::rc::Rc<Expression>,
  pub length: std::rc::Rc<Expression>,
}

impl Group {
  pub fn new(
    aliases: std::rc::Rc<Vec<std::sync::Arc<Tag>>>,
    tag: std::sync::Arc<Tag>,
    endianess: Endianess,
    variables: std::rc::Rc<Vec<std::rc::Rc<dyn Variable>>>,
    start: std::rc::Rc<Expression>,
    length: Option<std::rc::Rc<Expression>>,
  ) -> Group {
    Group {
      aliases,
      tag,
      endianess,
      variables: variables.clone(),
      start,
      length: length
        .unwrap_or_else(|| std::rc::Rc::new(calculate_length_expression_rec(&variables[..]))),
    }
  }

  pub fn get_variables(&self) -> std::rc::Rc<Vec<std::rc::Rc<dyn Variable>>> {
    self.variables.clone()
  }
}

impl Variable for Group {
  fn is_using_tag(&self, tag: &std::sync::Arc<Tag>) -> bool {
    self.tag == *tag
  }

  fn get_tags(&self) -> std::rc::Rc<Vec<std::sync::Arc<Tag>>> {
    self.aliases.clone()
  }

  fn get_endianess(&self) -> Endianess {
    self.endianess
  }

  fn get_start(&self) -> std::rc::Rc<Expression> {
    self.start.clone()
  }

  fn get_length(&self) -> std::rc::Rc<Expression> {
    self.length.clone()
  }

  fn get_value(&self, inst: &dyn VariableInstance) -> Option<f64> {
    inst.get_raw_value().map(|f| f as f64)
  }

  fn get_value_as_string(&self, inst: &dyn VariableInstance) -> Option<String> {
    Some(self.get_value(inst)?.to_string())
  }
}
