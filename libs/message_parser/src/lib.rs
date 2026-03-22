use std::{
  env, fs,
  path::{Path, PathBuf},
  sync::{Arc, RwLock},
};

use anyhow::Result;
use binary_parser::{Buffer, Hook, Hooks, Parser, ProcessedState, State, Tag};

#[derive(Debug)]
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

  pub fn get_hook(&self) -> Arc<RwLock<Hooks>> {
    self.parser.get_hook()
  }

  pub fn create_message(&mut self, buffer: Arc<Buffer>) -> Arc<RwLock<dyn State>> {
    self.parser.create_message(buffer)
  }

  pub fn parse_message(
    &mut self,
    state: Arc<RwLock<dyn State>>,
    hook_tag: &Arc<Tag>,
  ) -> Option<Arc<RwLock<dyn ProcessedState>>> {
    self.parser.parse_message(state, hook_tag)
  }

  pub fn parse_buffer(&mut self, buffer: Arc<Buffer>) -> Option<Arc<RwLock<dyn ProcessedState>>> {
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
      _ => (),
    }
  }

  Ok(())
}

fn read_dbc_file_as_hooks(path: &Path) -> Result<Vec<Arc<Hook>>> {
  let yml = fs::read_to_string(path)?;
  let protocol = dbc_parser::gen_hook_from_dbc_string(&yml)?;
  let hooks = protocol_to_hook::gen_hook_from_protocol(protocol)?;
  Ok(hooks.into_iter().map(Arc::new).collect())
}

fn read_yml_file_as_hooks(path: &Path) -> Result<Vec<Arc<Hook>>> {
  let yml = fs::read_to_string(path)?;
  let protocol = yml_parser::gen_hook_from_yml_string(&yml)?;
  let hooks = protocol_to_hook::gen_hook_from_protocol(protocol)?;
  Ok(hooks.into_iter().map(Arc::new).collect())
}

fn get_netalizer_archive_files() -> Vec<PathBuf> {
  let decoding_file_location = env::var("NETALIZER_FILE_ARCHIVE_LOCATION").unwrap_or(String::from(
    env::current_dir()
      .unwrap_or_default()
      .join("files")
      .to_str()
      .unwrap_or(""),
  ));

  walkdir::WalkDir::new(&decoding_file_location)
    .into_iter()
    .filter_map(|e| e.ok())
    .filter(|e| e.file_type().is_file())
    .filter(|e| {
      e.path()
        .extension()
        .and_then(|s| s.to_str())
        .map_or(false, |ext| ext == "yml" || ext == "dbc")
    })
    .map(|e| e.into_path())
    .collect()
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn test_new() -> Result<()> {
    let _message_parser = MessageParser::new()?;
    Ok(())
  }
}
