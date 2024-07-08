// mod decoding;
mod serde_decoding;

use std::{collections::HashMap, rc::Rc};

use binary_parser::{Endianess, Expression, StateEncoded, Variable};
use serde_decoding::{ExpressionValue, Field, ProtocolFile, VariableVal};

pub fn gen_protocol_from_yml(yml: String) -> Result<ProtocolFile, serde_yaml::Error> {
  let protocol: ProtocolFile = serde_yaml::from_str(&yml)?;
  Ok(protocol)
}

pub fn gen_schema_from_protocol(protocol: ProtocolFile) {
  let version = protocol.version;

  let template = protocol.template;
  let variables = protocol.variable.unwrap_or(HashMap::new());
  let decoding = protocol.decodings.unwrap_or(HashMap::new());
  let hooks = protocol.hooks.unwrap_or(Vec::new());
}

pub fn get_segment(variable: VariableVal) {
  let mut segment: Rc<Vec<Rc<dyn Variable>>> = Rc::new(vec![]);

  match variable {
    VariableVal::Field(field) => match field {
      Field::Group(group) => {
        let group = group;
      }
      Field::ElseIf(else_if) => {
        let else_if = else_if;
      }
      Field::Hook(hook) => {
        let hook = hook;
      }
      Field::Switch(switch) => {
        let switch = switch;
      }
    },
    VariableVal::Float(float) => {
      let float = float;
    }
    VariableVal::Integer(int) => {
      let int = int;
    }
    VariableVal::String(string) => {
      let string = string;
    }
    VariableVal::StringList(string_list) => {
      let string_list = string_list;
    }
    VariableVal::Variable(variable) => {
      if variable.states.is_some() {
        segment.push(Rc::new(StateEncoded::new(
          variable.aliases,
          variable.tag,
          if variable.endian.unwrap_or(String::from("big")) == "big" {
            Endianess::Big
          } else {
            Endianess::Little
          },
          Rc::new(Expression::Constant(0.0)),
          Rc::new(Expression::Constant(0.0)),
          variable.states,
        )));
      }
    }
  }

  pub fn gen_expression(expression: ExpressionValue) -> Rc<Expression>{
    match expression {
      ExpressionValue::Float(float) => Rc::new(Expression::Constant(float)),
      ExpressionValue::Integer(int) => Rc::new(Expression::Constant(int as f64)),
      ExpressionValue::String(string) => Rc::new(Expression::Constant(string)),
    }
  }
}

#[cfg(test)]
mod tests {
  use crate::gen_protocol_from_yml;
  use std::{fs, path::Path};

  #[test]
  fn it_works() -> Result<(), Box<dyn std::error::Error>> {
    let paths = fs::read_dir(Path::new("files")).unwrap();

    for path in paths {
      let path = path.unwrap().path().clone();
      if path.is_dir() {
        continue;
      }
      println!("reading file: {:#?}", path);
      let yml = fs::read_to_string(path.to_str().unwrap())?;

      let protocol = gen_protocol_from_yml(yml)?;

      // println!("DISPLAY THE PROTOCOL {:#?}", protocol);
    }

    Ok(())
  }
}
