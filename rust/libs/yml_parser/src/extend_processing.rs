use std::{collections::HashMap, error::Error, rc::Rc};

use crate::serde_decoding::{Decoding, DecodingSchema, Field, Group, ProtocolFile};

pub fn extend_processing(mut yml: ProtocolFile) -> Result<ProtocolFile, Box<dyn Error>> {
	serde_yaml::to_value(yml)
  let decoding = match yml.decoding.as_ref() {
    Some(decoding) => decoding,
    None => {
      return Err(Box::<dyn std::error::Error>::from(
        "Decoding not found in yml",
      ))
    }
  };

  yml.decoding = Some(Decoding::Inline(match decoding {
    Decoding::Inline(decoding_schema) => {
      extract_state_from_decoding(decoding_schema.clone(), &yml.variables)
    }
    Decoding::Name(name) => {
      if let Some(variables) = yml.variables {
        extract_state_from_decoding(
          variables
            .get(name)
            .ok_or(Box::<dyn std::error::Error>::from(
              "Variable not found in yml",
            ))?
            .clone(),
          &yml.variables.unwrap_or_default(),
        )
      } else {
        return Err(Box::<dyn std::error::Error>::from(
          "no Variables found in yml",
        ));
      }
    }
  }));

  Ok(yml)
}

fn extract_state_from_decoding(
  mut decoding: Rc<DecodingSchema>,
  mut decodings: &HashMap<String, Rc<DecodingSchema>>,
) -> Result<Rc<DecodingSchema>, Box<dyn std::error::Error>> {
  match decoding.as_ref() {
    DecodingSchema::Field(field) => match field {
      Field::Group(group) => {
        let fields = group
          .fields
          .iter()
          .map(|field| extract_state_from_decoding(field.clone(), decodings))
          .collect();

        let extended = if let Some(extend) = group.extend {
          if let Some(decoding) = decodings.get(&extend) {
            Some(extract_state_from_decoding(decoding.clone(), decodings)?)
          } else {
            return Err(Box::<dyn std::error::Error>::from(format!(
              "Variable {} not found in yml",
              extend
            )))?;
          }
        } else {
          None
        };

        if let Some(extended) = extended {
          if let Group(extended_group) = extended {
            Ok(Rc::new(DecodingSchema::Field(Field::Group(Group {
              name: group.name.or_else(|| extended_group.and_then(|x| x.name)),
              short_name: group
                .short_name
                .or_else(|| extended_group.and_then(|x| x.short_name)),
              long_name: group
                .long_name
                .or_else(|| extended_group.and_then(|x| x.long_name)),
              tag: group.tag.or_else(|| extended_group.and_then(|x| x.tag)),
              extend: None,
              aliases: group
                .aliases
                .or_else(|| extended_group.and_then(|x| x.aliases)),
              start: group.start.or_else(|| extended_group.and_then(|x| x.start)),
              fields: group
                .fields
                .or_else(|| extended_group.and_then(|x| x.fields)),
              enable: group
                .enable
                .or_else(|| extended_group.and_then(|x| x.enable)),
              recursion: group
                .recursion
                .or_else(|| extended_group.and_then(|x| x.recursion)),
            }))))
          } else {
            return Err(Box::<dyn std::error::Error>::from(format!(
              "Variable {} not found in yml",
              extend
            )))?;
          }
        } else {
          return Err(Box::<dyn std::error::Error>::from(format!(
            "Variable {} not found in yml",
            extend
          )))?;
        }
      }
      Field::Switch(switch) => {
        for case in switch.cases.iter() {
          decoding = extract_state_from_decoding(case.1.clone());
        }
      }
      Field::ElseIf(else_if) => {
        for expression in else_if.expressions.iter() {
          decoding = extract_state_from_decoding(expression.decoding.clone());
        }
      }
      Field::Hook(hook) => {
        for field in hook.fields.iter() {
          decoding = extract_state_from_decoding(field.clone());
        }
      }
    },
    DecodingSchema::Variable(variable) => {}
  }
}
