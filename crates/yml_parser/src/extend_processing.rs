use std::{
  collections::{HashMap, HashSet},
  sync::Arc,
};

use anyhow::{Context, Result};
use protocol_to_hook::DecodingSchema;
use serde_yaml::Value;

pub fn extend_processing(
  schema: crate::serde_decoding::Protocol,
) -> Result<protocol_to_hook::Protocol> {
  let hooks: Vec<protocol_to_hook::HookLister> = if let Some(hooks) = schema.hooks.as_ref() {
    hooks
      .iter()
      .map(|x| -> Result<protocol_to_hook::HookLister> {
        Ok(protocol_to_hook::HookLister {
          expression: x.expression.clone(),
          location: x.location.clone(),
          decoding: Arc::new(process_decoding(&x.decoding, &schema.decodings)?),
        })
      })
      .collect::<Result<Vec<protocol_to_hook::HookLister>>>()?
  } else {
    Vec::new()
  };

  let derived_messages: Vec<protocol_to_hook::DerivedMessageLister> =
    if let Some(derived_messages) = schema.derived_messages.as_ref() {
      derived_messages
        .iter()
        .map(|x| process_derived_message(x, &schema.decodings))
        .collect::<Result<Vec<protocol_to_hook::DerivedMessageLister>>>()?
    } else {
      Vec::new()
    };

  Ok(protocol_to_hook::Protocol {
    hooks,
    derived_messages,
  })
}

fn process_derived_message(
  derived_message: &crate::serde_decoding::DerivedMessageLister,
  decodings: &Option<HashMap<String, Arc<DecodingSchema>>>,
) -> Result<protocol_to_hook::DerivedMessageLister> {
  Ok(protocol_to_hook::DerivedMessageLister {
    expression: derived_message.expression.clone(),
    location: derived_message.location.clone(),
    init: derived_message.init.clone(),
    lua: derived_message.lua.clone(),
    entry_decoding: resolve_init_decoding(&derived_message.init, decodings)?,
  })
}

fn resolve_init_decoding(
  init: &str,
  decodings: &Option<HashMap<String, Arc<DecodingSchema>>>,
) -> Result<Option<Arc<protocol_to_hook::DecodingSchema>>> {
  let Some(decodings) = decodings else {
    return Ok(None);
  };

  let target_tag = init.strip_suffix(".main").unwrap_or(init);

  for (name, _) in decodings.iter() {
    let processed = process_decoding(name, &Some(decodings.clone()))?;
    if decoding_root_tag(&processed).as_deref() == Some(target_tag) {
      return Ok(Some(Arc::new(processed)));
    }
  }

  Ok(None)
}

fn decoding_root_tag(decoding: &protocol_to_hook::DecodingSchema) -> Option<String> {
  match decoding {
    protocol_to_hook::DecodingSchema::Field(field) => match field {
      protocol_to_hook::Field::Group(group) => group.tag.clone(),
      protocol_to_hook::Field::Hook(hook) => hook.tag.clone(),
      protocol_to_hook::Field::Lua(lua) => lua.tag.clone(),
      protocol_to_hook::Field::DerivedMessage(derived_message) => derived_message.tag.clone(),
      _ => None,
    },
    protocol_to_hook::DecodingSchema::Variable(variable) => variable.tag.clone(),
  }
}

/// Resolve a hook's `decoding:` string reference against the top-level
/// `decodings:` map, recursively inlining any `extend:` chains.
///
/// Inline decoding objects are no longer accepted at the hook level — they
/// must be declared in `decodings:` and referenced by name. Callers that
/// receive YAML containing inline objects (e.g. the DBC transcoder) must
/// lift them out before reaching this point.
fn process_decoding(
  name: &str,
  decodings: &Option<HashMap<String, Arc<DecodingSchema>>>,
) -> Result<protocol_to_hook::DecodingSchema> {
  let decodings = decodings.clone().unwrap_or_default();

  let resolved = extract_state_from_decoding(
    serde_yaml::to_value(
      decodings
        .get(name)
        .context(format!("variable {} not found in Variable list", name))?
        .clone(),
    )
    .context(format!(
      "could not extract serde value from variable {}",
      name
    ))?,
    &mut decodings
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
  )?;

  serde_yaml::from_value(resolved).context("could not extract serde value from final decoding")
}

fn extract_state_from_decoding(
  mut decoding: Value,
  decodings: &mut HashMap<String, Value>,
  state: &mut HashSet<String>,
) -> Result<Value> {
  if let Some(decoding) = decoding.as_mapping_mut() {
    let extend: Option<&Value> = decoding.get("extend");

    if let Some(extend) = extend
      && !extend.is_null()
    {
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

  use crate::{extend_processing::extend_processing, file_open::gen_protocol_from_yml};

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
