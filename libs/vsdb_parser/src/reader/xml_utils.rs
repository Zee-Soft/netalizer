use anyhow::{anyhow, Result};
use xml::reader::XmlEvent;

pub fn read_comment(comment: &Option<xml::reader::Result<XmlEvent>>) -> Result<String> {
  let xml = comment
    .as_ref()
    .ok_or(anyhow!("could not find xml"))?
    .as_ref()
    .map_err(|_| anyhow!("could not find xml"))?;
  match xml {
    XmlEvent::Comment(data) => return Ok(data.clone()),
    _ => return Err(anyhow!("could not find comment")),
  }
}
