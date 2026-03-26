#![allow(dead_code)]

use std::sync::{Arc, Mutex};

use binary_parser::{
  Endianess, Expression, Number, StaticSchemaBuilder, Tag, Variable, VariableInstance,
};

use crate::traits::EditableVariable;

#[derive(Clone)]
pub struct EditableGroup {
  pub tags: Arc<Vec<Arc<Tag>>>,

  pub endianess: Endianess,
  pub variables: Arc<Vec<Arc<dyn Variable>>>,

  pub start: Arc<Mutex<Expression>>,
  pub length: Arc<Expression>,
}

impl EditableGroup {
  pub fn new(
    tags: Arc<Vec<Arc<Tag>>>,
    endianess: Endianess,
    variables: Arc<Vec<Arc<dyn Variable>>>,
    start: Arc<Expression>,
    length: Option<Arc<Expression>>,
  ) -> EditableGroup {
    EditableGroup {
      tags,
      endianess,
      variables: variables.clone(),
      start: Arc::new(Mutex::new(start.as_ref().clone())),
      length: length.unwrap_or_else(|| {
        Arc::new(StaticSchemaBuilder::calculate_length_expression_rec(
          &variables[..],
        ))
      }),
    }
  }

  pub fn get_variables(&self) -> Arc<Vec<Arc<dyn Variable>>> {
    self.variables.clone()
  }
}

impl EditableVariable for EditableGroup {
  fn get_length(&self) -> Arc<Expression> {
    self.length.clone()
  }

  fn as_arc_variable(self: Arc<Self>, add_to_start: Expression) -> Arc<dyn Variable> {
    Arc::new(Group {
      tags: self.tags.clone(),
      endianess: self.endianess,
      variables: self.variables.clone(),
      start: Arc::new(self.start.lock().unwrap().clone().add_expression(&add_to_start)),
      length: self.length.clone(),
    })
  }
}

pub struct Group {
  pub tags: Arc<Vec<Arc<Tag>>>,

  pub endianess: Endianess,
  pub variables: Arc<Vec<Arc<dyn Variable>>>,

  pub start: Arc<Expression>,
  pub length: Arc<Expression>,
}

impl Group {
  pub fn new(
    tags: Arc<Vec<Arc<Tag>>>,
    endianess: Endianess,
    variables: Arc<Vec<Arc<dyn Variable>>>,
    start: Arc<Expression>,
    length: Option<Arc<Expression>>,
  ) -> Group {
    Group {
      tags,
      endianess,
      variables: variables.clone(),
      start,
      length: length.unwrap_or_else(|| {
        Arc::new(StaticSchemaBuilder::calculate_length_expression_rec(
          &variables[..],
        ))
      }),
    }
  }

  pub fn get_variables(&self) -> Arc<Vec<Arc<dyn Variable>>> {
    self.variables.clone()
  }
}

impl Variable for Group {
  fn is_using_tag(&self, tag: &Arc<Tag>) -> bool {
    self.tags.contains(tag)
  }

  fn get_tags(&self) -> Arc<Vec<Arc<Tag>>> {
    self.tags.clone()
  }

  fn get_endianess(&self) -> Endianess {
    self.endianess
  }

  fn get_start(&self) -> Arc<Expression> {
    self.start.clone()
  }

  fn get_length(&self) -> Arc<Expression> {
    self.length.clone()
  }

  fn get_value(&self, inst: &dyn VariableInstance) -> Option<Number> {
    inst.get_raw_value()
  }

  fn get_value_as_string(&self, inst: &dyn VariableInstance) -> Option<String> {
    Some(self.get_value(inst)?.to_string())
  }
}
