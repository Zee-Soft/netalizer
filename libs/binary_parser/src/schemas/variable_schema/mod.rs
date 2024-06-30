mod group_variable;
mod state;

use super::StaticSchema;
use crate::expression::Expression;
use crate::tags::Tag;
use crate::traits::Schema;
use crate::traits::SchemaInstance;
use crate::traits::State;
use crate::Variable;
use crate::VariableInstance;

pub struct LoopState {
  key: std::sync::Arc<Tag>,
  initial: std::rc::Rc<Expression>,
  increment: std::rc::Rc<Expression>,
}

pub enum NextSegment {
  If {
    expression: std::rc::Rc<Expression>,
    if_true: std::rc::Rc<Segment>,
    if_false: Option<std::rc::Rc<Segment>>,
  },
  Switch {
    expression: std::rc::Rc<Expression>,
    cases: std::collections::HashMap<i64, std::rc::Rc<Segment>>,
    default: Option<std::rc::Rc<Segment>>,
  },
  Loop {
    condition: std::rc::Rc<Expression>,
    if_continue: std::rc::Rc<Segment>,
    if_break: Option<std::rc::Rc<Segment>>,
    loop_states: Vec<LoopState>,
  },
  Hook {
    hook: std::sync::Arc<Tag>,
    variable: std::rc::Rc<dyn Variable>,
    next: Option<std::rc::Rc<Segment>>,
  },
  Segment {
    segment: std::rc::Rc<Segment>,
  },
  GroupStart {
    group: std::rc::Rc<Segment>,
    next: Option<std::rc::Rc<Segment>>,
  },
  GroupEnd {
    next: Option<std::rc::Rc<Segment>>,
  },
}

pub struct Segment {
  next: Option<NextSegment>,
  schema: Option<StaticSchema>,
}

pub struct VariableSchema {
  starting_group: std::rc::Rc<Segment>,
}


impl VariableSchema {
  pub fn new(starting_group: std::rc::Rc<Segment>) -> VariableSchema {
    VariableSchema { starting_group }
  }
}

fn process_schema(
  group: &std::rc::Rc<Segment>,
  state: &std::rc::Rc<std::cell::RefCell<dyn State>>,
) -> Result<(), &'static str> {
  match group.schema {
    Some(ref schema) => schema.parse(state.clone())?,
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
              if_true
                .schema
                .as_ref()
                .map_or(None, |s| Some(s.get_instance(state.clone()))),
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

          state
            .borrow()
            .get_hook(&hook)
            .and_then(|hook| Some(hook.get_schema().parse(state.clone()).ok()?));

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
        NextSegment::GroupStart { group, next } => Ok(next.clone()),
        NextSegment::GroupEnd { next } => Ok(next.clone()),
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
  fn parse(&self, state: std::rc::Rc<std::cell::RefCell<dyn State>>) -> Result<(), &'static str> {
    process_schema(&self.starting_group, &state)
  }

  fn get_instance(
    &self,
    state: std::rc::Rc<std::cell::RefCell<dyn State>>,
  ) -> std::rc::Rc<dyn crate::traits::SchemaInstance> {
    std::rc::Rc::new(VariableInstance::new(
      state.borrow().get_buffer_position(),
    ))
  }
}