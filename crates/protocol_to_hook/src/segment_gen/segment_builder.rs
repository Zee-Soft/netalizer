use std::sync::{Arc, RwLock};

use crate::traits::EditableVariable;
use binary_parser::{
  Expression, LoopState, NextSegment, Number, SchemaInitializer, StaticSchemaBuilder, Tag,
};

#[derive(Clone)]
pub struct SchemaVar {
  variable: Arc<dyn EditableVariable>,
  change_buffer_position: bool,
}

impl SchemaVar {
  pub fn new(variable: Arc<dyn EditableVariable>, change_buffer_position: bool) -> SchemaVar {
    SchemaVar {
      variable,
      change_buffer_position,
    }
  }
}

pub type SchemaVarList = Vec<SchemaVar>;

pub fn get_length_of_schema(vars: &SchemaVarList) -> Expression {
  vars.iter().fold(Expression::Constant(0.0), |acc, a| {
    if a.change_buffer_position == true {
      acc.add(a.variable.get_length().as_ref())
    } else {
      acc
    }
  })
}

#[derive(Clone)]
pub enum BuildNextSegment {
  If {
    expression: Arc<Expression>,
    if_true_segment: Arc<RwLock<BuildNextSegment>>,
    if_false_segment: Option<Arc<RwLock<BuildNextSegment>>>,
  },
  Switch {
    expression: Arc<Expression>,
    cases: std::collections::HashMap<i64, Option<Arc<RwLock<BuildNextSegment>>>>,
    default: Option<Arc<RwLock<BuildNextSegment>>>,
  },
  Loop {
    condition: Arc<Expression>,
    if_continue_segment: Arc<RwLock<BuildNextSegment>>,
    if_break_segment: Option<Arc<RwLock<BuildNextSegment>>>,
    loop_states: Vec<LoopState>,
  },
  Hook {
    hook: std::sync::Arc<Tag>,
    aliases: Vec<std::sync::Arc<Tag>>,
    variable: Arc<dyn EditableVariable>,
    next_segment: Option<Arc<RwLock<BuildNextSegment>>>,
  },
  Schema {
    schema: Vec<SchemaVar>,
    next_segment: Option<Arc<RwLock<BuildNextSegment>>>,
  },
  GroupStart {
    group: Arc<dyn EditableVariable>,
    next_segment: Arc<RwLock<BuildNextSegment>>,
  },
  GroupEnd {
    next_segment: Option<Arc<RwLock<BuildNextSegment>>>,
  },
}

pub fn build_segment_to_next_segment(schema: &Arc<RwLock<BuildNextSegment>>) -> Arc<NextSegment> {
  Arc::new(match &*schema.read().unwrap() {
    BuildNextSegment::If {
      expression,
      if_true_segment,
      if_false_segment,
    } => NextSegment::If {
      expression: expression.clone(),
      if_true_segment: build_segment_to_next_segment(if_true_segment),
      if_false_segment: if_false_segment
        .as_ref()
        .map(|if_false_segment| build_segment_to_next_segment(&if_false_segment)),
    },
    BuildNextSegment::Hook {
      hook,
      aliases,
      variable,
      next_segment,
    } => NextSegment::Hook {
      hook: hook.clone(),
      aliases: aliases.clone(),
      variable: variable.clone().as_arc_variable(Expression::Constant(0.0)),
      next_segment: next_segment
        .as_ref()
        .map(|f| build_segment_to_next_segment(&f.clone())),
    },
    BuildNextSegment::Switch {
      expression,
      cases,
      default,
    } => NextSegment::Switch {
      expression: expression.clone(),
      cases: cases
        .iter()
        .map(|(key, value)| {
          (
            *key,
            value
              .as_ref()
              .map(|f| build_segment_to_next_segment(&f.clone())),
          )
        })
        .collect(),
      default: default
        .as_ref()
        .map(|f| build_segment_to_next_segment(&f.clone())),
    },
    BuildNextSegment::Loop {
      condition,
      if_continue_segment,
      if_break_segment,
      loop_states,
    } => NextSegment::Loop {
      condition: condition.clone(),
      if_continue_segment: build_segment_to_next_segment(&if_continue_segment),
      if_break_segment: if_break_segment
        .as_ref()
        .map(|f| build_segment_to_next_segment(&f.clone())),
      loop_states: loop_states.iter().map(|f| f.clone()).collect(),
    },
    BuildNextSegment::GroupStart {
      group,
      next_segment,
    } => NextSegment::GroupStart {
      group: group.clone().as_arc_variable(Expression::Constant(0.0)),
      next_segment: build_segment_to_next_segment(next_segment),
    },
    BuildNextSegment::GroupEnd { next_segment } => NextSegment::GroupEnd {
      next_segment: next_segment
        .clone()
        .map(|f| build_segment_to_next_segment(&f.clone())),
    },
    BuildNextSegment::Schema {
      schema,
      next_segment,
    } => NextSegment::Schema {
      schema: schema
        .iter()
        .rev()
        .fold((StaticSchemaBuilder::new(), 0), |b, f| {
          (
            b.0.add_variable(
              f.variable
                .clone()
                .as_arc_variable(if f.change_buffer_position {
                  Expression::Constant(b.1 as Number)
                } else {
                  Expression::Constant(0.0)
                }),
              f.change_buffer_position,
            ),
            b.1
              + if f.change_buffer_position == true {
                if let Expression::Constant(x) = f.variable.get_length().as_ref() {
                  x.clone() as u64
                } else {
                  0
                }
              } else {
                0
              },
          )
        })
        .0
        .build()
        .init(),
      next_segment: next_segment
        .as_ref()
        .map(|f| build_segment_to_next_segment(&f.clone())),
    },
  })
}
