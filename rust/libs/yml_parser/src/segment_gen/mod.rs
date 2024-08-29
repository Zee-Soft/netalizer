mod segment_builder;

use std::{
  collections::HashMap,
  sync::{Arc, RwLock},
};

use crate::{
  expression_parser::{gen_expression, gen_expression_option},
  serde_decoding::{
    Decoding, DecodingSchema, ExpressionValue, Field, Group, Loop, ProtocolFile, Variable,
  },
  variable_selector::{get_full_path_tag, get_full_path_tag_from_name_as_string, get_variable},
  variables::RawEditableVariable,
};
use binary_parser::{
  Endianess, Expression, LoopState, NextSegment, Number, OperatorType, Tag, Token, VariableType,
};
use segment_builder::{
  build_segment_to_next_segment, get_length_of_schema, BuildNextSegment, SchemaVar,
};

pub fn gen_schema_from_protocol(
  protocol: ProtocolFile,
  states: &HashMap<String, u64>,
) -> Option<Arc<NextSegment>> {
  if let Decoding::Inline(decoding) = protocol.decoding.unwrap_or(Decoding::Name("".to_string())) {
    if let Some(next_segment) = get_segment_recur_single(decoding, &None, states, &"".to_string()) {
      Some(build_segment_to_next_segment(&next_segment))
    } else {
      None
    }
  } else {
    None
  }
}

