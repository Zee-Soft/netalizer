mod state;
use std::sync::{Arc, RwLock};

pub(crate) use state::ParseState;

use super::buffer::Buffer;
use super::hooks::{Hook, Hooks};

use crate::tags::Tag;
use crate::traits::State;

#[derive(Debug)]
pub struct Parser {
  hooks: Arc<RwLock<Hooks>>,
}

use lazy_static::lazy_static;

lazy_static! {
  static ref ROOT_TAG: Arc<Tag> = Tag::get_tag("parser.main");
}

impl Parser {
  pub fn new() -> Parser {
    Parser {
      hooks: Arc::new(RwLock::new(Hooks::new())),
    }
  }

  pub fn add_hook(&mut self, hook: Arc<Hook>) {
    self.hooks.write().unwrap().add_hook(&hook);
  }

  pub fn parse_message(&mut self, buffer: Arc<Buffer>) -> Option<Arc<RwLock<dyn State>>> {
    let state = ParseState::new(buffer, self.hooks.clone());
    let hook = state.read().unwrap().get_hook(&ROOT_TAG)?;

    match hook.get_schema().parse(&state).ok() {
      None => return None,
      _ => (),
    };

    Some(state)
  }
}
