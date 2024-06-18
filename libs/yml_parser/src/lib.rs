mod decoding;

extern crate yaml_rust;
use yaml_rust::YamlLoader;

pub fn gen_protocol_from_yml(yml: String) {
  let docs = YamlLoader::load_from_str(&yml).unwrap();
  let doc = &docs[0];

  // Debug support
  println!("{:?}\n\n", doc);

  let version = doc["version"].as_str().unwrap_or("0.0.0");
  assert_eq!(version, "1.0.0", "version number not supported");

  let document_type = doc["type"].as_str().unwrap_or("message");

  match document_type {
    "message" => {
      let binding = vec![];
      let hooks = doc["hooks"].as_vec().unwrap_or(&binding);
      assert!(
        document_type == "message" && hooks.len() > 0,
        "no hooks defined"
      );

      Decoding {}
    }
    "template" => {}
    _ => {
      println!("unknown");
    }
  }

  assert_eq!(doc["hooks"][1].as_f64().unwrap(), 2.0);

  // Chained key/array access is checked and won't panic,
  // return BadValue if they are not exist.
  assert!(doc["INVALID_KEY"][100].is_badvalue());
}

#[cfg(test)]
mod tests {
  use crate::gen_protocol_from_yml;
  use std::{fs, path::Path};

  #[test]
  fn it_works() -> Result<(), Box<dyn std::error::Error>> {
    let yml = fs::read_to_string(Path::new("files").join("frame.yml").to_str().unwrap())?;
    gen_protocol_from_yml(yml);
    Ok(())
  }
}
