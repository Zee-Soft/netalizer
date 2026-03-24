use crate::xml_utils::read_comment;

use regex::Regex;
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;

use xml::reader::{Events, XmlEvent};

#[derive(Debug, Clone)]
pub enum SigType {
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

#[derive(Debug, Clone, Copy)]
pub enum Endian {
  Big,
  Little,
}

#[derive(Debug, Clone, Copy)]
pub enum DecodingType {
  OnesComplementSigned,
  TwosComplementSigned,
  OnesComplementUnSigned,
  TwosComplementUnSigned,
  IEEE754,
  GrayEncoding,
}

impl DecodingType {
  fn from_u32(value: u32) -> DecodingType {
    match value {
      0 => DecodingType::OnesComplementSigned,
      1 => DecodingType::TwosComplementSigned,
      2 => DecodingType::OnesComplementUnSigned,
      3 => DecodingType::TwosComplementUnSigned,
      4 => DecodingType::IEEE754,
      5 => DecodingType::GrayEncoding,
      _ => DecodingType::TwosComplementUnSigned,
    }
  }
}

#[derive(Debug, Clone)]
pub struct Signal {
  pub description: String,
  pub sig_type: SigType,
}

impl Signal {
  pub fn parse(iter: &mut Events<BufReader<File>>) -> Result<Signal, String> {
    let mut description = String::from("");
    let mut equation = String::new();
    let mut value_type: u32 = 1;
    let mut _length: i32 = 0;
    let mut _states: HashMap<u32, String> = HashMap::new();

    while let Some(e) = iter.next() {
      match e {
        Ok(XmlEvent::StartElement { name, .. }) => match name.to_string().as_str() {
          "Description" => description = read_comment(&iter.next())?,
          "Equation" => equation = read_comment(&iter.next())?,
          "ValueType" => {
            value_type = read_comment(&iter.next())?
              .parse::<u32>()
              .map_err(|_| -> String { "error could not parse ValueType as int".to_string() })?
          }
          "ExpectedLength" => {
            _length = read_comment(&iter.next())?
              .parse::<i32>()
              .map_err(|_| -> String {
                "error could not parse ExpectedLength as int".to_string()
              })?
          }
          _ => (),
        },
        Ok(XmlEvent::EndElement { name }) => {
          if name.to_string() == "MsgSig" {
            break;
          }
        }
        Err(e) => {
          return Err(format!("Error: {}", e));
        }
        _ => {}
      }
    }

    Ok(Signal {
      description,
      sig_type: Self::read_equation(equation, value_type)?,
    })
  }

  fn read_equation(equation: String, signal_type: u32) -> Result<SigType, String> {
    let number = r"[-+]?(?:\d+(?:\.?\d+)?)";

    match signal_type {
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
                _ => return Err("Invalid endianness".to_string()),
              },
              decoding: DecodingType::from_u32(
                captures.name("type").unwrap().as_str().parse().unwrap(),
              ),
            })
          })
          .unwrap_or(Err("Failed to parse analog equation".to_string()))
      }
      2 => {
        let re = Regex::new(r"bit(?<bit>\d+)\(\{B(?<byte>\d+)\}\)").unwrap();
        re.captures(&equation)
          .map(|captures| {
            let byte: u32 = captures.name("byte").unwrap().as_str().parse().unwrap();
            let bit: u32 = captures.name("bit").unwrap().as_str().parse().unwrap();
            Ok(SigType::Boolean {
              start: byte * 8 + bit,
              length: 1,
            })
          })
          .unwrap_or(Err("Failed to parse boolean equation".to_string()))
      }
      3 => {
        let re = Regex::new(r"~(\d+),(\d+),(\d+),(\d+)").unwrap();
        re.captures(&equation)
          .map(|captures| {
            let endianness_val: u32 = captures[2].parse().unwrap();
            let start: u32 = captures[3].parse().unwrap();
            let length: u32 = captures[4].parse().unwrap();
            Ok(SigType::StateEncoded {
              start,
              length,
              endianness: if endianness_val == 0 {
                Endian::Big
              } else {
                Endian::Little
              },
              decoding: DecodingType::from_u32(captures[1].parse().unwrap()),
              states: HashMap::new(),
            })
          })
          .unwrap_or(Err("Failed to parse state-encoded equation".to_string()))
      }
      4 => {
        let re = Regex::new(r"B(\d+) Length: ((\d+)|\(all remaining\)) \|(\d+),(-)?\d+").unwrap();
        re.captures(&equation)
          .map(|captures| {
            let byte_start: u32 = captures[1].parse().unwrap();
            let length: u32 = captures
              .get(3)
              .and_then(|m| m.as_str().parse().ok())
              .unwrap_or(0);
            Ok(SigType::Text {
              start: byte_start * 8,
              length: length * 8,
            })
          })
          .unwrap_or(Err("Failed to parse text equation".to_string()))
      }
      _ => Err(format!("Unsupported signal type: {}", signal_type)),
    }
  }
}
