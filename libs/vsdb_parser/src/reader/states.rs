use std::{collections::HashMap, fs::File, io::BufReader};

use anyhow::{anyhow, Result};
use xml::reader::{Events, XmlEvent};

use super::xml_utils::read_comment;

pub fn parse(iter: &mut Events<BufReader<File>>) -> Result<HashMap<u32, String>> {
  let mut states = HashMap::new();

  while let Some(e) = iter.next() {
    match e {
      Ok(XmlEvent::StartElement { name, .. }) => match name.to_string().as_str() {
        "NumStates" => {
          read_comment(&iter.next())?;
        }
        "State" => {
          let (t, v) = read_state_table(iter)?;
          states.insert(v, t);
        }
        _ => (),
      },
      Ok(XmlEvent::EndElement { name }) => {
        if name.to_string() == "StateTable" {
          break;
        }
      }
      Err(e) => {
        return Err(anyhow!(format!("Error: {}", e)));
      }
      _ => {}
    }
  }

  Ok(states)
}

fn read_state_table(iter: &mut Events<BufReader<File>>) -> Result<(String, u32)> {
  let mut text = String::new();
  let mut value: u32 = 0;

  while let Some(e) = iter.next() {
    match e {
      Ok(XmlEvent::StartElement { name, .. }) => match name.to_string().as_str() {
        "Text" => text = read_comment(&iter.next())?,
        "Value" => {
          value = read_comment(&iter.next())
            .map_err(|_| anyhow!("no value for state"))?
            .parse::<u32>()?
        }
        _ => (),
      },
      Ok(XmlEvent::EndElement { name }) => {
        if name.to_string() == "State" {
          break;
        }
      }
      Err(e) => {
        return Err(anyhow!(format!("Error: {}", e)));
      }
      _ => {}
    }
  }

  Ok((text, value))
}
