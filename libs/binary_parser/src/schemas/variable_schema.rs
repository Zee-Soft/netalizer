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

pub enum GroupNext {
  If {
    expression: std::rc::Rc<Expression>,
    if_true: std::rc::Rc<Group>,
    if_false: Option<std::rc::Rc<Group>>,
  },
  Switch {
    expression: std::rc::Rc<Expression>,
    cases: std::collections::HashMap<i64, std::rc::Rc<Group>>,
    default: Option<std::rc::Rc<Group>>,
  },
  Loop {
    condition: std::rc::Rc<Expression>,
    if_continue: std::rc::Rc<Group>,
    if_break: Option<std::rc::Rc<Group>>,
    loop_states: Vec<LoopState>,
  },
  Hook {
    hook: std::sync::Arc<Tag>,
    variable: std::rc::Rc<std::cell::RefCell<dyn Variable>>,
    next: Option<std::rc::Rc<Group>>,
  },
  Group {
    group: std::rc::Rc<Group>,
  },
}

pub struct Group {
  next: Option<GroupNext>,
  schema: Option<StaticSchema>,
}

pub struct VariableSchema {
  starting_group: std::rc::Rc<Group>,
}

impl VariableSchema {
  pub fn new(starting_group: std::rc::Rc<Group>) -> VariableSchema {
    VariableSchema { starting_group }
  }
}

fn process_schema(
  group: &std::rc::Rc<Group>,
  state: &std::rc::Rc<std::cell::RefCell<dyn State>>,
) -> Result<(), &'static str> {
  match group.schema {
    Some(ref schema) => schema.parse(state.clone())?,
    None => (),
  }

  match &group.next {
    Some(next) => {
      let next = match next {
        GroupNext::If {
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
        GroupNext::Switch {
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
        GroupNext::Loop {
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
        GroupNext::Hook {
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
            .solve(&variable.borrow().get_length(), None)
            .and_then(|length| {
              Some(
                state
                  .borrow_mut()
                  .set_buffer_position(current_location + length as u64),
              )
            });

          Ok(next.clone())
        }
        GroupNext::Group { group } => Ok(Some(group.clone())),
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
    std::rc::Rc::new(VariableSchemaInstance::new(
      state.clone(),
      0,
      self.starting_group.clone(),
    ))
  }
}

struct VariableSchemaInstance {
  state: std::rc::Rc<std::cell::RefCell<dyn State>>,
  location: u64,
  schema: std::rc::Rc<Group>,
}

impl VariableSchemaInstance {
  fn new(
    state: std::rc::Rc<std::cell::RefCell<dyn State>>,
    location: u64,
    schema: std::rc::Rc<Group>,
  ) -> VariableSchemaInstance {
    VariableSchemaInstance {
      state,
      location,
      schema,
    }
  }
}

impl SchemaInstance for VariableSchemaInstance {
  fn get_start(&self) -> u64 {
    self.location
  }

  fn get_end(&self) -> u64 {
    self.location + self.get_length()
  }

  fn get_length(&self) -> u64 {
    0
  }
  fn get_variable_instance(
    &self,
    tag: &std::sync::Arc<Tag>,
  ) -> Option<std::rc::Rc<dyn VariableInstance>> {
    None
  }

  fn get_variable_instances(&self) -> Vec<std::rc::Rc<dyn VariableInstance>> {
    vec![]
  }

  fn get_variables(&self) -> std::rc::Rc<Vec<std::rc::Rc<dyn Variable>>> {
    std::rc::Rc::new(vec![])
  }
}

// impl State for VariableSchemaInstance {
//   fn solve(&self, expression: &std::rc::Rc<Expression>) -> Option<Number> {
//     self.state.borrow().solve(expression)
//   }

//   fn get_buffer(&self) -> std::rc::Rc<Buffer> {
//     self.state.borrow().get_buffer()
//   }

//   fn get_buffer_position(&self) -> u64 {
//     self.state.borrow().get_buffer_position()
//   }

//   fn get_hook(&self, tag: &std::sync::Arc<Tag>) -> Option<std::rc::Rc<Hook>> {
//     self.state.borrow().get_hook(tag)
//   }

//   fn get_hooks(&self) -> std::rc::Rc<std::cell::RefCell<Hooks>> {
//     self.state.borrow().get_hooks()
//   }

//   fn set_buffer_position(&mut self, increment: u64) {
//     self.state.borrow_mut().set_buffer_position(increment)
//   }

//   fn increment_buffer_position(&mut self, increment: u64) {
//     self.state.borrow_mut().increment_buffer_position(increment)
//   }

//   fn decrement_buffer_position(&mut self, decrement: u64) {
//     self.state.borrow_mut().decrement_buffer_position(decrement)
//   }

//   fn get_state_value(&self, tag: &std::sync::Arc<Tag>) -> Option<Number> {
//     self.state.borrow().get_state_value(tag)
//   }

//   fn set_state_value(&mut self, tag: &std::sync::Arc<Tag>, value: Number) {
//     self.state.borrow_mut().set_state_value(tag, value)
//   }

//   fn get_value_range(&self, bit_start: u64, bit_end: u64, big_endian: bool) -> Option<u64> {
//     self
//       .state
//       .borrow()
//       .get_value_range(bit_start, bit_end, big_endian)
//   }

//   fn add_schema_instance(&mut self, inst: std::rc::Rc<dyn SchemaInstance>) {
//     self.state.borrow_mut().add_schema_instance(inst)
//   }

//   fn get_variable_instance(
//     &self,
//     tag: &std::sync::Arc<Tag>,
//   ) -> Option<std::rc::Rc<dyn VariableInstance>> {
//     self.state.borrow().get_variable_instance(tag)
//   }

//   fn get_variable_instances(&self) -> Vec<std::rc::Rc<dyn VariableInstance>> {
//     self.state.borrow().get_variable_instances()
//   }

//   fn get_variable_value(
//     &self,
//     tag: &std::sync::Arc<Tag>,
//     tag_type: &crate::VariableType,
//   ) -> Option<crate::expression::Number> {
//     self.state.borrow().get_variable_value(tag, tag_type)
//   }
// }
