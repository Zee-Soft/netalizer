use std::fs::File;
use std::io::BufReader;

use super::message::Message;
use anyhow::Result;
use xml::reader::{EventReader, XmlEvent};

pub struct VSDB {
  rx_messages: Vec<Message>,
}

impl VSDB {
  pub fn parse(file: &std::path::Path) -> Result<VSDB> {
    let file = File::open(file).unwrap();
    let file = BufReader::new(file);
    let parser = EventReader::new(file);

    let mut rx_messages: Vec<Message> = Vec::new();
    let mut iter = parser.into_iter();
    while let Some(e) = iter.next() {
      match e {
        Ok(XmlEvent::StartElement { name, .. }) => match name.to_string().as_str() {
          "MsgSig" => rx_messages.push(Message::parse(&mut iter)?),
          _ => (),
        },
        Err(e) => {
          log::error!("Error: {}", e);
          break;
        }
        _ => {}
      }
    }
    //for e in parser {
    //}
    Ok(VSDB { rx_messages })
  }
}
