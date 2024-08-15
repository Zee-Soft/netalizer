mod state;
use std::sync::{Arc, RwLock};

pub(crate) use state::ParseState;

use super::buffer::Buffer;
use super::hooks::{Hook, Hooks};
use super::traits::VariableInstance;

use crate::tags::Tag;
use crate::traits::State;

pub struct Parser {
  hooks: Arc<RwLock<Hooks>>,
  root_tag: Arc<Tag>,
}

impl Parser {
  pub fn new() -> Parser {
    let root_tag = Tag::get_tag("parser.main");
    Parser {
      hooks: Arc::new(RwLock::new(Hooks::new())),
      root_tag,
    }
  }

  pub fn add_hook(&mut self, hook: Arc<Hook>) {
    self.hooks.write().unwrap().add_hook(&hook);
  }

  pub fn parse_message(&mut self, buffer: Arc<Buffer>) -> Option<Arc<RwLock<dyn State>>> {
    let state = ParseState::new(buffer, self.hooks.clone());
    let hook = state.read().unwrap().get_hook(&self.root_tag)?;

    match hook.get_schema().parse(&state).ok() {
      None => return None,
      _ => (),
    };

    Some(state)
  }
}
