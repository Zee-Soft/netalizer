use super::signal::Signal;
use super::xml_utils::read_comment;

use std::fs::File;
use std::io::BufReader;
use quick_xml::events::Event;
use quick_xml::Reader;

use anyhow::{anyhow, Result};

#[derive(Debug)]
pub struct Message {
  pub description: String,
  pub arbID: String,
  pub network: String,
  pub length: i32,
  pub signals: Vec<Signal>,
}

impl Message {
  pub fn parse(reader: &mut Reader<BufReader<File>>) -> Result<Message> {
    let mut buf = Vec::new();
    let mut signals: Vec<Signal> = Vec::new();
    let mut description = String::from("");
    let mut arbID = String::from("");
    let mut network = String::from("");
    let mut length = 0i32;

    loop {
      buf.clear();
      match reader.read_event_into(&mut buf)? {
        Event::Start(e) => match e.name().as_ref() {
          b"Signal" => signals.push(Signal::parse(reader)?),
          b"Description" => description = read_comment(reader)?,
          b"ByteString0" => arbID = read_comment(reader)?,
          b"NetworkKey" => network = read_comment(reader)?,
          b"ExpectedLength" => length = read_comment(reader)?.parse::<i32>().unwrap(),
          _ => (),
        },
        Event::End(e) => {
          if e.name().as_ref() == b"MsgSig" {
            break;
          }
        }
        Event::Eof => break,
        _ => {}
      }
    }

    Ok(Message {
      signals,
      description,
      arbID,
      network,
      length,
    })
  }
}
