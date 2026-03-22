use regex::Regex;
use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::sync::LazyLock;

use quick_xml::events::Event;
use quick_xml::Reader;

use anyhow::{anyhow, Result};

use super::xml_utils::read_comment;

static ANALOG_RE: LazyLock<Regex> = LazyLock::new(|| {
  let number = r"[-+]?(?:\d+(?:\.?\d+)?)";
  Regex::new(&format!(
    r"(\{{Raw Value\}})(?:\*(?<slope>{number})(?<offset>{number}))?\|(?<type>\d+),(?<endianness>\d+),(?<start>\d+),(?<length>\d+)",
    number = number
  ))
  .unwrap()
});

static BOOLEAN_RE: LazyLock<Regex> =
  LazyLock::new(|| Regex::new(r"bit(?<bit>\d+)\(\{B(?<byte>\d+)\}\)").unwrap());

static STATE_ENCODED_RE: LazyLock<Regex> =
  LazyLock::new(|| Regex::new(r"~(?<type>\d+),(?<endianness>\d+),(?<start>\d+),(?<length>\d+)").unwrap());

static TEXT_RE: LazyLock<Regex> = LazyLock::new(|| {
  Regex::new(r"B(\d+) Length: ((\d+)|(\(all remaining\))) \|(?<byte>\d+),(?<length>-?\d+)").unwrap()
});

static DLC_RE: LazyLock<Regex> =
  LazyLock::new(|| Regex::new(r"Start: B(\d+) \|(?<byte>\d+)").unwrap());

#[derive(Debug)]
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

#[derive(Debug)]
enum Endian {
  Big,
  Little,
}

#[derive(Debug)]
enum DecodingType {
  OnesComplementSigned,
  TwosComplementSigned,
  OnesComplementUnSigned,
  TwosComplementUnSigned,
  IEEE754,
  GrayEncoding,
}

#[derive(Debug)]
pub struct Signal {
  pub description: String,
  pub sig_type: SigType,
}

impl Signal {
  pub fn parse(reader: &mut Reader<BufReader<File>>) -> Result<Signal> {
    let mut buf = Vec::new();
    let mut description = String::from("");
    let mut equation = String::new();
    let mut states = HashMap::new();
    let mut signal_type = 0;
    // let mut length = 0;

    loop {
      buf.clear();
      match reader.read_event_into(&mut buf)? {
        Event::Start(e) => match e.name().as_ref() {
          b"Description" => description = read_comment(reader)?,
          b"Equation" => equation = read_comment(reader)?,
          b"ValueType" => {
            signal_type = read_comment(reader)?
              .parse::<u32>()
              .map_err(|_| anyhow!("error could not parse ValueType as int"))?
          }
          // "ExpectedLength" => {
          //   length = read_comment(reader)?
          //     .parse::<i32>()
          //     .map_err(|_| anyhow!("error could not parse ExpectedLength as int"))?
          // }
          b"StateTable" => {
            let state = read_comment(reader)?;
            let value = read_comment(reader)?;
            states.insert(state.parse()?, value);
          }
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
        ANALOG_RE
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
        BOOLEAN_RE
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
        STATE_ENCODED_RE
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
        TEXT_RE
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
        DLC_RE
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
