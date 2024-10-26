use std::{collections::HashMap, sync::Arc};

use crate::serde_decoding::{self, Variable};
use crate::variables::RawEditableVariable;
use crate::ExpressionValue;
use crate::{expression_parser::gen_expression_option, traits::EditableVariable};

use crate::segment_gen::segment_builder::SchemaVar;
use binary_parser::{Endianess, Expression, Tag, ThreePackVariable};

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

pub fn get_variable<'a>(
  change_buffer_position: bool,
  variable: &Variable,
  states: &HashMap<String, u64>,
  tag_path: &String,
) -> Vec<SchemaVar> {
  let tag = get_full_path_tag_from_name_as_string(&variable.tag, &variable.name, tag_path);

  if let Some(variable_type) = &variable.variable_type {
    match &variable_type {
      serde_decoding::VariableType::Raw => vec![SchemaVar::new(
        get_raw_variable(
          &variable.aliases,
          &variable.endian,
          &variable.start,
          &variable.length,
          states,
          tag,
        ),
        change_buffer_position,
      )],
      serde_decoding::VariableType::ThreePack {
        first,
        second,
        third,
      } => get_three_pack_variable(variable, first, second, third, states, tag),
    }
  } else {
    vec![SchemaVar::new(
      get_raw_variable(
        &variable.aliases,
        &variable.endian,
        &variable.start,
        &variable.length,
        states,
        tag,
      ),
      change_buffer_position,
    )]
  }
}

fn get_raw_variable(
  aliases: &Option<Vec<String>>,
  endian: &Option<serde_decoding::Endianess>,
  start: &Option<ExpressionValue>,
  length: &Option<ExpressionValue>,
  states: &HashMap<String, u64>,
  tag: String,
) -> Arc<dyn EditableVariable> {
  Arc::new(RawEditableVariable::new(
    Arc::new(
      aliases
        .as_ref()
        .map_or(vec![], |x| x.iter().map(|x| Tag::get_tag(x)).collect()),
    ),
    Tag::get_tag(tag.as_str()),
    endian.as_ref().map_or(Endianess::BigEndian, |x| match x {
      serde_decoding::Endianess::Big => Endianess::BigEndian,
      serde_decoding::Endianess::Little => Endianess::LittleEndian,
    }),
    Arc::new(gen_expression_option(&start, states, tag.as_str())),
    Arc::new(gen_expression_option(&length, states, tag.as_str())),
  ))
}

fn get_three_pack_variable(
  variable: &Variable,
  first: &serde_decoding::ThreePackVariable,
  second: &serde_decoding::ThreePackVariable,
  third: &serde_decoding::ThreePackVariable,
  states: &HashMap<String, u64>,
  tag: String,
) -> Vec<SchemaVar> {
  let holder = get_raw_variable(
    &variable.aliases,
    &variable.endian,
    &variable.start,
    &variable.length,
    &states,
    tag,
  );
  let first = get_raw_variable(
    &first.aliases,
    &first.endian,
    &variable.start,
    &Some(ExpressionValue::String("8".to_string())),
    states,
    get_full_path_tag_from_name_as_string(&first.tag, &first.name, tag.as_str()),
  );
  let second = get_raw_variable(
    &second.aliases,
    &second.endian,
    &variable.start,
    &Some(ExpressionValue::String("8".to_string())),
    states,
    get_full_path_tag_from_name_as_string(&second.tag, &second.name, tag.as_str()),
  );
  let third = get_raw_variable(
    &third.aliases,
    &third.endian,
    &variable.start,
    &Some(ExpressionValue::String("8".to_string())),
    states,
    get_full_path_tag_from_name_as_string(&third.tag, &third.name, tag.as_str()),
  );

  let mut variables = vec![];
  variables.push(SchemaVar::new(first, true));
  variables.push(SchemaVar::new(second, false));
  variables.push(SchemaVar::new(third, false));

  variables
}
