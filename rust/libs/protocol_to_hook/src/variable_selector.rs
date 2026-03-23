//! Tag path construction and variable instantiation utilities.
//!
//! Handles two concerns:
//! 1. **Tag derivation**: resolving `tag`/`name` into a programmatic identifier
//! 2. **Path building**: constructing dot-separated hierarchical paths (e.g. `ipv4.flags.df`)
//!
//! Also provides `get_variable()` which creates a `RawEditableVariable` from a YAML Variable
//! definition, wiring up aliases, endianess, start/length expressions.

use std::{collections::HashMap, sync::Arc};

use binary_parser::SignalFormat;

use crate::serde_decoding::Variable;
use crate::variables::RawEditableVariable;
use crate::{expression_parser::gen_expression_option, traits::EditableVariable};

use binary_parser::{Endianess, Tag};

/// Builds a full dot-separated tag path: `"{tag_path}.{x}"`, or just `x` if tag_path is empty.
pub fn get_full_path_tag_as_string(x: &str, tag_path: &str) -> String {
  if tag_path.len() > 0 {
    format!("{}.{}", tag_path, x)
  } else {
    x.to_string()
  }
}

/// Same as `get_full_path_tag_as_string` but returns a `Tag` object.
pub fn get_full_path_tag(x: &str, tag_path: &str) -> Arc<Tag> {
  Tag::get_tag(&get_full_path_tag_as_string(x, tag_path))
}

/// Resolves the variable's tag: use explicit `tag` if present, otherwise derive from `name`
/// by lowercasing and removing spaces.
pub fn get_tag_string(tag: &Option<String>, name: &Option<String>) -> String {
  if let Some(tag) = tag {
    tag.clone()
  } else {
    name
      .as_deref()
      .unwrap_or_default()
      .chars()
      .filter(|c| *c != ' ')
      .flat_map(|c| c.to_lowercase())
      .collect()
  }
}

/// Derive tag from name, then build full path.
pub fn get_full_path_tag_from_name_as_string(
  tag: &Option<String>,
  name: &Option<String>,
  tag_path: &str,
) -> String {
  get_full_path_tag_as_string(&get_tag_string(tag, name), tag_path)
}

/// Derive tag from name, build full path, return as Tag object.
pub fn get_full_path_tag_from_name(
  tag: &Option<String>,
  name: &Option<String>,
  tag_path: &str,
) -> Arc<Tag> {
  get_full_path_tag(&get_tag_string(tag, name), tag_path)
}

/// Creates a `RawEditableVariable` from a YAML Variable definition.
/// Wires up: tag path, aliases, endianess, and compiles start/length expressions.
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
    variable
      .format
      .as_deref()
      .and_then(|s| s.parse::<SignalFormat>().ok()),
  ))
}
