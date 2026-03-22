use crate::serde_decoding::{Protocol, ProtocolFileParameters};

pub fn gen_protocol_from_yml(yml: &str) -> Result<Protocol, serde_yml::Error> {
  serde_yml::from_str(&yml)
}

pub fn gen_protocol_parameters_from_yml(
  yml: &str,
) -> Result<ProtocolFileParameters, serde_yml::Error> {
  serde_yml::from_str(&yml)
}
