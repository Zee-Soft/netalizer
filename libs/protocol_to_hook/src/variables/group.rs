use std::sync::{Arc, Mutex, RwLock};

use binary_parser::{
  Endianess, Expression, Number, State, StaticSchemaBuilder, StringFormat, Tag, Variable,
  VariableInstance,
};

use crate::traits::EditableVariable;

#[derive(Debug, Clone)]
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
      start: Arc::new(self.start.lock().unwrap().clone().add(&add_to_start)),
      length: self.length.clone(),
    })
  }
}

#[derive(Debug)]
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

  fn get_instance(
    self: Arc<Self>,
    start: u64,
    state: Arc<RwLock<dyn State>>,
  ) -> Arc<dyn VariableInstance> {
    Arc::new(GroupInstance::new(state, start, self.clone()))
  }
}

#[derive(Debug)]
pub struct GroupInstance {
  location: u64,
  state: Arc<RwLock<dyn State>>,
  variable: Arc<Group>,
}

impl GroupInstance {
  pub fn new(state: Arc<RwLock<dyn State>>, location: u64, variable: Arc<Group>) -> GroupInstance {
    GroupInstance {
      state,
      location,
      variable,
    }
  }
}

impl VariableInstance for GroupInstance {
  fn get_variable(&self) -> Arc<dyn Variable> {
    self.variable.clone()
  }

  fn get_start(&self) -> u64 {
    self.location
  }

  fn get_end(&self) -> u64 {
    self.location + self.get_length()
  }

  fn get_length(&self) -> u64 {
    self
      .state
      .read()
      .unwrap()
      .solve(&self.variable.get_length())
      .unwrap_or(0.0) as u64
  }

  fn get_raw_value(&self) -> Option<Number> {
    self.state.read().unwrap().get_value_range(
      self.location,
      self.location
        + self
          .state
          .read()
          .unwrap()
          .solve(&self.variable.as_ref().get_length())
          .unwrap_or(0.0) as u64,
      self.variable.as_ref().get_endianess() == Endianess::BigEndian,
    )
  }

  fn get_value(&self) -> Option<Number> {
    self.get_raw_value().map(|f| f as f64)
  }

  fn get_value_as_string(&self, _format: StringFormat) -> Option<String> {
    Some(self.get_value()?.to_string())
  }
}
