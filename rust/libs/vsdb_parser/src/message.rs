use crate::signal::Signal;
use crate::xml_utils::read_comment;

use std::fs::File;
use std::io::BufReader;
use xml::reader::{Events, XmlEvent};

#[derive(Debug, Clone)]
pub struct Message {
  pub description: String,
  pub arb_id: String,
  pub network: String,
  pub length: i32,
  pub signals: Vec<Signal>,
}

impl Message {
  pub fn parse(iter: &mut Events<BufReader<File>>) -> Result<Message, String> {
    let mut signals: Vec<Signal> = Vec::new();
    let mut description = String::from("");
    let mut arbID = String::from("");
    let mut network = String::from("");
    let mut length = 0i32;

    while let Some(e) = iter.next() {
      match e {
        Ok(XmlEvent::StartElement { name, .. }) => match name.to_string().as_str() {
          "Signal" => signals.push(Signal::parse(iter)?),
          "Description" => description = read_comment(&iter.next())?,
          "ByteString0" => arbID = read_comment(&iter.next())?,
          "NetworkKey" => network = read_comment(&iter.next())?,
          "ExpectedLength" => length = read_comment(&iter.next())?.parse::<i32>().unwrap(),
          _ => (),
        },
        Ok(XmlEvent::EndElement { name }) => {
          if name.to_string() == "MsgSig" {
            break;
          }
        }
        Err(e) => {
          return Err(String::from(format!("Error: {}", e)));
        }
        _ => {}
      }
    }

    Ok(Message {
      signals,
      description,
      arb_id: arbID,
      network,
      length,
    })
  }
}
