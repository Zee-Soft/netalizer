use std::sync::Arc;

use core::fmt::Debug;
use core::fmt;
use core::str::FromStr;

use crate::expression::Number;
use crate::number_from_u64;
use crate::tags::Tag;
use crate::{Expression, VariableType};

#[derive(PartialEq, Clone, Copy)]
pub enum Endianess {
  BigEndian,
  LittleEndian,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignalFormat {
  Decimal,
  Hex,
  HexDecimal,
  MacAddress,
  Ipv4Address,
  Ipv6Address,
  TrueFalse,
  UnixTimestamp,
  UnixTimespec,
}

impl fmt::Display for SignalFormat {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    match self {
      SignalFormat::Decimal => write!(f, "decimal"),
      SignalFormat::Hex => write!(f, "hex"),
      SignalFormat::HexDecimal => write!(f, "hex_decimal"),
      SignalFormat::MacAddress => write!(f, "mac_address"),
      SignalFormat::Ipv4Address => write!(f, "ipv4_address"),
      SignalFormat::Ipv6Address => write!(f, "ipv6_address"),
      SignalFormat::TrueFalse => write!(f, "tf"),
      SignalFormat::UnixTimestamp => write!(f, "unix_timestamp"),
      SignalFormat::UnixTimespec => write!(f, "unix_timespec"),
    }
  }
}

impl FromStr for SignalFormat {
  type Err = String;

  fn from_str(s: &str) -> Result<Self, Self::Err> {
    match s {
      "decimal" => Ok(SignalFormat::Decimal),
      "hex" => Ok(SignalFormat::Hex),
      "hex_decimal" => Ok(SignalFormat::HexDecimal),
      "mac_address" => Ok(SignalFormat::MacAddress),
      "ipv4_address" => Ok(SignalFormat::Ipv4Address),
      "ipv6_address" => Ok(SignalFormat::Ipv6Address),
      "tf" => Ok(SignalFormat::TrueFalse),
      "unix_timestamp" => Ok(SignalFormat::UnixTimestamp),
      "unix_timespec" => Ok(SignalFormat::UnixTimespec),
      _ => Err(format!("unknown signal format: {s}")),
    }
  }
}

pub trait Variable: Send + Sync {
  fn is_using_tag(&self, tag: &Arc<Tag>) -> bool;
  fn get_tags(&self) -> Arc<Vec<Arc<Tag>>>;

  fn get_start(&self) -> Arc<Expression>;
  fn get_length(&self) -> Arc<Expression>;
  fn get_endianess(&self) -> Endianess;

  fn get_format(&self) -> Option<SignalFormat> {
    None
  }

  fn get_value(&self, inst: &dyn VariableInstance) -> Option<Number>;
  fn get_value_as_string(&self, inst: &dyn VariableInstance) -> Option<String> {
    self.get_value(inst).map(|f| f.to_string())
  }
}

impl Debug for dyn Variable {
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    // f.debug_struct("Variable")
    // .field("Tags", &self.get_tags())
    // .field("Start", &self.get_start())
    // .field("Length", &self.get_length())
    // .finish_non_exhaustive()
    write!(
      f,
      "Variable{{ Tag: {:?}, Len: {:?}, Start: {:?}, .. }}",
      self.get_tags(),
      self.get_length(),
      self.get_start()
    )
  }
}

pub enum StringFormat {
  None,
  Default,
  Hex,
  Decimal,
  HexDecimal,
  TrueFalse,
}

pub trait VariableInstance: Send + Sync {
  fn get_variable(&self) -> Arc<dyn Variable>;
  fn get_start(&self) -> u64;
  fn get_end(&self) -> u64;
  fn get_length(&self) -> u64;

  fn get_raw_value(&self) -> Option<Number>;
  fn get_value(&self) -> Option<Number>;
  fn get_value_as_string(&self, format: StringFormat) -> Option<String>;

  fn get_variable_value(&self, tag_type: &VariableType) -> Option<Number> {
    match tag_type {
      VariableType::Value => self.get_value(),
      VariableType::Start => Some(number_from_u64(self.get_start())),
      VariableType::End => Some(number_from_u64(self.get_end())),
      VariableType::Length => Some(number_from_u64(self.get_length())),
    }
  }
}

impl Debug for dyn VariableInstance {
  fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
    let mut binding = f.debug_struct("VariableInstance");
    let format = binding.field("Variable", &self.get_variable());

    if let Some(value) = self.get_value() {
      format.field("Value", &value);
    } else {
      format.field("Value", &(None as Option<Number>));
    }

    format.finish()
  }
}