pub fn get_segment_recur_single(
  decoding: Arc<DecodingSchema>,
  next_segment: &Option<Arc<RwLock<BuildNextSegment>>>,
  states: &HashMap<String, u64>,
  tag_path: &String,
) -> Option<Arc<RwLock<BuildNextSegment>>> {
  match decoding.as_ref() {
    DecodingSchema::Field(field) => match field {
      Field::Group(group) => {
        if let Some(recursion) = &group.recursion {
          let temp_if_continue_segment = Arc::new(RwLock::new(BuildNextSegment::Schema {
            schema: vec![],
            next_segment: next_segment.clone(),
          }));
          let loops = Arc::new(RwLock::new(match recursion {
            Loop::DoWhile { expression } => BuildNextSegment::Loop {
              condition: Arc::new(gen_expression(&expression, states, tag_path).or(
                &Expression::new(vec![
                  Token::Variable {
                    tag: get_full_path_tag("_do_while_count", tag_path),
                    var_type: VariableType::Value,
                  },
                  Token::Operator(OperatorType::LessThen),
                  Token::Constant(1.0),
                ]),
              )),
              // add a temp schema to the if_continue_segment
              if_continue_segment: temp_if_continue_segment,
              if_break_segment: next_segment.clone(),
              loop_states: vec![LoopState {
                key: get_full_path_tag("_do_while_count", tag_path),
                initial: Arc::new(Expression::Constant(0.0)),
                increment: Arc::new(Expression::Constant(1.0)),
              }],
            },
            Loop::For {
              expression,
              states: loop_states,
            } => BuildNextSegment::Loop {
              condition: Arc::new(gen_expression(&expression, states, tag_path)),
              if_continue_segment: temp_if_continue_segment,
              if_break_segment: next_segment.clone(),
              loop_states: loop_states.iter().fold(Vec::new(), |mut acc, state| {
                acc.push(LoopState {
                  key: get_full_path_tag(&state.key, tag_path),
                  initial: Arc::new(gen_expression(&state.initial, states, tag_path)),
                  increment: Arc::new(gen_expression(&state.increment, states, tag_path)),
                });
                acc
              }),
            },
            Loop::While { expression } => BuildNextSegment::Loop {
              condition: Arc::new(gen_expression(&expression, states, tag_path)),
              if_continue_segment: temp_if_continue_segment,
              if_break_segment: next_segment.clone(),
              loop_states: Vec::new(),
            },
            Loop::Count { expression } => BuildNextSegment::Loop {
              condition: Arc::new(Expression::new(vec![
                Token::Variable {
                  tag: get_full_path_tag("_count", tag_path),
                  var_type: VariableType::Value,
                },
                Token::Operator(OperatorType::LessThen),
                gen_expression(&expression, states, tag_path).get_tokens(),
              ])),
              if_continue_segment: temp_if_continue_segment,
              if_break_segment: next_segment.clone(),
              loop_states: vec![LoopState {
                key: get_full_path_tag("_count", tag_path),
                initial: Arc::new(Expression::Constant(0.0)),
                increment: Arc::new(Expression::Constant(1.0)),
              }],
            },
          }));

          let group = gen_group(group, &Some(loops.clone()), states, tag_path);
          if let Some(group) = group {
            if let BuildNextSegment::Loop {
              ref mut if_continue_segment,
              ..
            } = *loops.write().unwrap()
            {
              *if_continue_segment = group;
            }
          } else {
            if let BuildNextSegment::Loop {
              ref mut if_continue_segment,
              ..
            } = *loops.write().unwrap()
            {
              *if_continue_segment = loops.clone();
            }
          }
          Some(loops)
        } else {
          gen_group(group, next_segment, states, tag_path)
        }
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
              Some(true_next_segment) => Some(Arc::new(RwLock::new(BuildNextSegment::If {
                expression: Arc::new(gen_expression(&ex.expression, &states, tag_path)),
                if_true_segment: true_next_segment,
                if_false_segment: next_segment.clone(),
              }))),
              None => acc.clone(),
            }
          })
      }
      Field::Hook(hook) => {
        let tag = get_full_path_tag_from_name_as_string(&hook.tag, &hook.name, tag_path);

        Some(Arc::new(RwLock::new(BuildNextSegment::Hook {
          hook: hook.tag.as_ref().map_or_else(
            || {
              hook
                .name
                .as_ref()
                .map_or(Tag::get_tag(""), |x| get_full_path_tag(x, tag_path))
            },
            |x| get_full_path_tag(x, tag_path),
          ),
          variable: Arc::new(RawEditableVariable::new(
            Arc::new(hook.aliases.as_ref().map_or(vec![], |x| {
              x.iter().map(|x| get_full_path_tag(x, tag_path)).collect()
            })),
            Tag::get_tag(&tag),
            Endianess::BigEndian,
            Arc::new(Expression::Constant(0.0)),
            Arc::new(gen_expression_option(&hook.length, &states, &tag)),
          )),
          next_segment: next_segment.clone(),
        })))
      }
      Field::Switch(switch) => {
        let mut cases: std::collections::HashMap<i64, Option<Arc<RwLock<BuildNextSegment>>>> =
          std::collections::HashMap::new();

        switch.cases.iter().for_each(|(key, val)| {
          cases.insert(
            key.clone(),
            get_segment_recur_single(val.clone(), next_segment, states, tag_path),
          );
        });
        Some(Arc::new(RwLock::new(BuildNextSegment::Switch {
          expression: Arc::new(gen_expression(&switch.expression, states, &tag_path)),
          cases: cases,
          default: next_segment.clone(),
        })))
      }
    },
    DecodingSchema::Variable(variable) => {
      let schema = Vec::new();
      let (new_next_segment, schema) =
        gen_variable(variable, schema, &next_segment, states, tag_path);

      if let Some(n) = next_segment {
        if let Some(m) = new_next_segment {
          if Arc::ptr_eq(&m, &n) {
            Some(Arc::new(RwLock::new(BuildNextSegment::Schema {
              schema: schema,
              next_segment: next_segment.clone(),
            })))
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
  next_segment: &Option<Arc<RwLock<BuildNextSegment>>>,
  states: &HashMap<String, u64>,
  tag_path: &String,
) -> Option<Arc<RwLock<BuildNextSegment>>> {
  let mut next_segment = next_segment.clone();
  let mut schema = Vec::new();

  for decoding in decodings.iter().rev() {
    next_segment = match decoding.as_ref() {
      DecodingSchema::Field(_) => {
        if schema.len() > 0 {
          next_segment = Some(Arc::new(RwLock::new(BuildNextSegment::Schema {
            schema: schema,
            next_segment,
          })));
          schema = Vec::new();
        }
        get_segment_recur_single(decoding.clone(), &next_segment, states, tag_path)
      }

      DecodingSchema::Variable(variable) => {
        (next_segment, schema) = gen_variable(variable, schema, &next_segment, states, tag_path);
        next_segment
      }
    }
  }

  if schema.len() > 0 {
    Some(Arc::new(RwLock::new(BuildNextSegment::Schema {
      schema: schema,
      next_segment,
    })))
  } else {
    next_segment
  }
}

fn get_group_variable(
  group: &Group,
  tag: &str,
  tag_path: &str,
  states: &HashMap<String, u64>,
  length: &Number,
) -> Arc<RawEditableVariable> {
  Arc::new(RawEditableVariable::new(
    Arc::new(group.aliases.as_ref().map_or(vec![], |x| {
      x.iter().map(|x| get_full_path_tag(x, tag_path)).collect()
    })),
    Tag::get_tag(&tag),
    Endianess::BigEndian,
    Arc::new(gen_expression(
      &group.start.as_ref().unwrap_or(&ExpressionValue::Integer(0)),
      &states,
      tag,
    )),
    Arc::new(
      gen_expression(&ExpressionValue::Integer(0), &states, tag)
        .add(&Expression::Constant(length.clone())),
    ),
  ))
}

fn gen_group(
  group: &Group,
  next_segment: &Option<Arc<RwLock<BuildNextSegment>>>,
  states: &HashMap<String, u64>,
  tag_path: &String,
) -> Option<Arc<RwLock<BuildNextSegment>>> {
  // create a group end segment to be used as the end of the group
  let end_group_rc = Arc::new(RwLock::new(BuildNextSegment::GroupEnd {
    next_segment: next_segment.clone(),
  }));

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
    return Some(Arc::new(RwLock::new(BuildNextSegment::Schema {
      schema: vec![SchemaVar::new(
        get_group_variable(group, &tag, tag_path, states, &0.0),
        false,
      )],
      next_segment: next_segment.clone(),
    })));
  }

  // check if the children are dynamic size by simply seeing if we have multiple next segments
  // if we only have one segment then simply add the group variable to the schema and continue
  // we do this for performance reasons
  if let BuildNextSegment::Schema {
    ref schema,
    ref next_segment,
  } = *group_field_segments.read().unwrap()
  {
    let schema_length = get_length_of_schema(schema);
    if let Expression::Constant(length) = schema_length {
      let mut schema = schema.to_vec();
      schema.push(SchemaVar::new(
        get_group_variable(group, &tag, tag_path, states, &length),
        false,
      ));
      return Some(Arc::new(RwLock::new(BuildNextSegment::Schema {
        schema: schema,
        next_segment: next_segment.clone(),
      })));
    }
  }

  let start_group = Arc::new(RwLock::new(BuildNextSegment::GroupStart {
    group: get_group_variable(group, &tag, tag_path, states, &0.0),
    next_segment: group_field_segments,
  }));
  Some(start_group)
}

fn gen_variable(
  variable: &Variable,
  schema: Vec<SchemaVar>,
  next_segment: &Option<Arc<RwLock<BuildNextSegment>>>,
  states: &HashMap<String, u64>,
  tag_path: &String,
) -> (Option<Arc<RwLock<BuildNextSegment>>>, Vec<SchemaVar>) {
  let mut next_segment = next_segment.clone();
  let mut schema = schema;

  let tag = get_full_path_tag_from_name_as_string(&variable.tag, &variable.name, tag_path);
  let enabled = Arc::new(gen_expression_option(&variable.enable, states, &tag));
  let start = Arc::new(gen_expression_option(&variable.start, states, &tag));
  let length = Arc::new(gen_expression_option(&variable.length, states, &tag));
  // if variable.length.

  let next_segment = if let Expression::Variable(_) = start.as_ref() {
    if schema.len() > 0 {
      next_segment = Some(Arc::new(RwLock::new(BuildNextSegment::Schema {
        schema: schema,
        next_segment,
      })));
      schema = Vec::new();
    }

    Some(Arc::new(RwLock::new(BuildNextSegment::Schema {
      schema: vec![SchemaVar::new(
        get_variable(variable, &states, tag_path),
        false,
      )],
      next_segment: next_segment.clone(),
    })))
  } else if let Expression::Variable(_) = length.as_ref() {
    if schema.len() > 0 {
      next_segment = Some(Arc::new(RwLock::new(BuildNextSegment::Schema {
        schema: schema,
        next_segment,
      })));
      schema = vec![SchemaVar::new(
        get_variable(variable, &states, tag_path),
        true,
      )];
    } else {
      schema.push(SchemaVar::new(
        get_variable(variable, &states, tag_path),
        true,
      ));
    }
    next_segment
  } else if let Expression::Variable(_) = enabled.as_ref() {
    if schema.len() > 0 {
      next_segment = Some(Arc::new(RwLock::new(BuildNextSegment::Schema {
        schema: schema,
        next_segment,
      })));
      schema = Vec::new();
    }

    Some(Arc::new(RwLock::new(BuildNextSegment::If {
      expression: enabled.clone(),
      if_true_segment: Arc::new(RwLock::new(BuildNextSegment::Schema {
        schema: vec![SchemaVar::new(
          get_variable(variable, &states, tag_path),
          true,
        )],
        next_segment: next_segment.clone(),
      })),
      if_false_segment: next_segment.clone(),
    })))
  } else {
    schema.push(SchemaVar::new(
      get_variable(variable, &states, tag_path),
      true,
    ));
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
