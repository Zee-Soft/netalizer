use anyhow::{anyhow, Result};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::fs::File;
use std::io::BufReader;

pub fn read_comment(reader: &mut Reader<BufReader<File>>) -> Result<String> {
  let mut buf = Vec::new();
  loop {
    buf.clear();
    match reader.read_event_into(&mut buf)? {
      Event::Comment(e) => return Ok(e.unescape()?.into_owned()),
      Event::End(_) | Event::Eof => return Err(anyhow!("could not find comment")),
      _ => {}
    }
  }
}
