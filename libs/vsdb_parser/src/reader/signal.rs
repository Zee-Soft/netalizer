use regex::Regex;
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;

use xml::reader::{Events, XmlEvent};

use anyhow::{anyhow, Result};

use super::xml_utils::read_comment;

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
    length: Option<u32>,
  },
  DLC {
    start: u32,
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
  pub description: String,
  pub sig_type: SigType,
}

impl Signal {
  pub fn parse(iter: &mut Events<BufReader<File>>) -> Result<Signal> {
    let mut description = String::from("");
    let mut equation = String::new();
    let mut states = HashMap::new();
    let mut signal_type = 0;
    // let mut length = 0;

    while let Some(e) = iter.next() {
      match e {
        Ok(XmlEvent::StartElement { name, .. }) => match name.to_string().as_str() {
          "Description" => description = read_comment(&iter.next())?,
          "Equation" => equation = read_comment(&iter.next())?,
          "ValueType" => {
            signal_type = read_comment(&iter.next())?
              .parse::<u32>()
              .map_err(|_| anyhow!("error could not parse ValueType as int"))?
          }
          // "ExpectedLength" => {
          //   length = read_comment(&iter.next())?
          //     .parse::<i32>()
          //     .map_err(|_| anyhow!("error could not parse ExpectedLength as int"))?
          // }
          "StateTable" => {
            let state = read_comment(&iter.next())?;
            let value = read_comment(&iter.next())?;
            states.insert(state.parse()?, value);
          }
          _ => (),
        },
        Ok(XmlEvent::EndElement { name }) => {
          if name.to_string() == "MsgSig" {
            break;
          }
        }
        Err(e) => {
          return Err(anyhow!(format!("Error: {}", e)));
        }
        _ => {}
      }
    }

    Ok(Signal {
      description,
      sig_type: Self::get_signal_type(equation, signal_type, states)?,
    })
  }

  fn get_signal_type(
    equation: String,
    signal_type: u32,
    states: HashMap<u32, String>,
  ) -> Result<SigType> {
    match signal_type {
      1 => {
        let number = r"[-+]?(?:\d+(?:\.?\d+)?)";
        let format = format!(
          r"(\{{Raw Value\}})(?:\*(?<slope>{number})(?<offset>{number}))?\|(?<type>\d+),(?<endianness>\d+),(?<start>\d+),(?<length>\d+)",
          number = number
        );
        Regex::new(&format)?
          .captures(&equation)
          .map(|captures| {
            Ok(SigType::Analog {
              slope: captures
                .name("slope")
                .map_or(1.0, |m| m.as_str().parse().unwrap_or(1.0)),
              offset: captures
                .name("offset")
                .map_or(0.0, |m| m.as_str().parse().unwrap_or(0.0)),
              start: captures
                .name("start")
                .ok_or(anyhow!("no start was given"))?
                .as_str()
                .parse()?,
              length: captures
                .name("length")
                .ok_or(anyhow!("no length was given"))?
                .as_str()
                .parse()?,
              endianness: match captures
                .name("endianness")
                .ok_or(anyhow!("no endianness was given"))?
                .as_str()
              {
                "0" => Endian::Big,
                "1" => Endian::Little,
                _ => return Err(anyhow!("Invalid endianness")),
              },
              decoding: match captures
                .name("type")
                .ok_or(anyhow!("no type was given"))?
                .as_str()
              {
                "0" => DecodingType::OnesComplementSigned,
                "1" => DecodingType::TwosComplementSigned,
                "2" => DecodingType::OnesComplementUnSigned,
                "3" => DecodingType::TwosComplementUnSigned,
                "4" => DecodingType::IEEE754,
                "5" => DecodingType::GrayEncoding,
                _ => return Err(anyhow!("Invalid decoding type")),
              },
            })
          })
          .unwrap_or(Err(anyhow!("Failed to parse equation")))
      }
      2 => {
        let format = r"bit(?<bit>\d+)\(\{B(?<byte>\d+)\}\)";
        Regex::new(&format)?
          .captures(&equation)
          .map(|captures| {
            Ok(SigType::Boolean {
              start: (captures
                .name("byte")
                .ok_or(anyhow!("no byte was given"))?
                .as_str()
                .parse::<u32>()?
                - 1)
                * 8
                + (7 as u32
                  - captures
                    .name("bit")
                    .ok_or(anyhow!("no bit was given"))?
                    .as_str()
                    .parse::<u32>()?),
              length: 1,
            })
          })
          .unwrap_or(Err(anyhow!("Failed to parse equation")))
      }
      3 => {
        let format = r"~(?<type>\d+),(?<endianness>\d+),(?<start>\d+),(?<length>\d+)";
        Regex::new(&format)?
          .captures(&equation)
          .map(|captures| {
            Ok(SigType::StateEncoded {
              start: captures
                .name("start")
                .ok_or(anyhow!("no start was given"))?
                .as_str()
                .parse()?,
              length: captures
                .name("length")
                .ok_or(anyhow!("no length was given"))?
                .as_str()
                .parse()?,
              endianness: match captures
                .name("endianness")
                .ok_or(anyhow!("no endianness was given"))?
                .as_str()
              {
                "0" => Endian::Big,
                "1" => Endian::Little,
                _ => return Err(anyhow!("Invalid endianness")),
              },
              decoding: match captures
                .name("type")
                .ok_or(anyhow!("no type was given"))?
                .as_str()
              {
                "0" => DecodingType::OnesComplementSigned,
                "1" => DecodingType::TwosComplementSigned,
                "2" => DecodingType::OnesComplementUnSigned,
                "3" => DecodingType::TwosComplementUnSigned,
                "4" => DecodingType::IEEE754,
                "5" => DecodingType::GrayEncoding,
                _ => return Err(anyhow!("Invalid decoding type")),
              },
              states: states,
            })
          })
          .unwrap_or(Err(anyhow!("Failed to parse equation")))
      }
      4 => {
        let format = r"B(\d+) Length: ((\d+)|(\(all remaining\))) \|(?<byte>\d+),(?<length>-?\d+)";
        Regex::new(&format)?
          .captures(&equation)
          .map(|captures| {
            let length: i32 = captures
              .name("length")
              .ok_or(anyhow!("no length was given"))?
              .as_str()
              .parse()?;

            Ok(SigType::Text {
              start: captures
                .name("byte")
                .ok_or(anyhow!("no byte was given"))?
                .as_str()
                .parse::<u32>()?
                * 8,
              length: if length < 0 {
                None
              } else {
                Some(8 * length as u32)
              },
            })
          })
          .unwrap_or(Err(anyhow!("Failed to parse equation")))
      }
      5 => {
        let format = r"Start: B(\d+) \|(?<byte>\d+)";
        Regex::new(&format)?
          .captures(&equation)
          .map(|captures| {
            Ok(SigType::DLC {
              start: captures
                .name("byte")
                .ok_or(anyhow!("no byte was given"))?
                .as_str()
                .parse::<u32>()?
                * 8,
            })
          })
          .unwrap_or(Err(anyhow!("Failed to parse equation")))
      }
      _ => Err(anyhow!("unsupported signal type")),
    }
  }
}
