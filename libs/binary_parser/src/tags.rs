use std::hash::{Hash, Hasher};
use std::{
  collections::HashMap,
  sync::{Arc, RwLock},
};

use lazy_static::lazy_static;

lazy_static! {
  static ref TAG_HASHMAP: RwLock<HashMap<String, Arc<Tag>>> = RwLock::new(HashMap::new());
}

#[derive(Clone)]
pub struct Tag {
  number: u64,
  depth: u32,
  name: String,
}

impl Hash for Tag {
  fn hash<H>(&self, h: &mut H)
  where
    H: Hasher,
  {
    self.number.hash(h)
  }
}

impl PartialEq for Tag {
  fn eq(&self, other: &Self) -> bool {
    self.number == other.number
  }
}

impl Eq for Tag {}

impl Tag {
  pub fn get_tag(name: &str) -> Arc<Tag> {
    // we are unwrapping here because we are sure that the hashmap will not be poisoned. since we are the only one writing to it.
    let mut hashmap = TAG_HASHMAP.write().unwrap();
    hashmap
      .get(name)
      .cloned()
      .unwrap_or_else(|| {
        let name = String::from(name);
        let tag = Tag {
          number: (hashmap.len() + 1) as u64,
          depth: name.split('.').count() as u32 - 1,
          name: name.clone(),
        };
        let og_tag: Arc<Tag> = Arc::new(tag);
        hashmap.insert(name, og_tag.clone());
        og_tag
      })
      .clone()
  }

  pub fn get_name(&self) -> String {
    self.name.clone()
  }

  pub fn get_depth(&self) -> u32 {
    self.depth
  }
}

use std::fmt::Debug;

impl Debug for Tag {
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    write!(f, "{}", self.name)
  }
}
