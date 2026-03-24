use xml::reader::XmlEvent;

pub fn read_comment(comment: &Option<xml::reader::Result<XmlEvent>>) -> Result<String, String> {
  match comment {
    Some(Ok(XmlEvent::Comment(data))) => Ok(data.clone()),
    Some(Ok(XmlEvent::Characters(data))) => Ok(data.clone()),
    _ => Err("could not read element text".to_string()),
  }
}
