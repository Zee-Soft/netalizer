use anyhow::{Context, Error, Result};
use std::sync::Arc;
use std::{env, fs};

use binary_parser::{Buffer, Parser};

use tokio::sync::mpsc::Receiver;

pub async fn process_message(mut rx: Receiver<Arc<Vec<u8>>>) -> Result<()> {
  let path = env::current_dir()
    .context("Failed to get current directory")?
    .join("libs")
    .join("yml_parser")
    .join("files")
    .join("frame.yml");

  let yml = fs::read_to_string(path).context("Failed to read frame.yml")?;

  let hooks = yml_parser::gen_hook_from_yml_string(&yml);
  if let Ok(hooks) = hooks {
    let mut parser = hooks
      .into_iter()
      .map(Arc::new)
      .fold(Parser::new(), |mut parser, hook| {
        parser.add_hook(hook);
        parser
      });

    loop {
      println!("loop:");
      match rx.recv().await {
        Some(data) => {
          println!("data: {:?}", data);
          if let Some(v) = parser.parse_message(Arc::new(Buffer::new(data))) {
            println!("instance: {:?}", v);
          }
        }
        None => {
          println!("closed");
          break;
        }
      }
    }
  }
  println!("receive_from_other");
  Err(Error::msg("Failed to create parser"))
}

#[cfg(test)]
mod tests {
  use std::{env, fs, sync::Arc};

  use binary_parser::Parser;

  use super::Buffer;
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

    println!("path: {:?}", path);

    let yml = fs::read_to_string(path).context("Failed to read frame.yml")?;

    let hooks = yml_parser::gen_hook_from_yml_string(&yml);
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
      let instances = parser.parse_message(buffer).unwrap();
    }
    Ok(())
  }
}
