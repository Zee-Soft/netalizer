mod group_variable;
mod state;

use std::cell::RefCell;
use std::rc::Rc;

pub use group_variable::GroupVariable;
use state::VariableSchemaInstance;

use super::StaticSchema;
use crate::expression::Expression;
use crate::tags::Tag;
use crate::traits::Schema;
use crate::traits::State;
use crate::Variable;

#[derive(Debug)]
pub struct LoopState {
  key: std::sync::Arc<Tag>,
  initial: Rc<Expression>,
  increment: Rc<Expression>,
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
    hook: std::sync::Arc<Tag>,
    variable: Rc<dyn Variable>,
    next_segment: Option<Rc<NextSegment>>,
  },
  Schema {
    schema: StaticSchema,
    next_segment: Option<Rc<NextSegment>>,
  },
  GroupStart {
    group: Rc<GroupVariable>,
    next_segment: Rc<NextSegment>,
  },
  GroupEnd {
    next_segment: Option<Rc<NextSegment>>,
  },
}

#[derive(Debug)]
pub struct VariableSchema {
  starting_group: Rc<NextSegment>,
  schema_group_variable: Rc<GroupVariable>,
}

impl VariableSchema {
  pub fn new(
    starting_group: Rc<NextSegment>,
  ) -> Result<VariableSchema, Box<dyn std::error::Error>> {
    if let NextSegment::GroupStart { group, .. } = starting_group.clone().as_ref() {
      Ok(VariableSchema {
        starting_group,
        schema_group_variable: group.clone(),
      })
    } else {
      Err(Box::<dyn std::error::Error>::from(
        "VariableSchema must start with a group",
      ))
    }
  }
}

fn process_schema(
  segment: &Rc<NextSegment>,
  state: &Rc<RefCell<VariableSchemaInstance>>,
) -> Result<(), &'static str> {
  let next = match segment.as_ref() {
    NextSegment::If {
      expression,
      if_true_segment: if_true,
      if_false_segment: if_false,
    } => Ok(
      if state
        .borrow()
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
      .borrow()
      .solve(expression)
      .ok_or_else(|| "could not identify the next section")
      .and_then(|v| Ok(cases.get(&(v as i64)).unwrap_or(default).clone())),
    NextSegment::Loop {
      condition,
      if_continue_segment: if_continue,
      if_break_segment: if_break,
      loop_states,
    } => {
      loop_states.iter().try_for_each(|i| {
        if state.borrow().get_state_value(&i.key).is_none() {
          let val = state
            .borrow()
            .solve(&i.initial)
            .ok_or("could not initialize state")?;
          state.borrow_mut().set_state_value(&i.key, val);
        } else {
          let val = state
            .borrow()
            .solve(&i.increment)
            .ok_or("could not Increment state")?;
          state.borrow_mut().set_state_value(&i.key, val);
        }
        Ok(())
      })?;
      if let Some(i) = state.borrow().solve(&condition) {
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
      next_segment: next,
    } => {
      let current_location = state.borrow().get_buffer_position();

      state.borrow().get_hook(&hook).and_then(|hook| {
        let state: Rc<RefCell<dyn State>> = state.clone();
        Some(hook.get_schema().parse(&state).ok()?)
      });

      state
        .borrow()
        .solve(&variable.get_length())
        .and_then(|length| {
          Some(
            state
              .borrow_mut()
              .set_buffer_position(current_location + length as u64),
          )
        });

      Ok(next.clone())
    }
    NextSegment::Schema {
      next_segment: group,
      schema,
    } => {
      let state: Rc<RefCell<dyn State>> = state.clone();
      schema.parse(&state)?;
      Ok(group.clone())
    }
    NextSegment::GroupStart {
      group,
      next_segment: next,
    } => {
      state.borrow_mut().push_group_instance(&group);
      Ok(Some(next.clone()))
    }
    NextSegment::GroupEnd { next_segment: next } => {
      state.borrow_mut().pop_group_instance();
      Ok(next.clone())
    }
  }?;

  match next {
    Some(x) => return process_schema(&x, state),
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
