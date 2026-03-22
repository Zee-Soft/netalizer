use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;

use anyhow::{anyhow, Result};
use quick_xml::events::Event;
use quick_xml::Reader;

use super::xml_utils::read_comment;

pub fn parse(reader: &mut Reader<BufReader<File>>) -> Result<HashMap<u32, String>> {
  let mut buf = Vec::new();
  let mut states = HashMap::new();

  loop {
    buf.clear();
    match reader.read_event_into(&mut buf)? {
      Event::Start(e) => match e.name().as_ref() {
        b"NumStates" => {
          read_comment(reader)?;
        }
        b"State" => {
          let (t, v) = read_state_table(reader)?;
          states.insert(v, t);
        }
        _ => (),
      },
      Event::End(e) => {
        if e.name().as_ref() == b"StateTable" {
          break;
        }
      }
      Event::Eof => break,
      _ => {}
    }
  }

  Ok(states)
}

fn read_state_table(reader: &mut Reader<BufReader<File>>) -> Result<(String, u32)> {
  let mut buf = Vec::new();
  let mut text = String::new();
  let mut value: u32 = 0;

  loop {
    buf.clear();
    match reader.read_event_into(&mut buf)? {
      Event::Start(e) => match e.name().as_ref() {
        b"Text" => text = read_comment(reader)?,
        b"Value" => {
          value = read_comment(reader)
            .map_err(|_| anyhow!("no value for state"))?
            .parse::<u32>()?
        }
        _ => (),
      },
      Event::End(e) => {
        if e.name().as_ref() == b"State" {
          break;
        }
      }
      Event::Eof => break,
      _ => {}
    }
  }

  Ok((text, value))
}
