use std::{
  env, fs,
  path::{Path, PathBuf},
  sync::{Arc, RwLock},
};

use anyhow::Result;
use binary_parser::{Buffer, Hook, Hooks, Parser, ProcessedState, State, Tag};

pub struct MessageParser {
  parser: Parser,
}

impl MessageParser {
  pub fn new() -> Result<MessageParser> {
    let mut parser = Parser::new();

    for file in get_netalizer_archive_files() {
      load_file(file, &mut parser)?;
    }

    Ok(MessageParser { parser })
  }

  pub fn load_file(&mut self, path: PathBuf) -> Result<()> {
    load_file(path, &mut self.parser)
  }

  pub fn add_hook(&mut self, hook: Arc<Hook>) {
    self.parser.add_hook(hook);
  }

  pub fn get_hook(&self) -> Arc<Hooks> {
    self.parser.get_hook()
  }

  pub fn create_message(&self, buffer: Arc<Buffer>) -> Arc<RwLock<dyn State>> {
    self.parser.create_message(buffer)
  }

  pub fn parse_message(
    &self,
    state: Arc<RwLock<dyn State>>,
    hook_tag: &Arc<Tag>,
  ) -> Option<Arc<RwLock<dyn ProcessedState>>> {
    self.parser.parse_message(state, hook_tag)
  }

  pub fn parse_buffer(&self, buffer: Arc<Buffer>) -> Option<Arc<RwLock<dyn ProcessedState>>> {
    self.parser.parse_buffer(buffer)
  }
}

fn load_file(path: PathBuf, parser: &mut Parser) -> Result<()> {
  if let Some(ext) = path.extension().and_then(|ext| ext.to_str()) {
    match ext {
      "yml" => read_yml_file_as_hooks(&path)?.into_iter().for_each(|hook| {
        parser.add_hook(hook);
      }),
      "dbc" => read_dbc_file_as_hooks(&path)?.into_iter().for_each(|hook| {
        parser.add_hook(hook);
      }),
      "vsdb" => read_vsdb_file_as_hooks(&path)?
        .into_iter()
        .for_each(|hook| {
          parser.add_hook(hook);
        }),
      _ => (),
    }
  }

  Ok(())
}

fn read_dbc_file_as_hooks(path: &Path) -> Result<Vec<Arc<Hook>>> {
  let yml = fs::read_to_string(path).unwrap();
  let protocol = dbc_parser::gen_hook_from_dbc_string(&yml)?;
  let hooks = protocol_to_hook::gen_hook_from_protocol(protocol)?;
  Ok(hooks.into_iter().fold(Vec::new(), |mut vec, hook| {
    vec.push(Arc::new(hook));
    vec
  }))
}

fn read_yml_file_as_hooks(path: &Path) -> Result<Vec<Arc<Hook>>> {
  let yml = fs::read_to_string(path).unwrap();
  let protocol = yml_parser::gen_hook_from_yml_string(&yml)?;
  let hooks = protocol_to_hook::gen_hook_from_protocol(protocol)?;
  Ok(hooks.into_iter().fold(Vec::new(), |mut vec, hook| {
    vec.push(Arc::new(hook));
    vec
  }))
}

fn read_vsdb_file_as_hooks(path: &Path) -> Result<Vec<Arc<Hook>>> {
  let protocol = vsdb_parser::gen_hook_from_vsdb_file(path)?;
  let hooks = protocol_to_hook::gen_hook_from_protocol(protocol)?;
  Ok(hooks.into_iter().fold(Vec::new(), |mut vec, hook| {
    vec.push(Arc::new(hook));
    vec
  }))
}

fn get_netalizer_archive_files() -> Vec<PathBuf> {
  let decoding_file_location = env::var("NETALIZER_FILE_ARCHIVE_LOCATION").unwrap_or(String::from(
    env::current_dir()
      .unwrap_or_default()
      .join("files")
      .to_str()
      .unwrap_or(""),
  ));

  let mut files: Vec<PathBuf> = Vec::new();
  get_files_recursively(&decoding_file_location, &mut files);
  files
}

fn get_files_recursively(dir: &str, files: &mut Vec<PathBuf>) {
  if let Ok(entries) = fs::read_dir(dir) {
    for entry in entries {
      if let Ok(entry) = entry {
        let path = entry.path();
        if path.is_dir() {
          get_files_recursively(path.to_str().unwrap(), files);
        } else if let Some(file_name) = path.extension() {
          if file_name
            .to_str()
            .is_some_and(|s| s == "yml" || s == "vsdb")
          {
            files.push(path);
          }
        }
      };
    }
  }
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn test_parse() {
    let mut message_parser = MessageParser::new()?;
    let parsed_message = message_parser.parse_buffer()?;
    assert_eq!(parsed_message, vec!["Hello,", "World!"]);
  }
}
