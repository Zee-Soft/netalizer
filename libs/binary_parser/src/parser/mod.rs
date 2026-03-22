mod state;
use std::sync::{Arc, RwLock};

pub(crate) use state::ParseState;

use super::buffer::Buffer;
use super::hooks::{Hook, Hooks};

use crate::tags::Tag;
use crate::traits::{ProcessedState, State};

use std::sync::LazyLock;

#[derive(Debug)]
pub struct Parser {
  hooks: Arc<RwLock<Hooks>>,
}

static ROOT_TAG: LazyLock<Arc<Tag>> = LazyLock::new(|| Tag::get_tag("parser.main"));

impl Parser {
  pub fn new() -> Parser {
    Parser {
      hooks: Arc::new(RwLock::new(Hooks::new())),
    }
  }

  pub fn add_hook(&mut self, hook: Arc<Hook>) {
    self.hooks.write().unwrap().add_hook(&hook);
  }

  pub fn get_hook(&self) -> Arc<RwLock<Hooks>> {
    self.hooks.clone()
  }

  pub fn create_message(&mut self, buffer: Arc<Buffer>) -> Arc<RwLock<dyn State>> {
    ParseState::new(buffer, self.hooks.clone())
  }

  pub fn parse_message(
    &mut self,
    state: Arc<RwLock<dyn State>>,
    hook_tag: &Arc<Tag>,
  ) -> Option<Arc<RwLock<dyn ProcessedState>>> {
    let hook = self
      .hooks
      .read()
      .unwrap()
      .get_schema(&hook_tag, &*state.read().unwrap())?;

    match hook.get_schema().parse(&state, &self.hooks).ok() {
      None => return None,
      _ => (),
    };

    state.write().unwrap().clean_state();

    Some(Parser::cast_state(state.clone()))
  }

  fn cast_state(parent: Arc<RwLock<dyn State>>) -> Arc<RwLock<dyn ProcessedState>> {
    parent.clone()
  }

  pub fn parse_buffer(&mut self, buffer: Arc<Buffer>) -> Option<Arc<RwLock<dyn ProcessedState>>> {
    let state = ParseState::new(buffer, self.hooks.clone());
    self.parse_message(state, &ROOT_TAG)
  }
}
