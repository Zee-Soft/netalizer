use anyhow::{Context, Error, Result};
use std::fmt::format;
use std::sync::Arc;
use std::{env, fs};

use binary_parser::{Buffer, Hook, Parser};

use tokio::sync::mpsc::Receiver;

pub async fn process_message(mut rx: Receiver<Arc<Vec<u8>>>) -> Result<()> {
  fn collect_files(path: &std::path::Path, entries: &mut Vec<std::path::PathBuf>) -> Result<()> {
    for entry in fs::read_dir(path).context("Failed to read directory")? {
      let entry = entry.context("Failed to read directory entry")?;
      if entry
        .file_type()
        .context("Failed to get file type")?
        .is_file()
      {
        entries.push(entry.path());
      } else if entry
        .file_type()
        .context("Failed to get file type")?
        .is_dir()
      {
        collect_files(&entry.path(), entries)?;
      }
    }
    Ok(())
  }

  let mut entries = vec![];

  let path = env::current_dir()
    .context("Failed to get current directory")?
    .join("..")
    .join("ANDF-files");
  collect_files(&path, &mut entries)?;

  let hooks = entries
    .iter()
    .map(|path| -> Result<Vec<Hook>> {
      let yml = fs::read_to_string(path).context(format!("Failed to read {:?}", path))?;
      let protocol =
        yml_parser::gen_hook_from_yml_string(&yml).context(format!("Error parsing {:?}", path))?;
      protocol_to_hook::gen_hook_from_protocol(protocol)
        .context(format!("Error generating hooks for file {:?}", path))
    })
    .collect::<Result<Vec<Vec<Hook>>>>()?
    .into_iter()
    .flatten()
    .collect::<Vec<Hook>>();

  let mut parser = hooks
    .into_iter()
    .map(Arc::new)
    .fold(Parser::new(), |mut parser, hook| {
      parser.add_hook(hook);
      parser
    });

  loop {
    match rx.recv().await {
      Some(data) => {
        if let Some(v) = parser.parse_buffer(Arc::new(Buffer::new(data))) {
          println!(
            "instance: {:#?}",
            v.read().unwrap().get_variable_instances()
          );
        }
      }
      None => {
        println!("closed");
        break;
      }
    }
  }
  println!("receive_from_other");
  Err(Error::msg("Failed to create parser"))
}
