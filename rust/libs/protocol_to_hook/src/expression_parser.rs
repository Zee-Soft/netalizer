use std::collections::HashMap;

use crate::serde_decoding::ExpressionValue;
use binary_parser::Expression;

pub fn gen_expression_option(
  expression: &Option<ExpressionValue>,
  states: &HashMap<String, u64>,
  variable_tag: &str,
) -> Expression {
  expression.as_ref().map_or(Expression::Constant(0.0), |f| {
    gen_expression(f, states, variable_tag)
  })
}

pub fn gen_expression(
  expression: &ExpressionValue,
  states: &HashMap<String, u64>,
  variable_tag: &str,
) -> Expression {
  match expression {
    ExpressionValue::Float(float) => Expression::Constant(float.clone()),
    ExpressionValue::Integer(int) => Expression::Constant(int.clone() as f64),
    ExpressionValue::String(string) => Expression::from(string.as_str(), states, variable_tag),
  }
}
