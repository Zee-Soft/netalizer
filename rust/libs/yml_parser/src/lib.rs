use binary_parser::VariableSchema;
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

pub fn gen_protocol_from_yml_string(
  yml: &String,
) -> Result<VariableSchema, Box<dyn std::error::Error>> {
  let protocol_file = gen_protocol_from_yml(yml)?;
  let preprocessed_file = preprocessor::preprocessor(protocol_file)?;
  let protocol_file = extend_processing(preprocessed_file)?;
  let states = extract_state_from_file(&protocol_file);
  let segment = gen_schema_from_protocol(protocol_file, &states);
  VariableSchema::new(segment.ok_or(Box::<dyn std::error::Error>::from("No segment found"))?)
}

pub fn gen_protocol_from_yml_string_without_preprocessing(
  yml: &String,
) -> Result<VariableSchema, Box<dyn std::error::Error>> {
  let protocol_file = gen_protocol_from_yml(yml)?;
  let states = extract_state_from_file(&protocol_file);
  let segment = gen_schema_from_protocol(protocol_file, &states);
  VariableSchema::new(segment.ok_or(Box::<dyn std::error::Error>::from("No segment found"))?)
}

#[cfg(test)]
mod tests {
  use std::{env, fs};

  use crate::gen_protocol_from_yml_string;

  #[test]
  fn it_works() -> Result<(), Box<dyn std::error::Error>> {
    let path = env::current_dir()
      .unwrap()
      .join("files")
      .join("ethernet")
      .join("ethernet.yml");
    println!("reading file: {:#?}", path);
    let yml = fs::read_to_string(path).unwrap();

    let protocol = gen_protocol_from_yml_string(&yml)?;

    println!("\n\n{:#?}", protocol);

    Ok(())
  }
}
