use std::fs::File;
use std::io::BufReader;

use super::message::Message;
use anyhow::Result;
use quick_xml::events::Event;
use quick_xml::Reader;

#[derive(Debug)]
pub struct VSDB {
  rx_messages: Vec<Message>,
}

impl VSDB {
  pub fn parse(file: &std::path::Path) -> Result<VSDB> {
    let file = File::open(file)?;
    let mut reader = Reader::from_reader(BufReader::new(file));
    let mut buf = Vec::new();

    let mut rx_messages: Vec<Message> = Vec::new();
    loop {
      buf.clear();
      match reader.read_event_into(&mut buf)? {
        Event::Start(e) if e.name().as_ref() == b"MsgSig" => {
          rx_messages.push(Message::parse(&mut reader)?);
        }
        Event::Eof => break,
        _ => {}
      }
    }
    Ok(VSDB { rx_messages })
  }
}
