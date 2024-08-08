use anyhow::{Context, Result};
use std::borrow::Borrow;
use std::rc::Rc;
use std::{env, fs};
use tokio::sync::broadcast::error::RecvError;

use tokio::task::JoinHandle;

use binary_parser::{Buffer, Parser, VariableInstance};
use tokio::sync::broadcast::Sender;

pub async fn process_message(tx_from_socket: Sender<Vec<u8>>) -> Result<()> {
  let path = env::current_dir()
    .context("Failed to get current directory")?
    .join("files")
    .join("frame.yml");

  println!("parser: ",);
  let yml = fs::read_to_string(path).context("Failed to read frame.yml")?;

  let receive_from_other = tokio::spawn(async move {
    let hooks = yml_parser::gen_hook_from_yml_string(&yml);

    if let Ok(hooks) = hooks {
      let mut parser = hooks
        .into_iter()
        .map(Rc::new)
        .fold(Parser::new(), |mut parser, hook| {
          parser.add_hook(hook);
          parser
        });

      println!("parser: ",);
      loop {
        let data = tx_from_socket.subscribe().recv().await;

        if let Ok(data) = data {
          println!("data: {:?}", data);
          if let Some(v) = parser.parse_message(Rc::new(Buffer::new(data))) {
            println!("{:?}", v);
          }
        }
      }
    }
  })
  .await;
  Ok(())
}
