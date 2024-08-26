use std::sync::Arc;

use binary_parser::{Hook, Tag, VariableSchema};
use expression_parser::gen_expression;
use extend_processing::extend_processing;
use segment_gen::gen_schema_from_protocol;
use serde_decoding::gen_protocol_from_yml;
use state_extractor::extract_state_from_file;

mod expression_parser;
mod extend_processing;
mod preprocessor;
mod segment_gen;
mod serde_decoding;
mod state_extractor;
mod traits;
mod variable_selector;
mod variables;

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
        let hook = Hook::new(
          Arc::new(VariableSchema::new(segment.clone())?),
          Arc::new(gen_expression(&x.expression, &states, "")),
          Tag::get_tag(x.location.as_str()),
        );
        Ok(hook)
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

  use std::sync::Arc;

  use binary_parser::{Buffer, Parser};

  use anyhow::{Context, Result};

  #[test]
  fn test_parser() -> Result<()> {
    let path = env::current_dir()
      .context("Failed to get current directory")?
      .join("..")
      .join("..")
      .join("libs")
      .join("yml_parser")
      .join("files")
      .join("frame.yml");

    let yml = fs::read_to_string(path).context("Failed to read frame.yml")?;

    let hooks = gen_hook_from_yml_string(&yml);
    if let Ok(hooks) = hooks {
      let mut parser = hooks
        .into_iter()
        .map(Arc::new)
        .fold(Parser::new(), |mut parser, hook| {
          parser.add_hook(hook);
          parser
        });

      let buffer = Arc::new(Buffer::new(Arc::new(vec![
        1, 63, 128, 185, 102, 0, 0, 0, 0, 4, 74, 139, 41, 2, 0, 0, 21, 93, 194, 72, 215, 0, 21, 93,
        179, 143, 162, 8, 0, 69, 0, 0, 141, 71, 222, 0, 0, 128, 17, 23, 26, 172, 22, 192, 1, 172,
        22, 195, 57, 0, 53, 128, 167, 0, 121, 226, 34, 52, 213, 129, 0, 0, 1, 0, 1, 0, 0, 0, 0, 3,
        50, 48, 54, 3, 49, 57, 49, 3, 50, 53, 48, 3, 49, 52, 50, 7, 105, 110, 45, 97, 100, 100,
        114, 4, 97, 114, 112, 97, 0, 0, 12, 0, 1, 3, 50, 48, 54, 3, 49, 57, 49, 3, 50, 53, 48, 3,
        49, 52, 50, 7, 105, 110, 45, 97, 100, 100, 114, 4, 97, 114, 112, 97, 0, 0, 12, 0, 1, 0, 0,
        0, 0, 0, 27, 15, 111, 114, 100, 51, 56, 115, 51, 49, 45, 105, 110, 45, 102, 49, 52, 5, 49,
        101, 49, 48, 48, 3, 110, 101, 116, 0,
      ])));

      println!("{:#?}", parser);
      let instances = parser.parse_message(buffer).unwrap();
      println!("{:?}", instances.read());
    }
    Ok(())
  }
}
