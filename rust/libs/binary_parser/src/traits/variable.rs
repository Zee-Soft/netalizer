use std::sync::Arc;

use core::fmt::Debug;

use crate::expression::Number;
use crate::tags::Tag;
use crate::{Expression, VariableType};

#[derive(PartialEq, Clone, Copy)]
pub enum Endianess {
  BigEndian,
  LittleEndian,
}

pub trait Variable: Send + Sync {
  fn is_using_tag(&self, tag: &Arc<Tag>) -> bool;
  fn get_tags(&self) -> Arc<Vec<Arc<Tag>>>;

  fn get_start(&self) -> Arc<Expression>;
  fn get_length(&self) -> Arc<Expression>;
  fn get_endianess(&self) -> Endianess;

  fn get_value(&self, inst: &dyn VariableInstance) -> Option<Number>;
  fn get_value_as_string(&self, inst: &dyn VariableInstance) -> Option<String> {
    self.get_value(inst).map(|f| f.to_string())
  }
}

impl Debug for dyn Variable {
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    // f.debug_struct("Variable")
    // .field("Tags", &self.get_tags())
    // .field("Start", &self.get_start())
    // .field("Length", &self.get_length())
    // .finish_non_exhaustive()
    write!(
      f,
      "Variable{{ Tag: {:?}, Len: {:?}, Start: {:?}, .. }}",
      self.get_tags(),
      self.get_length(),
      self.get_start()
    )
  }
}

pub enum StringFormat {
  None,
  Default,
  Hex,
  Decimal,
  HexDecimal,
  TrueFalse,
}

pub trait VariableInstance: Send + Sync {
  fn get_variable(&self) -> Arc<dyn Variable>;
  fn get_start(&self) -> u64;
  fn get_end(&self) -> u64;
  fn get_length(&self) -> u64;

  fn get_raw_value(&self) -> Option<Number>;
  fn get_value(&self) -> Option<Number>;
  fn get_value_as_string(&self, format: StringFormat) -> Option<String>;

  fn get_variable_value(&self, tag_type: &VariableType) -> Option<Number> {
    match tag_type {
      VariableType::Value => self.get_value(),
      VariableType::Start => Some(self.get_start() as Number),
      VariableType::End => Some(self.get_end() as Number),
      VariableType::Length => Some(self.get_length() as Number),
    }
  }
}

impl Debug for dyn VariableInstance {
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    let mut binding = f.debug_struct("VariableInstance");
    let mut format = binding.field("Variable", &self.get_variable());

    if let Some(value) = self.get_value() {
      format.field("Value", &value);
    } else {
      format.field("Value", &(None as Option<Number>));
    }

    format.finish()
  }
}
