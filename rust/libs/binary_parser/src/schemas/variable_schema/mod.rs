mod group_variable;
mod state;

use std::sync::Arc;
use std::sync::RwLock;

use state::VariableSchemaInstance;

use super::StaticSchema;
use crate::expression::Expression;
use crate::tags::Tag;
use crate::traits::Schema;
use crate::traits::State;
use crate::Variable;

use anyhow::{Error, Result};

#[derive(Debug)]
pub struct LoopState {
  key: std::sync::Arc<Tag>,
  initial: Arc<Expression>,
  increment: Arc<Expression>,
}

#[derive(Debug)]
pub enum NextSegment {
  If {
    expression: Arc<Expression>,
    if_true_segment: Arc<NextSegment>,
    if_false_segment: Option<Arc<NextSegment>>,
  },
  Switch {
    expression: Arc<Expression>,
    cases: std::collections::HashMap<i64, Option<Arc<NextSegment>>>,
    default: Option<Arc<NextSegment>>,
  },
  Loop {
    condition: Arc<Expression>,
    if_continue_segment: Arc<NextSegment>,
    if_break_segment: Option<Arc<NextSegment>>,
    loop_states: Vec<LoopState>,
  },
  Hook {
    hook: std::sync::Arc<Tag>,
    variable: Arc<dyn Variable>,
    next_segment: Option<Arc<NextSegment>>,
  },
  Schema {
    schema: StaticSchema,
    next_segment: Option<Arc<NextSegment>>,
  },
  GroupStart {
    group: Arc<dyn Variable>,
    next_segment: Arc<NextSegment>,
  },
  GroupEnd {
    next_segment: Option<Arc<NextSegment>>,
  },
}

#[derive(Debug)]
pub struct VariableSchema {
  starting_group: Arc<NextSegment>,
  schema_group_variable: Arc<dyn Variable>,
}

impl VariableSchema {
  pub fn new(starting_group: Arc<NextSegment>) -> Result<VariableSchema> {
    if let NextSegment::GroupStart { group, .. } = starting_group.clone().as_ref() {
      Ok(VariableSchema {
        starting_group,
        schema_group_variable: group.clone(),
      })
    } else if let NextSegment::Schema { schema, .. } = starting_group.clone().as_ref() {
      Ok(VariableSchema {
        starting_group,
        schema_group_variable: schema
          .get_variables()
          .last()
          .ok_or(Error::msg("No variables"))?
          .clone(),
      })
    } else {
      Err(Error::msg("VariableSchema must start with a group"))
    }
  }
}

fn process_schema(
  segment: &Arc<NextSegment>,
  state: &Arc<RwLock<VariableSchemaInstance>>,
) -> Result<()> {
  let next = match segment.as_ref() {
    NextSegment::If {
      expression,
      if_true_segment: if_true,
      if_false_segment: if_false,
    } => Ok(
      if state
        .read()
        .unwrap()
        .solve_with_segment(expression, if_true)
        .unwrap_or(0.0)
        != 0.0
      {
        Some(if_true.clone())
      } else {
        if_false.clone()
      },
    ),
    NextSegment::Switch {
      cases,
      default,
      expression,
    } => state
      .read()
      .unwrap()
      .solve(expression)
      .ok_or_else(|| Error::msg("could not identify the next section"))
      .and_then(|v| Ok(cases.get(&(v as i64)).unwrap_or(default).clone())),
    NextSegment::Loop {
      condition,
      if_continue_segment: if_continue,
      if_break_segment: if_break,
      loop_states,
    } => {
      loop_states.iter().try_for_each(|i| -> Result<()> {
        if state.read().unwrap().get_state_value(&i.key).is_none() {
          let val = state
            .read()
            .unwrap()
            .solve(&i.initial)
            .ok_or(Error::msg("could not initialize state"))?;
          state.write().unwrap().set_state_value(&i.key, val);
        } else {
          let val = state
            .read()
            .unwrap()
            .solve(&i.increment)
            .ok_or(Error::msg("could not Increment state"))?;
          state.write().unwrap().set_state_value(&i.key, val);
        }
        Ok(())
      })?;
      if let Some(i) = state.read().unwrap().solve(&condition) {
        if i != 0.0 {
          Ok(Some(if_continue.clone()))
        } else {
          Ok(if_break.clone())
        }
      } else {
        Err(Error::msg("loop condition failed"))
      }
    }
    NextSegment::Hook {
      hook,
      variable,
      next_segment: next,
    } => {
      let current_location = state.read().unwrap().get_buffer_position();

      state.read().unwrap().get_hook(&hook).and_then(|hook| {
        let state: Arc<RwLock<dyn State>> = state.clone();
        Some(hook.get_schema().parse(&state).ok()?)
      });

      state
        .read()
        .unwrap()
        .solve(&variable.get_length())
        .and_then(|length| {
          Some(
            state
              .write()
              .unwrap()
              .set_buffer_position(current_location + length as u64),
          )
        });

      Ok(next.clone())
    }
    NextSegment::Schema {
      next_segment: group,
      schema,
    } => {
      let state: Arc<RwLock<dyn State>> = state.clone();
      schema.parse(&state)?;
      Ok(group.clone())
    }
    NextSegment::GroupStart {
      group,
      next_segment: next,
    } => {
      state.write().unwrap().push_group_instance(&group);
      Ok(Some(next.clone()))
    }
    NextSegment::GroupEnd { next_segment: next } => {
      state.write().unwrap().pop_group_instance();
      Ok(next.clone())
    }
  }?;

  match next {
    Some(x) => return process_schema(&x, state),
    None => return Ok(()),
  }
}

impl Schema for VariableSchema {
  fn parse(&self, state: &Arc<RwLock<dyn State>>) -> Result<()> {
    let state = VariableSchemaInstance::new(state, &self.schema_group_variable);
    process_schema(&self.starting_group, &state)
  }

  fn get_instance(
    &self,
    state: &Arc<RwLock<dyn State>>,
  ) -> Arc<RwLock<dyn crate::traits::SchemaInstance>> {
    VariableSchemaInstance::new(state, &self.schema_group_variable)
  }
}
