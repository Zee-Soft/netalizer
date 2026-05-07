#![allow(clippy::arc_with_non_send_sync)]

//! Schema generation — converts `DecodingSchema` tree into `NextSegment` chain.
//!
//! This is the main transformation engine. It operates in two phases:
//!
//! 1. **Build phase**: Walk the DecodingSchema tree (recursively, in reverse order for
//!    linked-list construction) and produce a mutable `BuildNextSegment` tree.
//! 2. **Freeze phase**: Convert the mutable tree into immutable `NextSegment` nodes
//!    via `build_segment_to_next_segment()`.
//!
//! Adjacent simple variables are batched into a single `Schema` node for efficiency.
//! Dynamic variables (runtime-dependent start/length/enable) force schema breaks.

mod segment_builder;

use std::{
  collections::HashMap,
  sync::{Arc, RwLock},
};

use crate::{
  expression_parser::{gen_expression, gen_expression_option},
  serde_decoding::{DecodingSchema, ExpressionValue, Field, Group, Loop, Variable},
  variable_selector::{
    get_full_path_tag, get_full_path_tag_from_name, get_full_path_tag_from_name_as_string,
    get_variable,
  },
  variables::RawEditableVariable,
};
use binary_parser::{
  DerivedMessageSchema, Endianess, Expression, LoopState, LuaFieldDefinition, LuaSchema,
  NextSegment, Number, OperatorType,
  SignalFormat, Tag, Token, VariableType, number_one, number_zero,
};
use segment_builder::{
  BuildNextSegment, SchemaVar, build_segment_to_next_segment, get_length_of_schema,
};

/// Entry point: convert a DecodingSchema into an immutable NextSegment chain.
/// Returns None if the schema is empty or produces no segments.
pub fn gen_schema_from_protocol(
  decoding: &Arc<DecodingSchema>,
  states: &HashMap<String, u64>,
) -> Option<Arc<NextSegment>> {
  get_segment_recur_single(decoding.clone(), &None, states, "")
    .map(|next_segment| build_segment_to_next_segment(&next_segment))
}

