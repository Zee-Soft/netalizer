use crate::serde_decoding::{Protocol, ProtocolFileParameters};

pub fn gen_protocol_from_yml(yml: &String) -> Result<Protocol, serde_yaml::Error> {
  let protocol: Protocol = serde_yaml::from_str(&yml)?;
  Ok(protocol)
}

pub fn gen_protocol_parameters_from_yml(
  yml: &String,
) -> Result<ProtocolFileParameters, serde_yaml::Error> {
  let protocol: ProtocolFileParameters = serde_yaml::from_str(&yml)?;
  Ok(protocol)
}
