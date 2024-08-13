use std::{collections::HashMap, sync::Arc};

use crate::{expression_parser::gen_expression_option, serde_decoding::Variable};
use binary_parser::{Endianess, RawVariable, Tag};

pub fn get_full_path_tag_as_string(x: &String, tag_path: &String) -> String {
  if tag_path.len() > 0 {
    format!("{}.{}", tag_path, x)
  } else {
    x.clone()
  }
}

pub fn get_full_path_tag(x: &String, tag_path: &String) -> Arc<Tag> {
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
  tag_path: &String,
) -> String {
  get_full_path_tag_as_string(&get_tag_string(tag, name), tag_path)
}

#[allow(dead_code)]
pub fn get_full_path_tag_from_name(
  tag: &Option<String>,
  name: &Option<String>,
  tag_path: &String,
) -> Arc<Tag> {
  get_full_path_tag(&get_tag_string(tag, name), tag_path)
}

pub fn get_variable(
  variable: &Variable,
  states: &HashMap<String, u64>,
  tag_path: &String,
) -> Arc<dyn binary_parser::Variable> {
  let tag = get_full_path_tag_from_name_as_string(&variable.tag, &variable.name, tag_path);
  Arc::new(RawVariable::new(
    Arc::new(
      variable
        .aliases
        .as_ref()
        .map_or(vec![], |x| x.iter().map(|x| Tag::get_tag(x)).collect()),
    ),
    Tag::get_tag(tag.as_str()),
    if variable.endian.as_ref().map_or(true, |x| x == "big") {
      Endianess::BigEndian
    } else {
      Endianess::LittleEndian
    },
    Arc::new(gen_expression_option(&variable.start, states, tag.as_str())),
    Arc::new(gen_expression_option(
      &variable.length,
      states,
      tag.as_str(),
    )),
  ))
}
