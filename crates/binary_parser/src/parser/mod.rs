mod state;
use std::sync::{Arc, RwLock};

pub(crate) use state::ParseState;

use super::buffer::Buffer;
use super::hooks::{Hook, Hooks};

use crate::tags::Tag;
use crate::traits::{ProcessedState, State};
use crate::RuntimeContext;
use log::{debug, info, warn};

#[derive(Debug)]
pub struct Parser {
  hooks: Arc<Hooks>,
}

impl Default for Parser {
  fn default() -> Self {
    Self::new()
  }
}

use lazy_static::lazy_static;

lazy_static! {
  static ref ROOT_TAG: Arc<Tag> = Tag::get_tag("parser.main");
}

impl Parser {
  pub fn new() -> Parser {
    Parser {
      hooks: Arc::new(Hooks::new()),
    }
  }

  pub fn add_hook(&mut self, hook: Arc<Hook>) {
    Arc::get_mut(&mut self.hooks)
      .expect("cannot add hooks after parsing has started")
      .add_hook(&hook);
  }

  pub fn get_hook(&self) -> Arc<Hooks> {
    self.hooks.clone()
  }

  pub fn create_message(&self, buffer: Arc<Buffer>) -> Arc<RwLock<dyn State>> {
    ParseState::initialize(buffer, self.hooks.clone())
  }

  pub fn create_message_with_runtime(
    &self,
    buffer: Arc<Buffer>,
    runtime_context: Option<Arc<dyn RuntimeContext>>,
  ) -> Arc<RwLock<dyn State>> {
    ParseState::initialize_with_runtime(buffer, self.hooks.clone(), runtime_context)
  }

  pub fn parse_message(
    &self,
    state: Arc<RwLock<dyn State>>,
    hook_tag: &Arc<Tag>,
  ) -> Option<Arc<RwLock<dyn ProcessedState>>> {
    Self::parse_state_with_hooks(state, hook_tag, &self.hooks)
  }

  pub(crate) fn parse_state_with_hooks(
    state: Arc<RwLock<dyn State>>,
    hook_tag: &Arc<Tag>,
    hooks: &Arc<Hooks>,
  ) -> Option<Arc<RwLock<dyn ProcessedState>>> {
    debug!("[Parser] parse_message: looking up hook {:?}", hook_tag);
    let hook = hooks.get_schema(hook_tag, &*state.read().unwrap())?;

    debug!("[Parser] parse_message: hook found, parsing schema");
    if hook.get_schema().parse(&state, hooks).ok().is_none() {
      warn!(
        "[Parser] parse_message: schema parse failed for {:?}",
        hook_tag
      );
      return None;
    }

    state.write().unwrap().clean_state();
    debug!("[Parser] parse_message: complete for {:?}", hook_tag);

    Some(Parser::cast_state(state.clone()))
  }

  fn cast_state(parent: Arc<RwLock<dyn State>>) -> Arc<RwLock<dyn ProcessedState>> {
    parent.clone()
  }

  pub fn parse_buffer(&self, buffer: Arc<Buffer>) -> Option<Arc<RwLock<dyn ProcessedState>>> {
    self.parse_buffer_with_runtime(buffer, None)
  }

  pub fn parse_buffer_from_tag(
    &self,
    buffer: Arc<Buffer>,
    hook_tag: &Arc<Tag>,
  ) -> Option<Arc<RwLock<dyn ProcessedState>>> {
    self.parse_buffer_from_tag_with_runtime(buffer, hook_tag, None)
  }

  pub fn parse_buffer_with_runtime(
    &self,
    buffer: Arc<Buffer>,
    runtime_context: Option<Arc<dyn RuntimeContext>>,
  ) -> Option<Arc<RwLock<dyn ProcessedState>>> {
    self.parse_buffer_from_tag_with_runtime(buffer, &ROOT_TAG, runtime_context)
  }

  pub fn parse_buffer_from_tag_with_runtime(
    &self,
    buffer: Arc<Buffer>,
    hook_tag: &Arc<Tag>,
    runtime_context: Option<Arc<dyn RuntimeContext>>,
  ) -> Option<Arc<RwLock<dyn ProcessedState>>> {
    let buf_size = buffer.get_buffer_bit_size();
    info!(
      "[Parser] parse_buffer: {} bits ({} bytes), {} hooks across {} locations",
      buf_size,
      buf_size / 8,
      self.hooks.total_hook_count(),
      self.hooks.location_count()
    );
    let state = ParseState::initialize_with_runtime(buffer, self.hooks.clone(), runtime_context);
    let result = Self::parse_state_with_hooks(state, hook_tag, &self.hooks);
    match &result {
      Some(r) => {
        let r = r.read().unwrap();
        let instances = r.get_variable_instances();
        info!(
          "[Parser] parse complete: {} variable instances",
          instances.len()
        );
        for inst in &instances {
          debug!(
            "[Parser]   {:?} = {:?} (bits {}..{})",
            inst.get_variable().get_tags(),
            inst.get_value(),
            inst.get_start(),
            inst.get_end()
          );
        }
      }
      None => warn!("[Parser] parse_buffer returned None (no hook matched)"),
    }
    result
  }
}
