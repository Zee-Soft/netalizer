use std::{collections::HashMap, sync::Arc};

use crate::{
  expression_parser::{gen_expression, gen_expression_option},
  serde_decoding::{Decoding, DecodingSchema, ExpressionValue, Field, ProtocolFile, Variable},
  variable_selector::{get_full_path_tag, get_full_path_tag_from_name_as_string, get_variable},
};
use binary_parser::{Endianess, Expression, NextSegment, RawVariable, StaticSchemaBuilder, Tag};

pub fn gen_schema_from_protocol(
  protocol: ProtocolFile,
  states: &HashMap<String, u64>,
) -> Option<Arc<NextSegment>> {
  if let Decoding::Inline(decoding) = protocol.decoding.unwrap_or(Decoding::Name("".to_string())) {
    get_segment_recur_single(decoding, &None, states, &"".to_string())
  } else {
    None
  }
}

pub fn get_segment_recur_single(
  decoding: Arc<DecodingSchema>,
  next_segment: &Option<Arc<NextSegment>>,
  states: &HashMap<String, u64>,
  tag_path: &String,
) -> Option<Arc<NextSegment>> {
  match decoding.as_ref() {
    DecodingSchema::Field(field) => match field {
      Field::Group(group) => {
        // create a group end segment to be used as the end of the group
        let end_group_rc = Arc::new(NextSegment::GroupEnd {
          next_segment: next_segment.clone(),
        });

        let tag = get_full_path_tag_from_name_as_string(&group.tag, &group.name, tag_path);

        let group_field_segments = get_segment_recur_multi(
          group.fields.as_ref(),
          &Some(end_group_rc.clone()),
          states,
          &tag,
        )
        .unwrap_or(end_group_rc.clone());

        if Arc::ptr_eq(&group_field_segments, &end_group_rc.clone()) {
          // if the group has no fields then we can simply return the next segment
          return next_segment.clone();
        }

        let group_var = Arc::new(RawVariable::new(
          Arc::new(group.aliases.as_ref().map_or(vec![], |x| {
            x.iter().map(|x| get_full_path_tag(x, tag_path)).collect()
          })),
          Tag::get_tag(&tag),
          Endianess::BigEndian,
          Arc::new(gen_expression(
            &group.start.as_ref().unwrap_or(&ExpressionValue::Integer(0)),
            &states,
            tag.as_str(),
          )),
          Arc::new(gen_expression(
            &ExpressionValue::Integer(0),
            &states,
            tag.as_str(),
          )),
        ));

        // check if the children are dynamic size by simply seeing if we have multiple next segments
        // if we only have one segment then simply add the group variable to the schema and continue
        // we do this for performance reasons
        if let NextSegment::Schema {
          schema,
          next_segment,
        } = group_field_segments.as_ref()
        {
          if Arc::ptr_eq(
            &next_segment.clone().unwrap_or(end_group_rc.clone()),
            &end_group_rc.clone(),
          ) {
            return Some(Arc::new(NextSegment::Schema {
              schema: StaticSchemaBuilder::from_next_segment_add_variable(schema, group_var),
              next_segment: next_segment.clone(),
            }));
          }
        }

        let start_group = Arc::new(NextSegment::GroupStart {
          group: group_var,
          next_segment: group_field_segments,
        });
        Some(start_group)
      }
      Field::ElseIf(else_if) => {
        else_if
          .expressions
          .iter()
          .rev()
          .fold(next_segment.clone(), |acc, ex| {
            let decoding =
              get_segment_recur_single(ex.decoding.clone(), next_segment, states, tag_path);

            match decoding {
              Some(true_next_segment) => Some(Arc::new(NextSegment::If {
                expression: Arc::new(gen_expression(&ex.expression, &states, tag_path)),
                if_true_segment: true_next_segment,
                if_false_segment: next_segment.clone(),
              })),
              None => acc.clone(),
            }
          })
      }
      Field::Hook(hook) => {
        let tag = get_full_path_tag_from_name_as_string(&hook.tag, &hook.name, tag_path);

        Some(Arc::new(NextSegment::Hook {
          hook: hook.tag.as_ref().map_or_else(
            || {
              hook
                .name
                .as_ref()
                .map_or(Tag::get_tag(""), |x| get_full_path_tag(x, tag_path))
            },
            |x| get_full_path_tag(x, tag_path),
          ),
          variable: Arc::new(RawVariable::new(
            Arc::new(hook.aliases.as_ref().map_or(vec![], |x| {
              x.iter().map(|x| get_full_path_tag(x, tag_path)).collect()
            })),
            Tag::get_tag(&tag),
            Endianess::BigEndian,
            Arc::new(Expression::Constant(0.0)),
            Arc::new(gen_expression_option(&hook.length, &states, &tag)),
          )),
          next_segment: next_segment.clone(),
        }))
      }
      Field::Switch(switch) => {
        let mut cases: std::collections::HashMap<i64, Option<Arc<NextSegment>>> =
          std::collections::HashMap::new();

        switch.cases.iter().for_each(|(key, val)| {
          cases.insert(
            key.clone(),
            get_segment_recur_single(val.clone(), next_segment, states, tag_path),
          );
        });
        Some(Arc::new(NextSegment::Switch {
          expression: Arc::new(gen_expression(&switch.expression, states, &tag_path)),
          cases: cases,
          default: next_segment.clone(),
        }))
      }
    },
    DecodingSchema::Variable(variable) => {
      let schema = StaticSchemaBuilder::new();
      let (new_next_segment, schema) =
        gen_variable(variable, schema, &next_segment, states, tag_path);

      if let Some(n) = next_segment {
        if let Some(m) = new_next_segment {
          if Arc::ptr_eq(&m, &n) {
            Some(Arc::new(NextSegment::Schema {
              schema: schema.build(),
              next_segment: next_segment.clone(),
            }))
          } else {
            next_segment.clone()
          }
        } else {
          next_segment.clone()
        }
      } else {
        next_segment.clone()
      }
    }
  }
}

