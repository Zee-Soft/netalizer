//
mod hook;

pub use hook::Hook;

use crate::tags::Tag;
use crate::traits::State;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

pub struct Hooks {
  hooks: HashMap<Arc<Tag>, Vec<Rc<Hook>>>,
}

impl Hooks {
  pub fn new() -> Hooks {
    Hooks {
      hooks: HashMap::new(),
    }
  }

  pub fn add_hook(&mut self, hook: &Rc<Hook>) {
    match self.hooks.get_mut(&hook.as_ref().get_location()) {
      Some(hooks) => hooks.push(hook.clone()),
      None => {
        self
          .hooks
          .insert(hook.as_ref().get_location(), vec![hook.clone()]);
      }
    };
  }

  pub fn get_schema(
    &self,
    tag: &Arc<Tag>,
    state: &dyn State,
  ) -> Option<Rc<Hook>> {
    self.hooks.get(tag).map(|hooks| {
      match hooks
        .iter()
        .find(|hook| match state.solve(&hook.get_expression(), None) {
          Some(hook) => hook != 0.0,
          None => false,
        }) {
        Some(hook) => Some(hook.clone()),
        None => None,
      }
    })?
  }
}
