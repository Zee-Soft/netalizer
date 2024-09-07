use crate::xml_utils::read_comment;

use regex::Regex;
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;

use xml::reader::{Events, XmlEvent};

enum SigType {
  Analog {
    start: u32,
    length: u32,
    endianness: Endian,
    decoding: DecodingType,
    slope: f32,
    offset: f32,
  },
  Boolean {
    start: u32,
    length: u32,
  },
  StateEncoded {
    start: u32,
    length: u32,
    endianness: Endian,
    decoding: DecodingType,
    states: HashMap<u32, String>,
  },
  Text {
    start: u32,
    length: u32,
  },
}

enum Endian {
  Big,
  Little,
}

enum DecodingType {
  OnesComplementSigned,
  TwosComplementSigned,
  OnesComplementUnSigned,
  TwosComplementUnSigned,
  IEEE754,
  GrayEncoding,
}

pub struct Signal {
  description: String,
  sigType: SigType,
}

impl Signal {
  pub fn parse(iter: &mut Events<BufReader<File>>) -> Result<Signal, String> {
    let mut description = String::from("");
    let mut equation = String::new();
    let mut states = HashMap::new();

    while let Some(e) = iter.next() {
      match e {
        Ok(XmlEvent::StartElement { name, .. }) => match name.to_string().as_str() {
          "Description" => description = read_comment(&iter.next())?,
          "Equation" => equation = read_comment(&iter.next())?,
          "ValueType" => {
            valueType = read_comment(&iter.next())?
              .parse::<u32>()
              .map_err(|x| -> String { format!("error could not parse ValueType as int") })?
          }
          "ExpectedLength" => {
            length = read_comment(&iter.next())?
              .parse::<i32>()
              .map_err(|x| -> String { format!("error could not parse ExpectedLength as int") })?
          }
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

    Ok(Signal {
      description,
      sigType: Self::read_equation(equation, valueType)?,
    })
  }

  fn read_equation(equation: String, signalType: u32) -> Result<SigType, &str> {
    let number = r"[-+]?(?:\d+(?:\.?\d+)?)";

    match signalType {
      1 => {
        let format = format!(
          r"(\{{Raw Value\}})(?:\*(?<slope>{number})(?<offset>{number}))?\|(?<type>\d+),(?<endianness>\d+),(?<start>\d+),(?<length>\d+)",
          number = number
        );
        Regex::new(&format)
          .unwrap()
          .captures(&equation)
          .map(|captures| {
            Ok(SigType::Analog {
              slope: captures
                .name("slope")
                .map_or(1.0, |m| m.as_str().parse().unwrap()),
              offset: captures
                .name("offset")
                .map_or(0.0, |m| m.as_str().parse().unwrap()),
              start: captures.name("start").unwrap().as_str().parse().unwrap(),
              length: captures.name("length").unwrap().as_str().parse().unwrap(),
              endianness: match captures.name("endianness").unwrap().as_str() {
                "0" => Endian::Big,
                "1" => Endian::Little,
                _ => return Err("Invalid endianness"),
              },
              decoding: captures.name("type").unwrap().as_str().parse().unwrap(),
            })
          })
          .unwrap_or(Err("Failed to parse equation"))
      }
      2 => r"bit(?<bit>\d+)\(\{B(?<byte>\d+)\}\)",
      3 => r"~(\d+),(\d+),(\d+),(\d+)",
      4 => r"B(\d+) Length: ((\d+)|(\(all remaining\))) \|(\d+),(-)?(\d+)",
      5 => r"Start: B(\d+) \|(\d+)",
    };
  }
}