pub fn get_segment_recur_multi(
  decodings: &Vec<Arc<DecodingSchema>>,
  next_segment: &Option<Arc<NextSegment>>,
  states: &HashMap<String, u64>,
  tag_path: &String,
) -> Option<Arc<NextSegment>> {
  let mut next_segment = next_segment.clone();
  let mut schema = StaticSchemaBuilder::new();

  for decoding in decodings.iter().rev() {
    next_segment = match decoding.as_ref() {
      DecodingSchema::Field(_) => {
        if schema.get_number_of_variables() > 0 {
          next_segment = Some(Arc::new(NextSegment::Schema {
            schema: schema.build(),
            next_segment,
          }));
          schema = StaticSchemaBuilder::new();
        }
        get_segment_recur_single(decoding.clone(), &next_segment, states, tag_path)
      }

      DecodingSchema::Variable(variable) => {
        (next_segment, schema) = gen_variable(variable, schema, &next_segment, states, tag_path);
        next_segment
      }
    }
  }

  if schema.get_number_of_variables() > 0 {
    Some(Arc::new(NextSegment::Schema {
      schema: schema.build(),
      next_segment,
    }))
  } else {
    next_segment
  }
}

fn gen_variable(
  variable: &Variable,
  schema: StaticSchemaBuilder,
  next_segment: &Option<Arc<NextSegment>>,
  states: &HashMap<String, u64>,
  tag_path: &String,
) -> (Option<Arc<NextSegment>>, StaticSchemaBuilder) {
  let mut next_segment = next_segment.clone();
  let mut schema = schema;

  let tag = get_full_path_tag_from_name_as_string(&variable.tag, &variable.name, tag_path);
  let enabled = Arc::new(gen_expression_option(&variable.enable, states, &tag));
  let start = Arc::new(gen_expression_option(&variable.start, states, &tag));
  let length = Arc::new(gen_expression_option(&variable.length, states, &tag));
  // if variable.length.

  let next_segment = if let Expression::Variable(_) = start.as_ref() {
    if schema.get_number_of_variables() > 0 {
      next_segment = Some(Arc::new(NextSegment::Schema {
        schema: schema.build(),
        next_segment,
      }));
      schema = StaticSchemaBuilder::new();
    }

    Some(Arc::new(NextSegment::Schema {
      schema: StaticSchemaBuilder::new()
        .add_variable(get_variable(variable, &states, tag_path), false)
        .build(),
      next_segment: next_segment.clone(),
    }))
  } else if let Expression::Variable(_) = length.as_ref() {
    if schema.get_number_of_variables() > 0 {
      next_segment = Some(Arc::new(NextSegment::Schema {
        schema: schema.build(),
        next_segment,
      }));
      schema =
        StaticSchemaBuilder::new().add_variable(get_variable(variable, &states, tag_path), true);
    } else {
      schema = schema.add_variable(get_variable(variable, &states, tag_path), true);
    }
    next_segment
  } else if let Expression::Variable(_) = enabled.as_ref() {
    if schema.get_number_of_variables() > 0 {
      next_segment = Some(Arc::new(NextSegment::Schema {
        schema: schema.build(),
        next_segment,
      }));
      schema = StaticSchemaBuilder::new();
    }

    Some(Arc::new(NextSegment::If {
      expression: enabled.clone(),
      if_true_segment: Arc::new(NextSegment::Schema {
        schema: StaticSchemaBuilder::new()
          .add_variable(get_variable(variable, &states, tag_path), true)
          .build(),
        next_segment: next_segment.clone(),
      }),
      if_false_segment: next_segment.clone(),
    }))
  } else {
    schema = schema.add_variable(get_variable(variable, &states, tag_path), true);
    next_segment
  };

  (next_segment, schema)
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

      let protocol = gen_protocol_from_yml(&yml)?;

      println!("DISPLAY THE PROTOCOL {:#?}", protocol);
    }

    Ok(())
  }
}
