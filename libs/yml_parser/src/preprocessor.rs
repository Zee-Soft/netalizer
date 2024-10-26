use crate::serde_decoding::Protocol;
use anyhow::Context;
use anyhow::Result;
use regex::Regex;
use serde_yaml::Value;

use std::collections::HashSet;
use std::{env, fs, path::Path};

use crate::file_open::gen_protocol_from_yml;
use crate::file_open::gen_protocol_parameters_from_yml;

pub fn preprocessor(yml: Protocol) -> Result<Protocol> {
  let mut file_names: HashSet<String> = HashSet::new();
  preprocessor_internal(yml, &mut file_names)
}

fn get_file(file_path: &str) -> Result<String> {
  let decoding_file_location = env::var("NETALIZER_FILE_ARCHIVE_LOCATION").unwrap_or(String::from(
    env::current_dir()
      .unwrap_or_default()
      .join("ANDF-files")
      .to_str()
      .unwrap_or(""),
  ));

  let file_location = file_path
    .replace(format!("file://").as_str(), "")
    .replace("/", std::path::MAIN_SEPARATOR_STR)
    .replace("{{NETALIZER_ARCHIVE}}", &decoding_file_location);
  let path = Path::new(&file_location);
  Ok(fs::read_to_string(&path).context(format!("could not open file {}", file_location))?)
}

fn preprocessor_internal(
  mut yml: Protocol,
  processed_files: &mut HashSet<String>,
) -> Result<Protocol> {
  if yml.template.is_some() {
    if let Some(templates) = yml.template.as_ref() {
      for template in templates.iter() {
        if processed_files.contains(&template.file) {
          return Err(anyhow::anyhow!("Recursion detected in template processing"));
        }
        processed_files.insert(template.file.clone());

        let mut file_content = get_file(template.file.as_str())?;

        let file_parameters = gen_protocol_parameters_from_yml(&file_content).context(format!(
          "could not extract parameters from {}",
          template.file
        ))?;

        if let Some(parameters) = file_parameters.parameters {
          for parameter in parameters.iter() {
            let param_value = template
              .parameters
              .as_ref()
              .context(format!("no value given for parameter {}", &parameter))?
              .get(parameter)
              .context(format!("no value given for parameter {}", &parameter))?;

            match param_value {
              Value::String(v) => {
                let anchor = format!("${{{{{template_name}}}}}", template_name = parameter);
                file_content = file_content.replace(&anchor, v.as_str());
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
                let reg = Regex::new(&reg_format).context("issue creating sequence regex")?;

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
                      serde_yaml::to_string(&value)
                        .context("could not convert value to string for injection")?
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
                let reg = Regex::new(&reg_format).context("issue creating mapping regex")?;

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
                      serde_yaml::to_string(&value)
                        .context("could not convert value to string for injection")?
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

        let protocol = preprocessor_internal(
          gen_protocol_from_yml(&file_content).context(format!(
            "could not generate protocol for file {} after preprocessing",
            template.file
          ))?,
          processed_files,
        )
        .context(format!("could not pre process  file {}", template.file))?;
        yml.decodings = match yml.decodings {
          Some(mut variables) => {
            if let Some(protocol_variables) = protocol.decodings {
              variables.extend(protocol_variables);
            }
            Some(variables)
          }
          None => protocol.decodings,
        };
      }
    };
  }
  Ok(yml)
}

#[cfg(test)]
mod tests {
  use std::{env, fs, path::PathBuf};

  use anyhow::Context;

  use crate::file_open::gen_protocol_from_yml;

  use super::preprocessor;

  #[test]
  fn msrp_test() -> Result<(), Box<dyn std::error::Error>> {
    let path = PathBuf::from(env::var("NETALIZER_FILE_ARCHIVE_LOCATION").unwrap_or("".to_string()))
      .join("ethernet")
      .join("msrp.yml");
    println!("reading file: {:#?}", path);
    let yml = fs::read_to_string(path).unwrap();

    let protocol =
      gen_protocol_from_yml(&yml).context("error when calling gen_protocol_from_yml")?;
    let protocol = preprocessor(protocol).context("preprocessor")?;

    println!("\n\n{}", serde_yaml::to_string(&protocol).unwrap());

    Ok(())
  }
}
