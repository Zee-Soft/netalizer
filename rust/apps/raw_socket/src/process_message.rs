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
          if let Some(v) = parser.parse_buffer(Arc::new(Buffer::new(data))) {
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
