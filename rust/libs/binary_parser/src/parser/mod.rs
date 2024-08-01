mod state;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

pub(crate) use state::ParseState;

use super::buffer::Buffer;
use super::hooks::{Hook, Hooks};
use super::traits::VariableInstance;

use crate::tags::Tag;
use crate::traits::State;

pub struct Parser {
  hooks: Rc<RefCell<Hooks>>,
  root_tag: Arc<Tag>,
}

impl Parser {
  pub fn new() -> Parser {
    let root_tag = Tag::get_tag("parser.main");
    Parser {
      hooks: Rc::new(RefCell::new(Hooks::new())),
      root_tag,
    }
  }

  pub fn add_hook(&mut self, hook: Rc<Hook>) {
    self.hooks.borrow_mut().add_hook(&hook);
  }

  pub fn parse_message(&mut self, buffer: Rc<Buffer>) -> Option<Vec<Rc<dyn VariableInstance>>> {
    let init_state = ParseState::new(buffer, self.hooks.clone());

    let hook = self
      .hooks
      .borrow()
      .get_schema(&self.root_tag, &init_state)?;

    let state: Rc<RefCell<(dyn State)>> = Rc::new(RefCell::new(init_state));
    match hook.get_schema().parse(&state).ok() {
      None => return None,
      _ => (),
    };

    let instances = state.borrow().get_variable_instances();
    Some(instances)
  }
}
