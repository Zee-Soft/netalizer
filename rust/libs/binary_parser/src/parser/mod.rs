mod state;
use std::sync::{Arc, RwLock};

pub(crate) use state::ParseState;

use super::buffer::Buffer;
use super::hooks::{Hook, Hooks};

use crate::tags::Tag;
use crate::traits::{ProcessedState, State};
use log::{debug, info, warn};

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
    debug!("[Parser] parse_message: looking up hook {:?}", hook_tag);
    let hook = self
      .hooks
      .read()
      .unwrap()
      .get_schema(&hook_tag, &*state.read().unwrap())?;

    debug!("[Parser] parse_message: hook found, parsing schema");
    match hook.get_schema().parse(&state, &self.hooks).ok() {
      None => {
        warn!("[Parser] parse_message: schema parse failed for {:?}", hook_tag);
        return None;
      }
      _ => (),
    };

    state.write().unwrap().clean_state();
    debug!("[Parser] parse_message: complete for {:?}", hook_tag);

    Some(Parser::cast_state(state.clone()))
  }

  fn cast_state(parent: Arc<RwLock<dyn State>>) -> Arc<RwLock<dyn ProcessedState>> {
    parent.clone()
  }

  pub fn parse_buffer(&mut self, buffer: Arc<Buffer>) -> Option<Arc<RwLock<dyn ProcessedState>>> {
    let buf_size = buffer.get_buffer_bit_size();
    let hooks = self.hooks.read().unwrap();
    info!("[Parser] parse_buffer: {} bits ({} bytes), {} hooks across {} locations",
      buf_size, buf_size / 8, hooks.total_hook_count(), hooks.location_count());
    drop(hooks);
    let state = ParseState::new(buffer, self.hooks.clone());
    let result = self.parse_message(state, &ROOT_TAG);
    match &result {
      Some(r) => {
        let r = r.read().unwrap();
        let instances = r.get_variable_instances();
        info!("[Parser] parse complete: {} variable instances", instances.len());
        for inst in &instances {
          debug!("[Parser]   {:?} = {:?} (bits {}..{})", inst.get_variable().get_tags(), inst.get_value(), inst.get_start(), inst.get_end());
        }
      }
      None => warn!("[Parser] parse_buffer returned None (no hook matched)"),
    }
    result
  }
}
