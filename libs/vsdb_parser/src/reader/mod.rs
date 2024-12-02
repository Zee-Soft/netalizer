mod message;
mod signal;
mod states;
mod vsdb;
mod xml_utils;

use anyhow::Result;
pub use vsdb::VSDB;

pub fn read_vsdb(file: &std::path::Path) -> Result<vsdb::VSDB> {
  vsdb::VSDB::parse(file)
}
