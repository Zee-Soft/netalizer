// mod decoding;
mod serde_decoding;

use serde_decoding::ProtocolFile;

pub fn gen_protocol_from_yml(yml: String) -> Result<ProtocolFile, serde_yaml::Error> {
  let protocol: ProtocolFile = serde_yaml::from_str(&yml)?;
  Ok(protocol)
}

pub fn gen_schema_from_protocol(protocol: ProtocolFile) {
  
  protocol.decodings
}

fn gen_schema_from_protocol_ref()

#[cfg(test)]
mod tests {
  use crate::gen_protocol_from_yml;
  use std::{fs, path::Path};

  #[test]
  fn it_works() -> Result<(), Box<dyn std::error::Error>> {

    let paths = fs::read_dir(Path::new("files")).unwrap();

    for path in paths {

      let path = path.unwrap().path().clone();
      if path.is_dir() {
        continue;
      }
      println!("reading file: {:#?}", path);
      let yml = fs::read_to_string(path.to_str().unwrap())?;

      let protocol = gen_protocol_from_yml(yml)?;


      
      // println!("DISPLAY THE PROTOCOL {:#?}", protocol);
    }

    Ok(())
  }
}
