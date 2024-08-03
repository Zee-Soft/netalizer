mod expression_parser;
mod extend_processing;
mod preprocessor;
mod serde_decoding;
mod state_extractor;
mod variable_selector;

use expression_parser::{gen_expression, gen_expression_option};
use variable_selector::{get_variable, str_to_tag};

use std::{borrow::Borrow, collections::HashMap, rc::Rc};

use binary_parser::{
  Endianess, Expression, GroupVariable, NextSegment, RawVariable, StaticSchemaBuilder, Tag,
};
use serde_decoding::{Decoding, DecodingSchema, Field, ProtocolFile, Variable};

// pub fn gen_schema_from_protocol(protocol: ProtocolFile) {
//   let version = protocol.version;

//   let template = protocol.template;
//   let variables = protocol.variable.unwrap_or(HashMap::new());
//   let decoding = protocol.decoding;
//   let hooks = protocol.hooks.unwrap_or(Vec::new());
// }

pub fn get_segment_recur_single(
  decoding: Rc<DecodingSchema>,
  decodings_lookup: &HashMap<String, Rc<DecodingSchema>>,
  next_segment: &Option<Rc<NextSegment>>,
) -> Option<Rc<NextSegment>> {
  match decoding.borrow() {
    DecodingSchema::Field(field) => match field {
      Field::Group(group) => {
        let end_group_rc = Rc::new(NextSegment::GroupEnd {
          next_segment: next_segment.clone(),
        });

        let internals = get_segment_recur_multi(
          group.fields.as_ref(),
          decodings_lookup,
          &Some(end_group_rc.clone()),
        )
        .unwrap_or(end_group_rc.clone());

        if Rc::ptr_eq(&internals, &end_group_rc.clone()) {
          return next_segment.clone();
        }

        let group_var = Rc::new(GroupVariable::new(
          Rc::new(
            group
              .aliases
              .as_ref()
              .map_or(vec![], |x| x.iter().map(str_to_tag).collect()),
          ),
          group.tag.as_ref().map_or_else(
            || group.name.as_ref().map_or(Tag::get_tag(""), str_to_tag),
            str_to_tag,
          ),
          group
            .start
            .as_ref()
            .map_or(None, |x| Some(Rc::new(gen_expression(&x)))),
        ));

        // check if the children are dynamic size by simply seeing if we have multiple next segments
        // if we only have one segment then simply add the group variable to the schema and continue
        // we do this for performance reasons
        if let NextSegment::Schema {
          schema,
          next_segment,
        } = internals.as_ref()
        {
          if Rc::ptr_eq(
            &next_segment.clone().unwrap_or(end_group_rc.clone()),
            &end_group_rc.clone(),
          ) {
            return Some(Rc::new(NextSegment::Schema {
              schema: StaticSchemaBuilder::from_next_segment_add_variable(schema, group_var),
              next_segment: next_segment.clone(),
            }));
          }
        }

        let start_group = Rc::new(NextSegment::GroupStart {
          group: group_var,
          next_segment: internals,
        });
        Some(start_group)
      }
      Field::ElseIf(else_if) => {
        else_if
          .expression
          .iter()
          .rev()
          .fold(next_segment.clone(), |acc, ex| {
            let decoding = match &ex.decoding {
              Decoding::Name(name) => decodings_lookup.get(name)?.clone(),
              Decoding::Inline(inline) => inline.clone(),
            };
            let decoding = get_segment_recur_single(decoding, decodings_lookup, next_segment);

            match decoding {
              Some(true_next_segment) => Some(Rc::new(NextSegment::If {
                expression: Rc::new(gen_expression(&ex.expression)),
                if_true_segment: true_next_segment,
                if_false_segment: next_segment.clone(),
              })),
              None => acc.clone(),
            }
          })
      }
      Field::Hook(hook) => Some(Rc::new(NextSegment::Hook {
        hook: hook.tag.as_ref().map_or_else(
          || hook.name.as_ref().map_or(Tag::get_tag(""), str_to_tag),
          str_to_tag,
        ),
        variable: Rc::new(RawVariable::new(
          Rc::new(
            hook
              .aliases
              .as_ref()
              .map_or(vec![], |x| x.iter().map(str_to_tag).collect()),
          ),
          hook.tag.as_ref().map_or_else(
            || hook.name.as_ref().map_or(Tag::get_tag(""), str_to_tag),
            str_to_tag,
          ),
          Endianess::BigEndian,
          Rc::new(Expression::Constant(0.0)),
          Rc::new(gen_expression_option(&hook.length)),
        )),
        next_segment: next_segment.clone(),
      })),
      Field::Switch(switch) => {
        let mut cases: std::collections::HashMap<i64, Option<Rc<NextSegment>>> =
          std::collections::HashMap::new();

        switch.cases.iter().for_each(|(key, val)| {
          cases.insert(
            key.clone(),
            get_segment_recur_single(val.clone(), decodings_lookup, next_segment),
          );
        });
        Some(Rc::new(NextSegment::Switch {
          expression: Rc::new(gen_expression(&switch.expression)),
          cases: cases,
          default: next_segment.clone(),
        }))
      }
    },
    DecodingSchema::Variable(variable) => {
      let schema = StaticSchemaBuilder::new();
      let (new_next_segment, schema) = gen_variable(variable, schema, &next_segment);

      if let Some(n) = next_segment {
        if let Some(m) = new_next_segment {
          if Rc::ptr_eq(&m, &n) {
            Some(Rc::new(NextSegment::Schema {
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
  decodings: &Vec<Rc<DecodingSchema>>,
  decodings_lookup: &HashMap<String, Rc<DecodingSchema>>,
  next_segment: &Option<Rc<NextSegment>>,
) -> Option<Rc<NextSegment>> {
  let mut next_segment = next_segment.clone();
  let mut schema = StaticSchemaBuilder::new();

  for decoding in decodings.iter().rev() {
    next_segment = match decoding.borrow() {
      DecodingSchema::Field(_) => {
        if schema.get_number_of_variables() > 0 {
          next_segment = Some(Rc::new(NextSegment::Schema {
            schema: schema.build(),
            next_segment,
          }));
          schema = StaticSchemaBuilder::new();
        }
        get_segment_recur_single(decoding.clone(), decodings_lookup, &next_segment)
      }

      DecodingSchema::Variable(variable) => {
        (next_segment, schema) = gen_variable(variable, schema, &next_segment);
        next_segment
      }
    }
  }

  if schema.get_number_of_variables() > 0 {
    Some(Rc::new(NextSegment::Schema {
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
  next_segment: &Option<Rc<NextSegment>>,
) -> (Option<Rc<NextSegment>>, StaticSchemaBuilder) {
  let mut next_segment = next_segment.clone();
  let mut schema = schema;

  let enabled = Rc::new(gen_expression_option(&variable.enable));
  let start = Rc::new(gen_expression_option(&variable.start));
  let length = Rc::new(gen_expression_option(&variable.length));
  // if variable.length.

  let next_segment = if let Expression::Variable(_) = start.borrow() {
    if schema.get_number_of_variables() > 0 {
      next_segment = Some(Rc::new(NextSegment::Schema {
        schema: schema.build(),
        next_segment,
      }));
      schema = StaticSchemaBuilder::new();
    }

    Some(Rc::new(NextSegment::Schema {
      schema: StaticSchemaBuilder::new()
        .add_variable(get_variable(variable), false)
        .build(),
      next_segment: next_segment.clone(),
    }))
  } else if let Expression::Variable(_) = length.borrow() {
    if schema.get_number_of_variables() > 0 {
      next_segment = Some(Rc::new(NextSegment::Schema {
        schema: schema.build(),
        next_segment,
      }));
      schema = StaticSchemaBuilder::new().add_variable(get_variable(variable), true);
    } else {
      schema = schema.add_variable(get_variable(variable), true);
    }
    next_segment
  } else if let Expression::Variable(_) = enabled.borrow() {
    if schema.get_number_of_variables() > 0 {
      next_segment = Some(Rc::new(NextSegment::Schema {
        schema: schema.build(),
        next_segment,
      }));
      schema = StaticSchemaBuilder::new();
    }

    Some(Rc::new(NextSegment::If {
      expression: enabled.clone(),
      if_true_segment: Rc::new(NextSegment::Schema {
        schema: StaticSchemaBuilder::new()
          .add_variable(get_variable(variable), true)
          .build(),
        next_segment: next_segment.clone(),
      }),
      if_false_segment: next_segment.clone(),
    }))
  } else {
    schema = schema.add_variable(get_variable(variable), true);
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
