use extend_processing::extend_processing;
use file_open::gen_protocol_from_yml;
use protocol_to_hook::Protocol;

mod extend_processing;
mod file_open;
mod preprocessor;
mod serde_decoding;

use anyhow::Result;

pub fn gen_hook_from_yml_string(yml: &str) -> Result<Protocol> {
  let protocol_file = gen_protocol_from_yml(yml)?;
  let preprocessed_file = preprocessor::preprocessor(protocol_file)?;
  extend_processing(preprocessed_file)
}

/// Reads only the optional top-level `name` field from an ANDF YAML document
/// without running the full preprocessor / extend pipeline. Returns `Ok(None)`
/// when the field is absent or empty, and `Err` when the YAML is malformed.
pub fn read_protocol_name(yml: &str) -> Result<Option<String>> {
  let protocol = gen_protocol_from_yml(yml)?;
  Ok(
    protocol
      .name
      .map(|value| value.trim().to_string())
      .filter(|value| !value.is_empty()),
  )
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

  use binary_parser::Parser;

  use anyhow::{Context, Result};
  use protocol_to_hook::gen_hook_from_protocol;

  #[test]
  fn test_parser() -> Result<()> {
    let path = env::current_dir()
      .context("Failed to get current directory")?
      .join("..")
      .join("..")
      .join("..")
      .join("data")
      .join("andf-files")
      .join("frame.yml");

    let yml = fs::read_to_string(path).context("Failed to read frame.yml")?;

    let hooks = gen_hook_from_protocol(gen_hook_from_yml_string(&yml)?);
    if let Ok(hooks) = hooks {
      let parser = hooks
        .into_iter()
        .map(Arc::new)
        .fold(Parser::new(), |mut parser, hook| {
          parser.add_hook(hook);
          parser
        });

      println!("{:#?}", parser);
    }
    Ok(())
  }

  #[test]
  fn test_isotp_file_parses() -> Result<()> {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
      .join("..")
      .join("..")
      .join("data")
      .join("andf-files")
      .join("can")
      .join("isotp.yml");

    let yml = fs::read_to_string(path).context("Failed to read isotp.yml")?;
    let _protocol = gen_hook_from_yml_string(&yml)?;
    Ok(())
  }
}
