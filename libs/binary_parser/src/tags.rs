use std::hash::{Hash, Hasher};
use std::{
  collections::HashMap,
  sync::{Arc, LazyLock, RwLock},
};

static TAG_HASHMAP: LazyLock<RwLock<HashMap<String, Arc<Tag>>>> =
  LazyLock::new(|| RwLock::new(HashMap::new()));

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
    // Fast path: read lock (most calls hit this)
    if let Some(tag) = TAG_HASHMAP.read().unwrap().get(name).cloned() {
      return tag;
    }
    // Slow path: write lock (only on first creation of a tag)
    let mut hashmap = TAG_HASHMAP.write().unwrap();
    hashmap
      .entry(name.to_string())
      .or_insert_with(|| {
        let tag = Tag {
          number: (hashmap.len() + 1) as u64,
          depth: name.split('.').count() as u32 - 1,
          name: String::from(name),
        };
        Arc::new(tag)
      })
      .clone()
  }

  pub fn get_name(&self) -> &str {
    &self.name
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
