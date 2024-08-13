use std::sync::Arc;

use binary_parser::{Hook, Tag, VariableSchema};
use expression_parser::gen_expression;
use extend_processing::extend_processing;
use gen_segments::gen_schema_from_protocol;
use serde_decoding::gen_protocol_from_yml;
use state_extractor::extract_state_from_file;

mod expression_parser;
mod extend_processing;
mod gen_segments;
mod preprocessor;
mod serde_decoding;
mod state_extractor;
mod variable_selector;

use anyhow::{Context, Result};

pub fn gen_hook_from_yml_string(yml: &String) -> Result<Vec<Hook>> {
  let protocol_file = gen_protocol_from_yml(yml)?;
  let preprocessed_file = preprocessor::preprocessor(protocol_file)?;
  let protocol_file = extend_processing(preprocessed_file)?;
  let states = extract_state_from_file(&protocol_file);
  let hooks = protocol_file.hooks.clone();
  let segment = gen_schema_from_protocol(protocol_file, &states).context("No segment found")?;
  Ok(
    hooks
      .as_deref()
      .unwrap_or_default()
      .iter()
      .map(|x| -> Result<Hook> {
        Ok(Hook::new(
          Arc::new(VariableSchema::new(segment.clone())?),
          Arc::new(gen_expression(&x.expression, &states, "")),
          Tag::get_tag(x.location.as_str()),
        ))
      })
      .collect::<Result<Vec<Hook>>>()?,
  )
}

pub fn gen_hook_from_yml_string_without_preprocessing(yml: &String) -> Result<VariableSchema> {
  let protocol_file = gen_protocol_from_yml(yml)?;
  let states = extract_state_from_file(&protocol_file);
  let segment = gen_schema_from_protocol(protocol_file, &states);
  VariableSchema::new(segment.context("No segment found")?)
}

#[cfg(test)]
mod tests {
  use std::{env, fs};

  use crate::gen_hook_from_yml_string;

  #[test]
  fn it_works() -> Result<(), Box<dyn std::error::Error>> {
    let path = env::current_dir()
      .unwrap()
      .join("files")
      .join("ethernet")
      .join("ethernet.yml");
    println!("reading file: {:#?}", path);
    let yml = fs::read_to_string(path).unwrap();

    let protocol = gen_hook_from_yml_string(&yml)?;

    println!("\n\n{:#?}", protocol);

    Ok(())
  }
}
