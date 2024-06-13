mod message;
mod vsdb;
mod signal;
mod xml_utils;

fn read_vsdb(file: &std::path::Path) -> Result<vsdb::VSDB, String> {
    vsdb::VSDB::parse(file)
}

#[cfg(test)]
mod tests {
    #[test]
    fn it_works() {
        let path = std::path::Path::new(r"C:\Users\GreenArrow\Documents\Programming\ZSoft\fordgenesis\daq.vsdb");
        super::read_vsdb(path);
    }
}
