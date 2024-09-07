use std::{collections::HashMap, sync::Arc};

use crate::serde_decoding::Variable;
use crate::variables::RawEditableVariable;
use crate::{expression_parser::gen_expression_option, traits::EditableVariable};

use binary_parser::{Endianess, Tag};

pub fn get_full_path_tag_as_string(x: &str, tag_path: &str) -> String {
  if tag_path.len() > 0 {
    format!("{}.{}", tag_path, x)
  } else {
    x.to_string()
  }
}

pub fn get_full_path_tag(x: &str, tag_path: &str) -> Arc<Tag> {
  Tag::get_tag(&get_full_path_tag_as_string(x, tag_path))
}

pub fn get_tag_string(tag: &Option<String>, name: &Option<String>) -> String {
  if let Some(tag) = tag {
    tag.clone()
  } else {
    name
      .clone()
      .unwrap_or_default()
      .to_lowercase()
      .replace(" ", "")
  }
}

pub fn get_full_path_tag_from_name_as_string(
  tag: &Option<String>,
  name: &Option<String>,
  tag_path: &str,
) -> String {
  get_full_path_tag_as_string(&get_tag_string(tag, name), tag_path)
}

pub fn get_full_path_tag_from_name(
  tag: &Option<String>,
  name: &Option<String>,
  tag_path: &str,
) -> Arc<Tag> {
  get_full_path_tag(&get_tag_string(tag, name), tag_path)
}

pub fn get_variable(
  variable: &Variable,
  states: &HashMap<String, u64>,
  tag_path: &String,
) -> Arc<dyn EditableVariable> {
  let tag = get_full_path_tag_from_name_as_string(&variable.tag, &variable.name, tag_path);
  Arc::new(RawEditableVariable::new(
    Arc::new(
      variable
        .aliases
        .as_ref()
        .map_or(vec![], |x| x.iter().map(|x| Tag::get_tag(x)).collect()),
    ),
    Tag::get_tag(tag.as_str()),
    variable
      .endian
      .as_ref()
      .map_or(Endianess::BigEndian, |x| match x {
        super::serde_decoding::Endianess::Big => Endianess::BigEndian,
        super::serde_decoding::Endianess::Little => Endianess::LittleEndian,
      }),
    Arc::new(gen_expression_option(&variable.start, states, tag.as_str())),
    Arc::new(gen_expression_option(
      &variable.length,
      states,
      tag.as_str(),
    )),
  ))
}
