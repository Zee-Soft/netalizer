use crate::serde_decoding::{Protocol, ProtocolFileParameters};

pub fn gen_protocol_from_yml(yml: &str) -> Result<Protocol, serde_yaml::Error> {
  serde_yaml::from_str(&yml)
}

pub fn gen_protocol_parameters_from_yml(
  yml: &str,
) -> Result<ProtocolFileParameters, serde_yaml::Error> {
  serde_yaml::from_str(&yml)
}
