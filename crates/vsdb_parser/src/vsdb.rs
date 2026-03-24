use crate::message::Message;
use std::fs::File;
use std::io::BufReader;

use xml::reader::{EventReader, XmlEvent};

#[derive(Debug, Clone)]
pub struct VSDB {
  pub rx_messages: Vec<Message>,
}

impl VSDB {
  pub fn parse(file: &std::path::Path) -> Result<VSDB, String> {
    let file = File::open(file).unwrap();
    let file = BufReader::new(file);
    let parser = EventReader::new(file);

    let mut rx_messages: Vec<Message> = Vec::new();
    let mut iter = parser.into_iter();
    while let Some(e) = iter.next() {
      match e {
        Ok(XmlEvent::StartElement { name, .. }) => {
          if name.to_string().as_str() == "MsgSig" {
            rx_messages.push(Message::parse(&mut iter)?);
          }
        }
        Err(e) => {
          println!("Error: {}", e);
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
