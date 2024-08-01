use serde_yaml::Value;

use crate::serde_decoding::{gen_protocol_parameters_from_yml, ProtocolFile};

use std::{env, fs, path::Path};

pub fn preprocessor(yml: ProtocolFile) -> Result<ProtocolFile, Box<dyn std::error::Error>> {
  let mut yml = yml;

  let decoding_file_location = env::var("ARIA_DECODING_FILE_LOCATION");

  if yml.template.is_some() {
    yml.template.and_then(|templates| {
      Some(
        templates
          .iter()
          .map(|template| -> Result<(), Box<dyn std::error::Error>> {
            let file_location = template.file.replace(
              "aria://",
              &decoding_file_location.unwrap_or(String::from("")),
            );
            let path = Path::new(&file_location);
            let mut file_content = fs::read_to_string(&path)?;

            let file_parameters = gen_protocol_parameters_from_yml(&file_content)?;
            let file_raw: Value = serde_yaml::from_str(&file_content)?;

            file_parameters.parameters.and_then(|f| {
              f.iter().for_each(|parameter| -> () {
                let anchor = format!("${{{template_name}}}", template_name = parameter);
              });
              Some(())
            });

            Ok(())
          }),
      )
    });
  }
  yml
}

#[cfg(test)]
mod tests {
  use crate::serde_decoding::gen_protocol_from_yml;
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
