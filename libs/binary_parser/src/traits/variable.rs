use crate::expression::Number;
use crate::tags::Tag;
use crate::Expression;

#[derive(PartialEq, Clone, Copy)]
pub enum Endianess {
  BigEndian,
  LittleEndian,
}

pub trait Variable {
  fn is_using_tag(&self, tag: &std::sync::Arc<Tag>) -> bool;
  fn get_tags(&self) -> std::rc::Rc<Vec<std::sync::Arc<Tag>>>;

  fn get_start(&self) -> std::rc::Rc<Expression>;
  fn get_length(&self) -> std::rc::Rc<Expression>;
  fn get_endianess(&self) -> Endianess;

  fn get_value(&self, inst: &dyn VariableInstance) -> Option<Number>;
  fn get_value_as_string(&self, inst: &dyn VariableInstance) -> Option<String> {
    self.get_value(inst).map(|f| f.to_string())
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

pub trait VariableInstance {
  fn get_variable(&self) -> Option<std::rc::Rc<dyn Variable>>;
  fn get_start(&self) -> u64;
  fn get_end(&self) -> u64;
  fn get_length(&self) -> u64;

  fn get_raw_value(&self) -> Option<u64>;
  fn get_value(&self) -> Option<Number>;
  fn get_value_as_string(&self, format: StringFormat) -> Option<String>;

  fn get_child(&self, tag: &std::sync::Arc<Tag>) -> Option<std::rc::Rc<dyn VariableInstance>>;
  fn get_children(&self) -> Vec<std::rc::Rc<dyn VariableInstance>>;
}
