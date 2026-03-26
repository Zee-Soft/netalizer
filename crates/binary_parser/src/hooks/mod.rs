//
mod hook;

pub use hook::Hook;

use crate::tags::Tag;
use crate::traits::State;
use crate::number_is_zero;
use log::{debug, trace, warn};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug)]
pub struct Hooks {
  hooks: HashMap<Arc<Tag>, Vec<Arc<Hook>>>,
}

impl Default for Hooks {
  fn default() -> Self {
    Self::new()
  }
}

impl Hooks {
  pub fn new() -> Hooks {
    Hooks {
      hooks: HashMap::new(),
    }
  }

  pub fn add_hook(&mut self, hook: &Arc<Hook>) {
    let location = hook.as_ref().get_location();
    debug!(
      "Registering hook at location {:?} with expression {:?}",
      location,
      hook.get_expression()
    );
    match self.hooks.get_mut(&location) {
      Some(hooks) => hooks.push(hook.clone()),
      None => {
        self.hooks.insert(location, vec![hook.clone()]);
      }
    };
  }

  pub fn get_schema(&self, tag: &Arc<Tag>, state: &dyn State) -> Option<Arc<Hook>> {
    trace!(
      "Hook lookup for tag {:?} ({} registered locations)",
      tag,
      self.hooks.len()
    );
    match self.hooks.get(tag) {
      None => {
        trace!("  No hooks registered for {:?}", tag);
        None
      }
      Some(hooks) => {
        trace!("  Found {} candidate hook(s) for {:?}", hooks.len(), tag);
        for (i, hook) in hooks.iter().enumerate() {
          let expr = hook.get_expression();
          let result = state.solve(&expr);
          trace!("  Hook[{}] expression {:?} => {:?}", i, expr, result);
          if let Some(v) = result
            && !number_is_zero(&v)
          {
            debug!("  Hook[{}] MATCHED for {:?} (result={})", i, tag, v);
            return Some(hook.clone());
          }
        }
        warn!(
          "  No hook matched for {:?} (all {} expressions evaluated to 0 or None)",
          tag,
          hooks.len()
        );
        None
      }
    }
  }

  pub fn location_count(&self) -> usize {
    self.hooks.len()
  }

  pub fn total_hook_count(&self) -> usize {
    self.hooks.values().map(|v| v.len()).sum()
  }
}
