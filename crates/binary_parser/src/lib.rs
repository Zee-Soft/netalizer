mod buffer;
mod expression;
mod hooks;
mod instance;
mod parser;
mod raw_variable;
mod runtime;
mod schemas;
mod tags;
mod traits;

pub use buffer::Buffer;
pub use expression::Expression;
pub use expression::FunctionType;
pub use expression::Number;
pub use expression::OperatorType;
pub use expression::Token;
pub use expression::VariableType;
pub use expression::number_from_i64;
pub use expression::number_from_str;
pub use expression::number_from_u64;
pub use expression::number_from_usize;
pub use expression::number_is_zero;
pub use expression::number_one;
pub use expression::number_to_f64;
pub use expression::number_to_u64;
pub use expression::number_zero;
pub use hooks::Hook;
pub use hooks::Hooks;
pub use parser::Parser;
pub use runtime::DerivedMessageBuffer;
pub use runtime::RuntimeContext;
pub use schemas::DerivedMessageSchema;
pub use schemas::DerivedMessageSchemaInitializer;
pub use schemas::LuaFieldDefinition;
pub use schemas::LuaSchema;
pub use schemas::LuaSchemaInitializer;
pub use schemas::LoopState;
pub use schemas::NextSegment;
pub use schemas::StaticSchema;
pub use schemas::StaticSchemaBuilder;
pub use schemas::StaticSchemeInitializer;
pub use schemas::VariableSchema;
pub use schemas::VariableSchemaInitializer;
pub use tags::Tag;
pub use traits::Endianess;
pub use traits::PreprocessedState;
pub use traits::ProcessedState;
pub use traits::Schema;
pub use traits::SchemaInitializer;
pub use traits::SchemaInstance;
pub use traits::SignalFormat;
pub use traits::State;
pub use traits::Variable;
pub use traits::VariableInstance;
pub use traits::format_number_with_signal_format;

#[cfg(test)]
mod tests {
  use std::sync::Arc;

  use raw_variable::RawVariable;
  use schemas::statics_schema::StaticSchemaBuilder;

  use self::tags::Tag;

  use super::parser::Parser;
  use super::traits::Variable;
  //use super::variables::Numeric;
  use super::*;

  fn one_signal_test(
    location: u64,
    length: u64,
    endianess: Endianess,
    should_fail: bool,
    data_callback: impl Fn(u64) -> Option<(Number, Vec<u8>)>,
  ) {
    let mut parser = Parser::new();
    let variables: Vec<Arc<dyn Variable>> = vec![Arc::new(RawVariable::new(
      Arc::new(vec![]),
      Tag::get_tag("test"),
      endianess,
      Arc::new(Expression::new(vec![Token::Constant(number_from_u64(
        location,
      ))])),
      Arc::new(Expression::new(vec![Token::Constant(number_from_u64(
        length,
      ))])),
    ))];

    let schema_build = variables
      .into_iter()
      .fold(StaticSchemaBuilder::new(), |schema_build, variable| {
        schema_build.add_variable(variable, true)
      });

    let schema = Arc::new(schema_build.build());
    let expression = Arc::new(Expression::new(vec![Token::Constant(number_one())]));
    let tags = Tag::get_tag("parser.main");
    let hook = Arc::new(Hook::new(schema, expression, tags));
    parser.add_hook(hook);

    let mut i = 0u64;
    loop {
      let ret = data_callback(i);
      if ret.is_none() {
        break;
      }

      let (result, data) = ret.unwrap();

      let state = match parser.parse_buffer(Arc::new(Buffer::new(Arc::new(data)))) {
        Some(x) => x,
        None => {
          assert!(should_fail);
          continue;
        }
      };

      assert!(!should_fail);

      let test_tag = Tag::get_tag("test");
      for inst in state.read().unwrap().get_variable_instances() {
        if inst.get_variable().is_using_tag(&test_tag) {
          assert_eq!(inst.get_value(), Some(result.clone()));
        }
      }
      i += 1;
    }
  }

