use regex::Regex;
use serde_yaml::Value;

use crate::serde_decoding::{
  gen_protocol_from_yml, gen_protocol_parameters_from_yml, ProtocolFile,
};

use std::{env, fs, path::Path};

pub fn preprocessor(yml: ProtocolFile) -> Result<ProtocolFile, Box<dyn std::error::Error>> {
  preprocessor_internal(yml, &get_file)
}

fn get_file(file_path: &str) -> Result<String, Box<dyn std::error::Error>> {
  let decoding_file_location = env::var("NETALIZER_FILE_ARCHIVE_LOCATION").unwrap_or(String::from(
    env::current_dir()
      .unwrap_or_default()
      .join("files")
      .to_str()
      .unwrap_or(""),
  ));

  let file_location = file_path
    .replace(format!("file://").as_str(), "")
    .replace("/", std::path::MAIN_SEPARATOR_STR)
    .replace("{{NETALIZER_ARCHIVE}}", &decoding_file_location);
  let path = Path::new(&file_location);
  Ok(fs::read_to_string(&path)?)
}

fn preprocessor_internal(
  mut yml: ProtocolFile,
  get_file: &dyn Fn(&str) -> Result<String, Box<dyn std::error::Error>>,
) -> Result<ProtocolFile, Box<dyn std::error::Error>> {
  if yml.template.is_some() {
    if let Some(templates) = yml.template.as_ref() {
      for template in templates.iter() {
        let mut file_content = get_file(template.file.as_str())?;

        let file_parameters = gen_protocol_parameters_from_yml(&file_content)?;

        if let Some(parameters) = file_parameters.parameters {
          for parameter in parameters.iter() {
            let param_value = template
              .parameters
              .as_ref()
              .ok_or(Box::<dyn std::error::Error>::from(format!(
                "no value given for parameter {}",
                &parameter
              )))?
              .get(parameter)
              .ok_or(Box::<dyn std::error::Error>::from(format!(
                "no value given for parameter {}",
                &parameter
              )))?;

            match param_value {
              Value::String(v) => {
                let anchor = format!("${{{{{template_name}}}}}", template_name = parameter);
                file_content = file_content.replace(&anchor, v);
              }
              Value::Bool(v) => {
                let anchor = format!("${{{{{template_name}}}}}", template_name = parameter);
                file_content = file_content.replace(&anchor, &v.to_string());
              }
              Value::Number(v) => {
                let anchor = format!("${{{{{template_name}}}}}", template_name = parameter);
                file_content = file_content.replace(&anchor, &v.to_string());
              }
              Value::Null => {
                let anchor = format!("${{{{{template_name}}}}}", template_name = parameter);
                file_content = file_content.replace(&anchor, "null");
              }
              Value::Sequence(value) => {
                let anchor = format!("${{{{{template_name}}}}}", template_name = parameter);
                let reg_format = format!(
                  r"([ ]*)[a-zA-Z]+:.*\$\{{\{{{template_name}\}}\}}.*(?:\n|$)",
                  template_name = parameter
                );
                let reg = Regex::new(&reg_format)?;

                loop {
                  let mat = reg.captures(&file_content);
                  if mat.is_none() {
                    break;
                  }
                  let mat = mat.unwrap();
                  let length = mat
                    .get(1)
                    .and_then(|x| Some(x.as_str()))
                    .unwrap_or("")
                    .len();

                  file_content = file_content.replacen(
                    &anchor,
                    format!(
                      "\n{}{}",
                      " ".repeat(length + 2),
                      serde_yaml::to_string(&value)?
                        .replace("\n", format!("\n{}", " ".repeat(length + 2)).as_str())
                    )
                    .as_str(),
                    1,
                  );
                }
              }
              Value::Mapping(value) => {
                let anchor = format!("${{{{{template_name}}}}}", template_name = parameter);
                let reg_format = format!(
                  r"([ ]*)[a-zA-Z]+:.*\$\{{\{{{template_name}\}}\}}.*(?:\n|$)",
                  template_name = parameter
                );
                let reg = Regex::new(&reg_format)?;

                loop {
                  let mat = reg.captures(&file_content);
                  if mat.is_none() {
                    break;
                  }
                  let mat = mat.unwrap();
                  let length = mat
                    .get(1)
                    .and_then(|x| Some(x.as_str()))
                    .unwrap_or("")
                    .len();

                  file_content = file_content.replacen(
                    &anchor,
                    format!(
                      "\n{}{}",
                      " ".repeat(length + 2),
                      serde_yaml::to_string(&value)?
                        .replace("\n", format!("\n{}", " ".repeat(length + 2)).as_str())
                    )
                    .as_str(),
                    1,
                  );
                }
              }
              _ => (),
            };
          }
        }

        let protocol = gen_protocol_from_yml(&file_content)?;
        yml.variables = match yml.variables {
          Some(mut variables) => {
            if let Some(protocol_variables) = protocol.variables {
              variables.extend(protocol_variables);
            }
            Some(variables)
          }
          None => protocol.variables,
        };
      }
    };
  }
  Ok(yml)
}

#[cfg(test)]
mod tests {
  use std::{env, fs};

  use crate::serde_decoding::gen_protocol_from_yml;

  use super::preprocessor;

  #[test]
  fn it_works() -> Result<(), Box<dyn std::error::Error>> {
    let path = env::current_dir()
      .unwrap()
      .join("files")
      .join("ethernet")
      .join("msrp.yml");
    println!("reading file: {:#?}", path);
    let yml = fs::read_to_string(path).unwrap();

    let protocol = gen_protocol_from_yml(&yml)?;
    let protocol = preprocessor(protocol)?;

    println!("\n\n{}", serde_yaml::to_string(&protocol).unwrap());

    Ok(())
  }
}
