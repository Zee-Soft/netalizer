use xml::reader::XmlEvent;

pub fn read_comment(comment: &Option<xml::reader::Result<XmlEvent>>) -> Result<String, &str> {
    let Some(item) = comment;
    match item {
        Ok(XmlEvent::Comment(data)) => return Ok(data.clone()),
        _ => return Err("could not find comment"),
    }
}
