use anyhow::{Context, Result};
use std::path::PathBuf;
use std::sync::Arc;
use std::{env, fs};
use walkdir::WalkDir;

use binary_parser::{Buffer, Hook, Parser};

use tokio::sync::mpsc::Receiver;

fn retrieve_all_hooks_file_paths() -> Result<Vec<PathBuf>> {
  let path = env::var("NETALIZER_FILE_ARCHIVE_LOCATION").map_or_else(
    |_| -> Result<PathBuf> {
      Ok(
        env::current_dir()
          .context("Failed to get current directory")?
          .join("..")
          .join("ANDF-files"),
      )
    },
    |p| -> Result<PathBuf> { Ok(PathBuf::from(&p)) },
  )?;

  let entries = WalkDir::new(&path)
    .into_iter()
    .filter_map(|e| e.ok())
    .filter(|e| e.file_type().is_file())
    .map(|e| e.into_path())
    .collect();

  Ok(entries)
}

pub async fn process_message(mut rx: Receiver<Arc<Vec<u8>>>) -> Result<()> {
  let entries = retrieve_all_hooks_file_paths()?;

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
  Ok(())
}