  fn encode_little_endian_signal(
    location: u64,
    length: u64,
    value: u64,
    byte_len: usize,
  ) -> Vec<u8> {
    let mut data = vec![0u8; byte_len];
    for bit_index in 0..length {
      if ((value >> bit_index) & 0x1) == 0 {
        continue;
      }

      let physical_bit = location + bit_index + 7 - 2 * ((location + bit_index) % 8);
      data[(physical_bit / 8) as usize] |= 1 << (7 - (physical_bit % 8));
    }
    data
  }

  #[test]
    #[rustfmt::skip]
  fn boundary_aligned_4_byte_signal() {
    one_signal_test(0, 32, Endianess::BigEndian, false, |i: u64| -> Option<(Number, Vec<u8>)> {
      if i <= 0xFFFFu64 {
        Some((
          number_from_u64(i),
          vec![
            0,
            0,
            (i >> 8) as u8,
            (i & 0xFFu64) as u8,
            0,
            0,
            0,
            0,
          ],
        ))
      } else {
        None
      }
    });
  }

  #[test]
  fn boundary_unaligned_4_byte_signal() {
    one_signal_test(
      4,
      32,
      Endianess::BigEndian,
      false,
      |i: u64| -> Option<(Number, Vec<u8>)> {
        if i <= 0xFFFFu64 {
          Some((
            number_from_u64(i),
            vec![
              0,
              0,
              (i >> 12) as u8,
              ((i >> 4) & 0xFFu64) as u8,
              ((i & 0x0Fu64) << 4) as u8,
              0,
              0,
              0,
            ],
          ))
        } else {
          None
        }
      },
    );
  }

  #[test]
  #[rustfmt::skip]
  fn boundary_unaligned_1_bit_signal() {
    for x in 0..64 {
      one_signal_test(x, 1, Endianess::BigEndian, false, |i: u64| -> Option<(Number, Vec<u8>)> {
        if i == 0 {
          Some((
            number_one(),
            vec![
              if x / 8 == 0 { (1 << (7 - (x % 8))) as u8 } else { 0u8 },
              if x / 8 == 1 { (1 << (7 - (x % 8))) as u8 } else { 0u8 },
              if x / 8 == 2 { (1 << (7 - (x % 8))) as u8 } else { 0u8 },
              if x / 8 == 3 { (1 << (7 - (x % 8))) as u8 } else { 0u8 },
              if x / 8 == 4 { (1 << (7 - (x % 8))) as u8 } else { 0u8 },
              if x / 8 == 5 { (1 << (7 - (x % 8))) as u8 } else { 0u8 },
              if x / 8 == 6 { (1 << (7 - (x % 8))) as u8 } else { 0u8 },
              if x / 8 == 7 { (1 << (7 - (x % 8))) as u8 } else { 0u8 },
            ],
          ))
        } else {
          None
        }
      });
    }
  }

  #[test]
  fn boundary_aligned_2_byte_signal_little_endian() {
    one_signal_test(
      0,
      16,
      Endianess::LittleEndian,
      false,
      |i: u64| -> Option<(Number, Vec<u8>)> {
        if i <= 0xFFFFu64 {
          Some((number_from_u64(i), encode_little_endian_signal(0, 16, i, 4)))
        } else {
          None
        }
      },
    );
  }

  #[test]
  fn boundary_aligned_12_bit_signal_little_endian() {
    one_signal_test(
      0,
      12,
      Endianess::LittleEndian,
      false,
      |i: u64| -> Option<(Number, Vec<u8>)> {
        if i <= 0x0FFFu64 {
          Some((number_from_u64(i), encode_little_endian_signal(0, 12, i, 3)))
        } else {
          None
        }
      },
    );
  }

  #[test]
  fn boundary_unaligned_2_byte_signal_little_endian() {
    one_signal_test(
      4,
      16,
      Endianess::LittleEndian,
      false,
      |i: u64| -> Option<(Number, Vec<u8>)> {
        if i <= 0xFFFFu64 {
          Some((number_from_u64(i), encode_little_endian_signal(4, 16, i, 4)))
        } else {
          None
        }
      },
    );
  }
}
