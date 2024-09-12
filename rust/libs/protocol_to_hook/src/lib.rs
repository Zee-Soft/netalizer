use std::sync::Arc;

use binary_parser::{Hook, SchemaInitializer, Tag, VariableSchema, VariableSchemaInitializer};
use expression_parser::gen_expression;
use segment_gen::gen_schema_from_protocol;
pub use serde_decoding::{
  DecodingSchema, Endianess, ExpressionValue, Field, Group, HookLister, Loop, LoopState, Protocol,
  State, Variable,
};
use state_extractor::extract_state_from_file;

mod expression_parser;
mod segment_gen;
mod serde_decoding;
mod state_extractor;
mod traits;
mod variable_selector;
mod variables;

use anyhow::{Context, Result};

pub fn gen_hook_from_protocol(protocol: Protocol) -> Result<Vec<Hook>> {
  let states = extract_state_from_file(&protocol);
  let hooks = protocol.hooks.clone();
  Ok(
    hooks
      .iter()
      .map(|x| -> Result<Hook> {
        let segment = gen_schema_from_protocol(&x.decoding, &states).context("No segment found")?;
        let hook = Hook::new(
          Arc::new(VariableSchemaInitializer::new(segment.clone())?),
          Arc::new(gen_expression(&x.expression, &states, "")),
          Tag::get_tag(x.location.as_str()),
        );
        Ok(hook)
      })
      .collect::<Result<Vec<Hook>>>()?,
  )
}
