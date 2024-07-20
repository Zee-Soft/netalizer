use std::{rc::Rc, sync::Arc};

use crate::{expression_parser::gen_expression_option, serde_decoding::Variable};
use binary_parser::{Endianess, RawVariable, Tag};

pub fn str_to_tag(x: &String) -> Arc<Tag> {
  Tag::get_tag(x)
}

pub fn get_variable(variable: &Variable) -> Rc<dyn binary_parser::Variable> {
  Rc::new(RawVariable::new(
    Rc::new(
      variable
        .aliases
        .as_ref()
        .map_or(vec![], |x| x.iter().map(str_to_tag).collect()),
    ),
    variable.tag.as_ref().map_or_else(
      || variable.name.as_ref().map_or(Tag::get_tag(""), str_to_tag),
      str_to_tag,
    ),
    if variable.endian.as_ref().map_or(true, |x| x == "big") {
      Endianess::BigEndian
    } else {
      Endianess::LittleEndian
    },
    Rc::new(gen_expression_option(&variable.start)),
    Rc::new(gen_expression_option(&variable.length)),
  ))
}
