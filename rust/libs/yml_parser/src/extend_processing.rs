use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result};
use serde_yaml::Value;
use thiserror::Error;

use crate::serde_decoding::{Decoding, ProtocolFile};

pub fn extend_processing(mut schema: ProtocolFile) -> Result<ProtocolFile> {
  let decoding = schema
    .decoding
    .as_ref()
    .context("Decoding not found in yml")?;

  let variables = schema.variables.clone().unwrap_or_default();

  schema.decoding = Some(Decoding::Inline(
    serde_yaml::from_value(match decoding {
      Decoding::Inline(decoding_schema) => {
        let decoding_yml =
          serde_yaml::to_value(decoding_schema).context("could not decode schema")?;
        extract_state_from_decoding(
          decoding_yml,
          &mut variables
            .iter()
            .map(|(k, v)| {
              Ok((
                k.clone(),
                serde_yaml::to_value(v)
                  .context(format!("could not extract value from key {}", k))?,
              ))
            })
            .collect::<Result<_>>()
            .context("issue creating variable hashmap")?,
          &mut HashSet::new(),
        )?
      }
      Decoding::Name(name) => extract_state_from_decoding(
        serde_yaml::to_value(
          variables
            .get(name)
            .context(format!("variable {} not found in Variable list", name))?
            .clone(),
        )
        .context(format!(
          "could not extract serde value from variable {}",
          name
        ))?,
        &mut variables
          .iter()
          .map(|(k, v)| {
            Ok((
              k.clone(),
              serde_yaml::to_value(v)
                .context(format!("variable {} not found in Variable list", name))?,
            ))
          })
          .collect::<Result<_>>()
          .context("issue creating variable hashmap")?,
        &mut HashSet::new(),
      )?,
    })
    .context("could not extract serde value from final decoding")?,
  ));

  schema.variables = None;

  Ok(schema)
}

fn extract_state_from_decoding(
  mut decoding: Value,
  decodings: &mut HashMap<String, Value>,
  state: &mut HashSet<String>,
) -> Result<Value> {
  if let Some(decoding) = decoding.as_mapping_mut() {
    let extend: Option<&Value> = decoding.get("extend");

    if let Some(extend) = extend {
      if !extend.is_null() {
        let extend_str = extend
          .as_str()
          .context("extend Value must be a string")?
          .to_string();
        if state.get(&extend_str).is_none() {
          state.insert(extend_str.clone());

          let new_val = extract_state_from_decoding(
            decodings
              .get(&extend_str)
              .context(format!("{} variable not included", extend_str))?
              .clone(),
            decodings,
            state,
          )?;
          decodings.insert(extend_str.clone(), new_val);
        }
        let mapping = decodings
          .get(&extend_str)
          .context(format!("{} variable not included", extend_str))?
          .as_mapping()
          .context("variable Value must be a key value pair")?;

        for (k, v) in mapping {
          if decoding
            .get(k.as_str().context("key value must be type string")?)
            .and_then(|f| if f.is_null() { None } else { Some(f) })
            .is_none()
          {
            decoding.insert(k.clone(), v.clone());
          }
        }
        decoding.remove("extend");
      }
    }

    if let Some(decoding_fields) = decoding.get("fields") {
      let fields = decoding_fields
        .as_sequence()
        .context("fields Value must be a sequence")?;

      let fields_decoding: Result<Vec<Value>> = fields
        .iter()
        .map(|f| extract_state_from_decoding(f.clone(), decodings, state))
        .collect();

      decoding.insert(
        Value::String(String::from("fields")),
        Value::Sequence(fields_decoding.context("could not decode fields")?),
      );
    }
  }

  Ok(decoding)
}

#[cfg(test)]
mod tests {
  use std::{env, fs};

  use crate::{extend_processing::extend_processing, serde_decoding::gen_protocol_from_yml};

  #[test]
  fn it_works() -> Result<(), Box<dyn std::error::Error>> {
    let path = env::current_dir()
      .unwrap()
      .join("files")
      .join("ethernet")
      .join("ethernet.yml");
    println!("reading file: {:#?}", path);
    let yml = fs::read_to_string(path).unwrap();

    let protocol = gen_protocol_from_yml(&yml)?;
    // let protocol = preprocessor(protocol)?;
    let protocol = extend_processing(protocol)?;

    println!("\n\n{}", serde_yaml::to_string(&protocol).unwrap());

    Ok(())
  }
}
