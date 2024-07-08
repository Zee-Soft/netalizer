mod group_variable;
mod state;

use std::cell::RefCell;
use std::rc::Rc;

use group_variable::GroupVariable;
use state::VariableSchemaInstance;

use super::StaticSchema;
use crate::expression::Expression;
use crate::tags::Tag;
use crate::traits::Schema;
use crate::traits::State;
use crate::Variable;

pub struct LoopState {
  key: std::sync::Arc<Tag>,
  initial: Rc<Expression>,
  increment: Rc<Expression>,
}

pub enum NextSegment {
  If {
    expression: Rc<Expression>,
    if_true: Rc<Segment>,
    if_false: Option<Rc<Segment>>,
  },
  Switch {
    expression: Rc<Expression>,
    cases: std::collections::HashMap<i64, Rc<Segment>>,
    default: Option<Rc<Segment>>,
  },
  Loop {
    condition: Rc<Expression>,
    if_continue: Rc<Segment>,
    if_break: Option<Rc<Segment>>,
    loop_states: Vec<LoopState>,
  },
  Hook {
    hook: std::sync::Arc<Tag>,
    variable: Rc<dyn Variable>,
    next: Option<Rc<Segment>>,
  },
  Segment {
    segment: Rc<Segment>,
  },
  GroupStart {
    group: Rc<GroupVariable>,
    next: Option<Rc<Segment>>,
  },
  GroupEnd {
    next: Option<Rc<Segment>>,
  },
}

pub struct Segment {
  next: Option<NextSegment>,
  schema: Option<StaticSchema>,
}

pub struct VariableSchema {
  starting_group: Rc<Segment>,
  schema_group_variable: Rc<GroupVariable>,
}

impl VariableSchema {
  pub fn new(starting_group: Rc<Segment>, schema_group_variable: Rc<GroupVariable>) -> VariableSchema {
    VariableSchema {
      starting_group,
      schema_group_variable,
    }
  }
}

fn process_schema(
  group: &Rc<Segment>,
  state: &Rc<RefCell<VariableSchemaInstance>>,
) -> Result<(), &'static str> {
  match group.schema {
    Some(ref schema) => {
      let state: Rc<RefCell<dyn State>> = state.clone();
      schema.parse(&state)?
    }
    None => (),
  }

  match &group.next {
    Some(next) => {
      let next = match next {
        NextSegment::If {
          expression,
          if_true,
          if_false,
        } => Ok(
          if state
            .borrow()
            .solve(
              expression,
              if_true.schema.as_ref().map_or(None, |s| {
                let state: Rc<RefCell<dyn State>> = state.clone();
                Some(s.get_instance(&state))
              }),
            )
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
          .borrow()
          .solve(expression, None)
          .ok_or_else(|| "could not identify the next section")
          .and_then(|v| {
            Ok(
              cases
                .get(&(v as i64))
                .or(default.as_ref())
                .map(|t| t.clone()),
            )
          }),
        NextSegment::Loop {
          condition,
          if_continue,
          if_break,
          loop_states,
        } => {
          loop_states.iter().try_for_each(|i| {
            if state.borrow().get_state_value(&i.key).is_none() {
              let val = state
                .borrow()
                .solve(&i.initial, None)
                .ok_or("could not initialize state")?;
              state.borrow_mut().set_state_value(&i.key, val);
            } else {
              let val = state
                .borrow()
                .solve(&i.increment, None)
                .ok_or("could not Increment state")?;
              state.borrow_mut().set_state_value(&i.key, val);
            }
            Ok(())
          })?;
          if let Some(i) = state.borrow().solve(&condition, None) {
            if i != 0.0 {
              Ok(Some(if_continue.clone()))
            } else {
              Ok(if_break.clone())
            }
          } else {
            Err("loop condition failed")
          }
        }
        NextSegment::Hook {
          hook,
          variable,
          next,
        } => {
          let current_location = state.borrow().get_buffer_position();

          state.borrow().get_hook(&hook).and_then(|hook| {
            let state: Rc<RefCell<dyn State>> = state.clone();
            Some(hook.get_schema().parse(&state).ok()?)
          });

          state
            .borrow()
            .solve(&variable.get_length(), None)
            .and_then(|length| {
              Some(
                state
                  .borrow_mut()
                  .set_buffer_position(current_location + length as u64),
              )
            });

          Ok(next.clone())
        }
        NextSegment::Segment { segment: group } => Ok(Some(group.clone())),
        NextSegment::GroupStart { group, next } => {
          state.borrow_mut().push_group_instance(&group);
          Ok(next.clone())
        }
        NextSegment::GroupEnd { next } => {
          state.borrow_mut().pop_group_instance();
          Ok(next.clone())
        }
      }?;

      match next {
        Some(x) => return process_schema(&x, state),
        None => return Ok(()),
      }
    }
    None => return Ok(()),
  }
}

impl Schema for VariableSchema {
  fn parse(&self, state: &Rc<RefCell<dyn State>>) -> Result<(), &'static str> {
    let state = VariableSchemaInstance::new(state, &self.schema_group_variable);
    process_schema(&self.starting_group, &state)
  }

  fn get_instance(
    &self,
    state: &Rc<RefCell<dyn State>>,
  ) -> Rc<RefCell<dyn crate::traits::SchemaInstance>> {
    VariableSchemaInstance::new(state, &self.schema_group_variable)
  }
}
