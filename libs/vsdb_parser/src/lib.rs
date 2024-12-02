mod reader;

use anyhow::Result;

pub fn parser_vsdb(file: &std::path::Path) -> Result<reader::VSDB> {
  reader::read_vsdb(file)
}

#[cfg(test)]
mod tests {
  #[test]
  fn it_works() {
    let path =
      std::path::Path::new(r"C:\Users\GreenArrow\Documents\Programming\ZSoft\fordgenesis\daq.vsdb");
    super::parser_vsdb(path);
  }
}
