use std::{rc::Rc, sync::Arc};

extern crate binary_parser;
use binary_parser::{Endianess, Expression, Tag, Variable, VariableInstance};

enum LoopTypes {
  For(Rc<Expression>),
  While(Rc<Expression>),
  DoWhile(Rc<Expression>),
}

enum FieldType {
  Signal,
  Group(Vec<Decoding>),
  Switch(std::collections::HashMap<u64, Vec<Decoding>>),
  Loop(LoopTypes, Vec<Decoding>),
  ElseIf(Vec<Decoding>),
}

pub(crate) struct Decoding {
  aliases: Vec<Arc<Tag>>,
  tags: Arc<Tag>,

  variable_type: String,

  short_name: String,
  long_name: String,

  enabled: Option<Rc<Expression>>,

  start: Rc<Expression>,
  length: Rc<Expression>,
  endianess: Endianess,

  fields_type: Vec<Decoding>,

  // display
  unit: String,
  format: String,
  summery: bool,
  states: std::collections::HashMap<u64, String>,
}

impl Variable for Decoding {
  fn is_using_tag(&self, tag: &Arc<Tag>) -> bool {
    self.tags == *tag || self.aliases.contains(tag)
  }

  fn get_short_name(&self) -> String {
    self.short_name.clone()
  }

  fn get_long_name(&self) -> String {
    self.long_name.clone()
  }

  fn get_unit(&self) -> String {
    self.unit.clone()
  }

  fn get_start(&self) -> Rc<Expression> {
    self.start.clone()
  }

  fn get_length(&self) -> Rc<Expression> {
    self.length.clone()
  }

  fn get_endianess(&self) -> Endianess {
    self.endianess
  }

  fn get_value(&self, inst: &dyn VariableInstance) -> Option<f64> {
    inst.get_raw_value().map(|f| f as f64)
  }

  fn get_value_as_string(&self, inst: &dyn VariableInstance) -> Option<String> {
    Some(self.get_value(inst)?.to_string())
  }
}
