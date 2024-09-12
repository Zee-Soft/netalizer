mod group_variable;
mod state;

use std::rc::Rc;
use std::sync::Arc;
use std::sync::RwLock;

use crate::hooks;
use crate::traits::PreprocessedState;
use crate::traits::SchemaInitializer;
use crate::Hooks;
use state::VariableSchemaInstance;

use super::StaticSchema;
use crate::expression::Expression;
use crate::tags::Tag;
use crate::traits::Schema;
use crate::traits::State;
use crate::Variable;

use anyhow::{Error, Result};

#[derive(Debug, Clone)]
pub struct LoopState {
  pub key: Arc<Tag>,
  pub initial: Rc<Expression>,
  pub increment: Rc<Expression>,
}

#[derive(Debug)]
pub enum NextSegment {
  If {
    expression: Rc<Expression>,
    if_true_segment: Rc<NextSegment>,
    if_false_segment: Option<Rc<NextSegment>>,
  },
  Switch {
    expression: Rc<Expression>,
    cases: std::collections::HashMap<i64, Option<Rc<NextSegment>>>,
    default: Option<Rc<NextSegment>>,
  },
  Loop {
    condition: Rc<Expression>,
    if_continue_segment: Rc<NextSegment>,
    if_break_segment: Option<Rc<NextSegment>>,
    loop_states: Vec<LoopState>,
  },
  Hook {
    hook: Arc<Tag>,
    variable: Arc<dyn Variable>,
    next_segment: Option<Arc<NextSegment>>,
  },
  Schema {
    schema: Arc<dyn Schema>,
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

pub struct VariableSchemaInitializer {
  starting_group: Rc<NextSegment>,
}

impl VariableSchemaInitializer {
  pub fn new(starting_group: Arc<NextSegment>) -> Result<VariableSchemaInitializer> {
    if let NextSegment::GroupStart { .. } = starting_group.clone().as_ref() {
      Ok(VariableSchemaInitializer { starting_group })
    } else if let NextSegment::Schema { .. } = starting_group.clone().as_ref() {
      Ok(VariableSchemaInitializer { starting_group })
    } else {
      Err(Error::msg("VariableSchema must start with a group"))
    }
  }
}

impl SchemaInitializer for VariableSchemaInitializer {
  fn init(&self) -> Rc<dyn Schema> {
    Rc::new(VariableSchema {
      starting_group: self.starting_group.clone(),
    })
  }
}

#[derive(Debug)]
pub struct VariableSchema {
  starting_group: Rc<NextSegment>,
}

fn process_schema(
  segment: &Arc<NextSegment>,
  state: &Arc<RwLock<VariableSchemaInstance>>,
  hooks: &Arc<RwLock<crate::Hooks>>,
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

      hooks
        .read()
        .unwrap()
        .get_schema(hook, &*state.read().unwrap())
        .and_then(|hook| {
          let state: Arc<RwLock<dyn State>> = state.clone();
          Some(hook.get_schema().parse(&state, hooks).ok()?)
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
      schema.parse(&state, hooks)?;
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
    Some(x) => return process_schema(&x, state, hooks),
    None => return Ok(()),
  }
}

impl Schema for VariableSchema {
  fn parse(&self, state: &Arc<RwLock<dyn State>>, hooks: &Arc<RwLock<Hooks>>) -> Result<()> {
    let state = VariableSchemaInstance::new(state);
    process_schema(&self.starting_group, &state, hooks)
  }

  fn get_instance(
    &self,
    state: &Arc<RwLock<dyn State>>,
  ) -> Arc<RwLock<dyn crate::traits::SchemaInstance>> {
    VariableSchemaInstance::new(state)
  }
}
