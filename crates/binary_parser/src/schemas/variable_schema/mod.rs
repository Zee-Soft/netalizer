mod group_variable;
mod state;

use std::sync::Arc;
use std::sync::RwLock;

use crate::Hooks;
use crate::traits::PreprocessedState;
use crate::traits::SchemaInitializer;
use state::VariableSchemaInstance;

use crate::Variable;
use crate::expression::Expression;
use crate::tags::Tag;
use crate::traits::Schema;
use crate::traits::State;
use crate::{number_is_zero, number_to_u64};

use anyhow::{Error, Result};
use log::{debug, trace, warn};

#[derive(Debug, Clone)]
pub struct LoopState {
  pub key: Arc<Tag>,
  pub initial: Arc<Expression>,
  pub increment: Arc<Expression>,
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
    hook: Arc<Tag>,
    aliases: Vec<Arc<Tag>>,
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
  starting_group: Arc<NextSegment>,
}

impl VariableSchemaInitializer {
  pub fn new(starting_group: Arc<NextSegment>) -> Result<VariableSchemaInitializer> {
    match starting_group.clone().as_ref() {
      NextSegment::GroupStart { .. } => Ok(VariableSchemaInitializer { starting_group }),
      _ => match starting_group.clone().as_ref() {
        NextSegment::Schema { .. } => Ok(VariableSchemaInitializer { starting_group }),
        _ => Err(Error::msg("VariableSchema must start with a group")),
      },
    }
  }
}

impl SchemaInitializer for VariableSchemaInitializer {
  fn init(&self) -> Arc<dyn Schema> {
    Arc::new(VariableSchema {
      starting_group: self.starting_group.clone(),
    })
  }
}

#[derive(Debug)]
pub struct VariableSchema {
  starting_group: Arc<NextSegment>,
}

fn process_schema(
  segment: &Arc<NextSegment>,
  state: &Arc<RwLock<VariableSchemaInstance>>,
  hooks: &Arc<crate::Hooks>,
) -> Result<()> {
  let buf_pos = state.read().unwrap().get_buffer_position();
  let next = match segment.as_ref() {
    NextSegment::If {
      expression,
      if_true_segment: if_true,
      if_false_segment: if_false,
    } => {
      let result = state
        .read()
        .unwrap()
        .solve_with_segment(expression, if_true)
        .unwrap_or_else(crate::number_zero);
      let took_true = !number_is_zero(&result);
      trace!(
        "[If] @ bit {} expression {:?} => {} (branch={})",
        buf_pos,
        expression,
        result,
        if took_true { "true" } else { "false" }
      );
      Ok(if took_true {
        Some(if_true.clone())
      } else {
        if_false.clone()
      })
    }
    NextSegment::Switch {
      cases,
      default,
      expression,
    } => {
      let result = state.read().unwrap().solve(expression);
      trace!(
        "[Switch] @ bit {} expression {:?} => {:?} (cases: {:?})",
        buf_pos,
        expression,
        result,
        cases.keys().collect::<Vec<_>>()
      );
      result
        .ok_or_else(|| Error::msg("could not identify the next section"))
        .and_then(|v| {
          let case = crate::number_to_u64(&v)
            .and_then(|integer| i64::try_from(integer).ok())
            .ok_or_else(|| Error::msg("switch expression did not resolve to an integer"))?;
          Ok(cases.get(&case).unwrap_or(default).clone())
        })
    }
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
          trace!("[Loop] init state {:?} = {}", i.key, val);
          state.write().unwrap().set_state_value(&i.key, val);
        } else {
          let val = state
            .read()
            .unwrap()
            .solve(&i.increment)
            .ok_or(Error::msg("could not Increment state"))?;
          trace!("[Loop] increment state {:?} = {}", i.key, val);
          state.write().unwrap().set_state_value(&i.key, val);
        }
        Ok(())
      })?;
      let cond_result = state.read().unwrap().solve(condition);
      trace!(
        "[Loop] @ bit {} condition {:?} => {:?}",
        buf_pos, condition, cond_result
      );
      if let Some(i) = cond_result {
        if !number_is_zero(&i) {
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
      aliases,
      variable,
      next_segment: next,
    } => {
      let current_location = state.read().unwrap().get_buffer_position();
      let length = state.read().unwrap().solve(&variable.get_length());
      let length = length
        .and_then(|value| number_to_u64(&value))
        .ok_or_else(|| Error::msg("hook variable length did not resolve to an integer"))?;

      state
        .write()
        .unwrap()
        .push_hook_instance(variable, current_location, length);

      debug!(
        "[Hook] @ bit {} looking up hook {:?}",
        current_location, hook
      );

      // Try primary tag first, then aliases
      let hook_result = hooks.get_schema(hook, &*state.read().unwrap()).or_else(|| {
        aliases.iter().find_map(|alias| {
          trace!("[Hook] trying alias {:?}", alias);
          hooks.get_schema(alias, &*state.read().unwrap())
        })
      });

      match &hook_result {
        Some(matched_hook) => {
          debug!("[Hook] {:?} => MATCHED, parsing sub-schema", hook);
          let state_ref: Arc<RwLock<dyn State>> = state.clone();
          match matched_hook.get_schema().parse(&state_ref, hooks) {
            Ok(()) => debug!("[Hook] {:?} => sub-schema parsed OK", hook),
            Err(e) => warn!("[Hook] {:?} => sub-schema parse FAILED: {}", hook, e),
          }
        }
        None => {
          debug!("[Hook] {:?} => no matching hook found", hook);
        }
      }
      trace!(
        "[Hook] {:?} variable length => {}, advancing from bit {}",
        hook, length, current_location
      );
      state
        .write()
        .unwrap()
        .set_buffer_position(current_location + length);

      Ok(next.clone())
    }
    NextSegment::Schema {
      next_segment: group,
      schema,
    } => {
      trace!("[Schema] @ bit {} parsing embedded schema", buf_pos);
      let state: Arc<RwLock<dyn State>> = state.clone();
      schema.parse(&state, hooks)?;
      Ok(group.clone())
    }
    NextSegment::GroupStart {
      group,
      next_segment: next,
    } => {
      trace!(
        "[GroupStart] @ bit {} pushing group {:?}",
        buf_pos,
        group.get_tags()
      );
      state.write().unwrap().push_group_instance(group);
      Ok(Some(next.clone()))
    }
    NextSegment::GroupEnd { next_segment: next } => {
      trace!(
        "[GroupEnd] @ bit {}",
        state.read().unwrap().get_buffer_position()
      );
      state.write().unwrap().pop_group_instance();
      Ok(next.clone())
    }
  }?;

  match next {
    Some(x) => process_schema(&x, state, hooks),
    None => Ok(()),
  }
}

impl Schema for VariableSchema {
  fn parse(&self, state: &Arc<RwLock<dyn State>>, hooks: &Arc<Hooks>) -> Result<()> {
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
