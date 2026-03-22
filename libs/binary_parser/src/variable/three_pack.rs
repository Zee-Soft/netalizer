use crate::tags::Tag;

use crate::Expression;

use std::sync::{Arc, LazyLock, RwLock};

use crate::expression::Number;

use crate::traits::{Endianess, State, StringFormat, Variable, VariableInstance};

static THREE_PACK_LENGTH: LazyLock<Arc<Expression>> =
  LazyLock::new(|| Arc::new(Expression::Constant(8.0)));

#[derive(Debug)]
pub struct ThreePackVariable {
  tags: Arc<Vec<Arc<Tag>>>,
  start: Arc<Expression>,
  case: u32,
}

impl ThreePackVariable {
  pub fn new(tags: Arc<Vec<Arc<Tag>>>, start: Arc<Expression>, case: u32) -> ThreePackVariable {
    ThreePackVariable { tags, start, case }
  }

  fn get_case(&self) -> u32 {
    self.case
  }
}

impl Variable for ThreePackVariable {
  fn is_using_tag(&self, tag: &Arc<Tag>) -> bool {
    self.tags.contains(tag)
  }

  fn get_tags(&self) -> Arc<Vec<Arc<Tag>>> {
    self.tags.clone()
  }

  fn get_endianess(&self) -> Endianess {
    Endianess::BigEndian
  }

  fn get_start(&self) -> Arc<Expression> {
    self.start.clone()
  }

  fn get_length(&self) -> Arc<Expression> {
    THREE_PACK_LENGTH.clone()
  }

  // fn get_value(&self, inst: &dyn VariableInstance) -> Option<f64> {
  //   inst.get_raw_value().map(|three_pack_val| {
  //     let three_pack_val = three_pack_val as u64;
  //     let value = match self.get_case() {
  //       0 => three_pack_val / 36,
  //       1 => (three_pack_val / 6) - (6 * three_pack_val),
  //       2 => three_pack_val - ((36 * three_pack_val) + (6 * three_pack_val)),
  //       _ => 0,
  //     };

  //     value as f64
  //   })
  // }

  // fn get_value_as_string(&self, inst: &dyn VariableInstance) -> Option<String> {
  //   Some(self.get_value(inst)?.to_string())
  // }

  fn get_instance(
    self: Arc<Self>,
    start: u64,
    state: Arc<std::sync::RwLock<dyn crate::State>>,
  ) -> Arc<dyn VariableInstance> {
    Arc::new(ThreePackInstance::new(state, start, self))
  }
}

pub struct ThreePackInstance {
  location: u64,
  state: Arc<RwLock<dyn State>>,
  variable: Arc<ThreePackVariable>,
}

impl ThreePackInstance {
  pub fn new(
    state: Arc<RwLock<dyn State>>,
    location: u64,
    variable: Arc<ThreePackVariable>,
  ) -> ThreePackInstance {
    ThreePackInstance {
      state,
      location,
      variable,
    }
  }
}

impl VariableInstance for ThreePackInstance {
  fn get_variable(&self) -> Arc<dyn Variable> {
    self.variable.clone()
  }

  fn get_start(&self) -> u64 {
    self.location
  }

  fn get_end(&self) -> u64 {
    self.location + self.get_length()
  }

  fn get_length(&self) -> u64 {
    return 8;
  }

  fn get_raw_value(&self) -> Option<Number> {
    let three_pack_val = self.state.read().unwrap().get_value_range(
      self.location,
      self.location
        + self
          .state
          .read()
          .unwrap()
          .solve(&self.variable.as_ref().get_length())
          .unwrap_or(0.0) as u64,
      self.variable.as_ref().get_endianess() == Endianess::BigEndian,
    )?;

    let three_pack_val = three_pack_val as u64;
    let value = match self.variable.as_ref().get_case() {
      0 => three_pack_val / 36,
      1 => (three_pack_val / 6) - (6 * three_pack_val),
      2 => three_pack_val - ((36 * three_pack_val) + (6 * three_pack_val)),
      _ => 0,
    };

    Some(value as f64)
  }

  fn get_value(&self) -> Option<Number> {
    self.get_raw_value().map(|f| f as f64)
  }

  fn get_value_as_string(&self, _format: StringFormat) -> Option<String> {
    Some(self.get_value()?.to_string())
  }
}