/// Processes a single DecodingSchema node into a BuildNextSegment.
/// Dispatches by type: Group, ElseIf, Hook, Switch, or Variable.
/// `next_segment` is what comes AFTER this node in the chain (linked-list style).
pub fn get_segment_recur_single(
  decoding: Arc<DecodingSchema>,
  next_segment: &Option<Arc<RwLock<BuildNextSegment>>>,
  states: &HashMap<String, u64>,
  tag_path: &str,
) -> Option<Arc<RwLock<BuildNextSegment>>> {
  match decoding.as_ref() {
    DecodingSchema::Field(field) => match field {
      Field::Group(group) => {
        if let Some(recursion) = &group.recursion {
          // Group has a loop: create a Loop node whose body points back to itself.
          // The temp placeholder is replaced after the group's fields are processed.
          let temp_if_continue_segment = Arc::new(RwLock::new(BuildNextSegment::Schema {
            schema: vec![],
            next_segment: next_segment.clone(),
          }));
          let loops = Arc::new(RwLock::new(match recursion {
            Loop::DoWhile { expression } => BuildNextSegment::Loop {
              condition: Arc::new(gen_expression(expression, states, tag_path).or(
                &Expression::new(vec![
                  Token::Variable {
                    tag: get_full_path_tag("_do_while_count", tag_path),
                    var_type: VariableType::Value,
                  },
                  Token::Operator(OperatorType::LessThen),
                  Token::Constant(number_one()),
                ]),
              )),
              // add a temp schema to the if_continue_segment
              if_continue_segment: temp_if_continue_segment,
              if_break_segment: next_segment.clone(),
              loop_states: vec![LoopState {
                key: get_full_path_tag("_do_while_count", tag_path),
                initial: Arc::new(Expression::Constant(number_zero())),
                increment: Arc::new(Expression::Constant(number_one())),
              }],
            },
            Loop::For {
              expression,
              states: loop_states,
            } => BuildNextSegment::Loop {
              condition: Arc::new(gen_expression(expression, states, tag_path)),
              if_continue_segment: temp_if_continue_segment,
              if_break_segment: next_segment.clone(),
              loop_states: loop_states
                .iter()
                .map(|state| LoopState {
                  key: get_full_path_tag(&state.key, tag_path),
                  initial: Arc::new(gen_expression(&state.initial, states, tag_path)),
                  increment: Arc::new(gen_expression(&state.increment, states, tag_path)),
                })
                .collect(),
            },
            Loop::While { expression } => BuildNextSegment::Loop {
              condition: Arc::new(gen_expression(expression, states, tag_path)),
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
                gen_expression(expression, states, tag_path).get_tokens(),
              ])),
              if_continue_segment: temp_if_continue_segment,
              if_break_segment: next_segment.clone(),
              loop_states: vec![LoopState {
                key: get_full_path_tag("_count", tag_path),
                initial: Arc::new(Expression::Constant(number_zero())),
                increment: Arc::new(Expression::Constant(number_one())),
              }],
            },
          }));

          // Wire the loop body: replace the temp placeholder with the actual group fields.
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
      Field::DerivedMessage(derived_message) => {
        let tag = get_full_path_tag_from_name_as_string(
          &derived_message.tag,
          &derived_message.name,
          tag_path,
        );

        Some(Arc::new(RwLock::new(BuildNextSegment::CustomSchema {
          schema: Arc::new(DerivedMessageSchema::new(
            derived_message.lua.clone(),
            Tag::get_tag(&tag),
            Tag::get_tag(&format!("{}.main", tag)),
          )),
          next_segment: next_segment.clone(),
        })))
      }
      Field::ElseIf(else_if) => {
        // Build if/else-if chain in reverse so the last condition is the innermost.
        // Each iteration wraps the previous result as the false branch.
        else_if
          .expressions
          .iter()
          .rev()
          .fold(next_segment.clone(), |acc, ex| {
            let decoding =
              get_segment_recur_single(ex.decoding.clone(), next_segment, states, tag_path);

            match decoding {
              Some(true_next_segment) => Some(Arc::new(RwLock::new(BuildNextSegment::If {
                expression: Arc::new(gen_expression(&ex.expression, states, tag_path)),
                if_true_segment: true_next_segment,
                if_false_segment: next_segment.clone(),
              }))),
              None => acc.clone(),
            }
          })
      }
      Field::Hook(hook) => {
        let tag = get_full_path_tag_from_name_as_string(&hook.tag, &hook.name, tag_path);
        let aliases: Vec<Arc<Tag>> = hook
          .aliases
          .as_ref()
          .map_or(vec![], |x| x.iter().map(|x| Tag::get_tag(x)).collect());

        Some(Arc::new(RwLock::new(BuildNextSegment::Hook {
          hook: get_full_path_tag_from_name(&hook.tag, &hook.name, tag_path),
          aliases: aliases.clone(),
          variable: Arc::new(RawEditableVariable::new(
            Arc::new(aliases.clone()),
            Tag::get_tag(tag.as_str()),
            Endianess::BigEndian,
            Arc::new(Expression::Constant(number_zero())),
            Arc::new(gen_expression_option(&hook.length, states, &tag)),
            None,
          )),
          next_segment: next_segment.clone(),
        })))
      }
      Field::Lua(lua) => {
        let tag = get_full_path_tag_from_name_as_string(&lua.tag, &lua.name, tag_path);
        let fields = collect_lua_field_definitions(&lua.fields, states, &tag, "");

        Some(Arc::new(RwLock::new(BuildNextSegment::CustomSchema {
          schema: Arc::new(LuaSchema::new(lua.lua.clone(), fields)),
          next_segment: next_segment.clone(),
        })))
      }
      Field::Switch(switch) => {
        let mut cases: std::collections::HashMap<i64, Option<Arc<RwLock<BuildNextSegment>>>> =
          std::collections::HashMap::new();

        switch.cases.iter().for_each(|(key, val)| {
          cases.insert(
            *key,
            get_segment_recur_single(val.clone(), next_segment, states, tag_path),
          );
        });
        Some(Arc::new(RwLock::new(BuildNextSegment::Switch {
          expression: Arc::new(gen_expression(&switch.expression, states, tag_path)),
          cases,
          default: next_segment.clone(),
        })))
      }
    },
    DecodingSchema::Variable(variable) => {
      let schema = Vec::new();
      let (new_next_segment, schema) =
        gen_variable(variable, schema, next_segment, states, tag_path);

      if let Some(n) = next_segment {
        if let Some(m) = new_next_segment {
          if Arc::ptr_eq(&m, n) {
            Some(Arc::new(RwLock::new(BuildNextSegment::Schema {
              schema,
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

fn collect_lua_field_definitions(
  decodings: &[Arc<DecodingSchema>],
  states: &HashMap<String, u64>,
  absolute_tag_path: &str,
  relative_tag_path: &str,
) -> Vec<LuaFieldDefinition> {
  let mut fields = Vec::new();

  for decoding in decodings {
    match decoding.as_ref() {
      DecodingSchema::Variable(variable) => {
        let relative_tag = get_full_path_tag_from_name_as_string(
          &variable.tag,
          &variable.name,
          relative_tag_path,
        );
        let variable = get_variable(variable, states, absolute_tag_path)
          .as_arc_variable(Expression::Constant(number_zero()));
        fields.push(LuaFieldDefinition::new(relative_tag, variable));
      }
      DecodingSchema::Field(Field::Group(group)) => {
        let next_absolute = get_full_path_tag_from_name_as_string(
          &group.tag,
          &group.name,
          absolute_tag_path,
        );
        let next_relative = get_full_path_tag_from_name_as_string(
          &group.tag,
          &group.name,
          relative_tag_path,
        );
        fields.extend(collect_lua_field_definitions(
          &group.fields,
          states,
          &next_absolute,
          &next_relative,
        ));
      }
      _ => {}
    }
  }

  fields
}

/// Processes a list of fields in **reverse order** to build a linked list from tail to head.
/// Adjacent Variables are batched into a single Schema node for efficiency;
/// when a Field (group/hook/switch/else_if) is encountered, the accumulated schema
/// is flushed into its own Schema node first.
pub fn get_segment_recur_multi(
  decodings: &[Arc<DecodingSchema>],
  next_segment: &Option<Arc<RwLock<BuildNextSegment>>>,
  states: &HashMap<String, u64>,
  tag_path: &str,
) -> Option<Arc<RwLock<BuildNextSegment>>> {
  let mut next_segment = next_segment.clone();
  let mut schema = Vec::new();

  for decoding in decodings.iter().rev() {
    next_segment = match decoding.as_ref() {
      DecodingSchema::Field(_) => {
        if !schema.is_empty() {
          next_segment = Some(Arc::new(RwLock::new(BuildNextSegment::Schema {
            schema,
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

  if !schema.is_empty() {
    Some(Arc::new(RwLock::new(BuildNextSegment::Schema {
      schema,
      next_segment,
    })))
  } else {
    next_segment
  }
}

/// Creates a RawEditableVariable for a Group container.
/// The group variable itself doesn't read data — it acts as a scope marker
/// with a tag, aliases, and a length equal to the sum of its children.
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
    Tag::get_tag(tag),
    Endianess::BigEndian,
    Arc::new(gen_expression(
      group.start.as_ref().unwrap_or(&ExpressionValue::Integer(0)),
      states,
      tag,
    )),
    Arc::new(Expression::Constant(length.clone())),
    group
      .format
      .as_deref()
      .and_then(|value| value.parse::<SignalFormat>().ok()),
  ))
}

/// Generates the segment chain for a Group field.
/// Creates GroupStart → [children] → GroupEnd structure.
/// Optimization: if all children fit in a single static schema, the group variable
/// is appended directly without the GroupStart/GroupEnd wrapper.
fn gen_group(
  group: &Group,
  next_segment: &Option<Arc<RwLock<BuildNextSegment>>>,
  states: &HashMap<String, u64>,
  tag_path: &str,
) -> Option<Arc<RwLock<BuildNextSegment>>> {
  // create a group end segment to be used as the end of the group
  let end_group_rc = Arc::new(RwLock::new(BuildNextSegment::GroupEnd {
    next_segment: next_segment.clone(),
  }));

  let tag = get_full_path_tag_from_name_as_string(&group.tag, &group.name, tag_path);

  // Recursively process child fields, with the GroupEnd as their "next" segment.
  let group_field_segments = get_segment_recur_multi(
    group.fields.as_ref(),
    &Some(end_group_rc.clone()),
    states,
    &tag,
  )
  .unwrap_or(end_group_rc.clone());

  if Arc::ptr_eq(&group_field_segments, &end_group_rc) {
    // if the group has no fields then we can simply return the next segment
    return Some(Arc::new(RwLock::new(BuildNextSegment::Schema {
      schema: vec![SchemaVar::new(
        get_group_variable(group, &tag, tag_path, states, &number_zero()),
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
        schema,
        next_segment: next_segment.clone(),
      })));
    }
  }

  let start_group = Arc::new(RwLock::new(BuildNextSegment::GroupStart {
    group: get_group_variable(group, &tag, tag_path, states, &number_zero()),
    next_segment: group_field_segments,
  }));
  Some(start_group)
}

/// Decides how to represent a Variable in the segment chain based on what's dynamic.
///
/// Decision tree:
/// - **Dynamic start** (expression references other variables): flush schema, insert breakpoint
/// - **Dynamic length**: keep in schema but mark `change_buffer_position=true`
/// - **Dynamic enable**: wrap in an If node with the enable expression
/// - **All constant**: add to schema batch; overlay if has explicit `start`
fn gen_variable(
  variable: &Variable,
  schema: Vec<SchemaVar>,
  next_segment: &Option<Arc<RwLock<BuildNextSegment>>>,
  states: &HashMap<String, u64>,
  tag_path: &str,
) -> (Option<Arc<RwLock<BuildNextSegment>>>, Vec<SchemaVar>) {
  let mut next_segment = next_segment.clone();
  let mut schema = schema;

  let tag = get_full_path_tag_from_name_as_string(&variable.tag, &variable.name, tag_path);
  let enabled = Arc::new(gen_expression_option(&variable.enable, states, &tag));
  let start = Arc::new(gen_expression_option(&variable.start, states, &tag));
  let length = Arc::new(gen_expression_option(&variable.length, states, &tag));

  // Dynamic start: position depends on runtime value → can't batch with other statics.
  // Flush any accumulated schema vars, then create a standalone Schema node.
  let next_segment = if let Expression::Variable(_) = start.as_ref() {
    if !schema.is_empty() {
      next_segment = Some(Arc::new(RwLock::new(BuildNextSegment::Schema {
        schema,
        next_segment,
      })));
      schema = Vec::new();
    }

    Some(Arc::new(RwLock::new(BuildNextSegment::Schema {
      schema: vec![SchemaVar::new(
        get_variable(variable, states, tag_path),
        false,
      )],
      next_segment: next_segment.clone(),
    })))
  } else if let Expression::Variable(_) = length.as_ref() {
    // Dynamic length: position is known at compile time but length is runtime.
    // Keep in the schema batch but mark change_buffer_position=true so the
    // offset accumulator uses the runtime length.
    if !schema.is_empty() {
      next_segment = Some(Arc::new(RwLock::new(BuildNextSegment::Schema {
        schema,
        next_segment,
      })));
      schema = vec![SchemaVar::new(
        get_variable(variable, states, tag_path),
        true,
      )];
    } else {
      schema.push(SchemaVar::new(
        get_variable(variable, states, tag_path),
        true,
      ));
    }
    next_segment
  } else if let Expression::Variable(_) = enabled.as_ref() {
    // Dynamic enable: wrap in an If node. The variable is only parsed when
    // the enable expression evaluates to truthy at runtime.
    if !schema.is_empty() {
      next_segment = Some(Arc::new(RwLock::new(BuildNextSegment::Schema {
        schema,
        next_segment,
      })));
      schema = Vec::new();
    }

    Some(Arc::new(RwLock::new(BuildNextSegment::If {
      expression: enabled.clone(),
      if_true_segment: Arc::new(RwLock::new(BuildNextSegment::Schema {
        schema: vec![SchemaVar::new(
          get_variable(variable, states, tag_path),
          true,
        )],
        next_segment: next_segment.clone(),
      })),
      if_false_segment: next_segment.clone(),
    })))
  } else {
    // Fully static: all expressions are constants. Add to the schema batch.
    // Fields with explicit `start` are overlays (don't advance the buffer position).
    let has_explicit_start = variable.start.is_some();
    schema.push(SchemaVar::new(
      get_variable(variable, states, tag_path),
      !has_explicit_start,
    ));
    next_segment
  };

  (next_segment, schema)
}
