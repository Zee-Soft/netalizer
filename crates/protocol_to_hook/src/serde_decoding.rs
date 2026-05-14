//! Serde types mirroring the ANDF YAML structure.
//!
//! The key design choice is `DecodingSchema` as an **untagged enum**: serde tries
//! `Field` first (which requires a `type` key), then falls back to `Variable`.
//! This lets simple fields omit `type` in YAML while structured fields declare it.

use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::Arc};

/// Root of a parsed ANDF YAML file. Contains one or more hook registrations.
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Protocol {
  #[serde(default)]
  pub hooks: Vec<HookLister>,
  #[serde(default)]
  pub derived_messages: Vec<DerivedMessageLister>,
}

impl Protocol {
  /// Returns the lowercased top-level decoding tags of every hook whose decoding
  /// root (Group or Variable) is marked `hidden: true`. Used by the runtime to
  /// filter decoded messages whose top-level protocol tag matches one of these
  /// entries.
  pub fn hidden_protocol_tags(&self) -> Vec<String> {
    self
      .hooks
      .iter()
      .filter(|h| is_decoding_hidden(&h.decoding))
      .filter_map(|h| top_level_tag(&h.decoding))
      .map(|tag| tag.to_lowercase())
      .collect()
  }
}

/// Returns `true` when the decoding root is flagged hidden (on its Group or Variable).
fn is_decoding_hidden(schema: &DecodingSchema) -> bool {
  match schema {
    DecodingSchema::Variable(v) => v.hidden.unwrap_or(false),
    DecodingSchema::Field(Field::Group(g)) => g.hidden.unwrap_or(false),
    DecodingSchema::Field(_) => false,
  }
}

/// Extracts the top-level `tag` from a decoding root, if it has one.
/// Used to derive a stable identifier for a hidden decoding.
fn top_level_tag(schema: &DecodingSchema) -> Option<String> {
  match schema {
    DecodingSchema::Variable(v) => v.tag.clone(),
    DecodingSchema::Field(Field::Group(g)) => g.tag.clone(),
    // Other Field variants (Hook, Switch, ElseIf, Lua, DerivedMessage) do not
    // expose a single tag that scopes their child variables.
    DecodingSchema::Field(_) => None,
  }
}

/// A single hook registration: "when `expression` is true at `location`, apply `decoding`".
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HookLister {
  /// Activation condition (e.g. "eth.type == 0x0800"). Evaluated at parse time.
  pub expression: ExpressionValue,
  /// Tag path of the hook attachment point (e.g. "eth.payload").
  pub location: String,
  /// The decoding to apply — either an inline object or a string reference to `decodings`.
  pub decoding: Arc<DecodingSchema>,
}

/// A derived-message registration: when `expression` matches at `location`, run Lua-backed
/// buffer assembly and expose child fields parsed from the assembled buffer.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DerivedMessageLister {
  pub expression: ExpressionValue,
  pub location: String,
  pub init: String,
  pub lua: String,
  #[serde(skip, default)]
  pub entry_decoding: Option<Arc<DecodingSchema>>,
}

/// The central type: every YAML field deserializes into either a typed `Field` or a plain `Variable`.
///
/// Uses `#[serde(untagged)]` so serde tries `Field` first (requires `type` key in YAML),
/// then falls back to `Variable` (no `type` key needed). Order matters — Field must come first.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum DecodingSchema {
  /// Has a `type` key: group, hook, switch, or else_if
  Field(Field),
  /// No `type` key: simple binary variable (name, length, format, etc.)
  Variable(Variable),
}

/// Structured field types, discriminated by the YAML `type` key.
/// Uses `rename_all = "kebab-case"` so YAML `type: else_if` maps to `ElseIf`, etc.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Field {
  /// Container with child fields (`type: group`)
  Group(Group),
  /// Buffer-backed derived message assembly (`type: derived-message`)
  DerivedMessage(DerivedMessageField),
  /// Conditional chain — first child whose `enable` is truthy wins (`type: else_if`)
  ElseIf(ElseIf),
  /// Protocol extension point where child protocols attach (`type: hook`)
  Hook(Hook),
  /// Inline Lua-driven manual field assignment (`type: lua`)
  Lua(LuaField),
  /// Value-based dispatch — selects a child by matching `switch` expression (`type: switch`)
  Switch(Switch),
}

/// An expression value from YAML — can be a string expression, integer literal, or float literal.
/// Untagged so YAML `42` deserializes as Integer, `3.14` as Float, `"eth.type == 0x0800"` as String.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ExpressionValue {
  String(String),
  Integer(u64),
  Float(f64),
}

/// State variable for `for` loops — tracks a counter across iterations.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoopState {
  pub key: Arc<String>,
  pub initial: Arc<ExpressionValue>,
  pub increment: Arc<ExpressionValue>,
}

/// Loop types for the `recursion` property on groups.
/// Discriminated by `type` in YAML (e.g. `recursion: { type: while, expression: ... }`).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Loop {
  /// Repeat while expression is truthy (checked before each iteration)
  While { expression: ExpressionValue },
  /// Execute once, then repeat while truthy (checked after each iteration)
  DoWhile { expression: ExpressionValue },
  /// Loop with explicit state counters; expression = iteration count
  For {
    states: Vec<LoopState>,
    expression: ExpressionValue,
  },
  /// Repeat a fixed number of times (expression evaluated once)
  Count { expression: ExpressionValue },
}

/// A group field (`type: group`) — container with nested child fields.
/// Groups don't consume bits themselves; their children do.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Group {
  pub name: Option<String>,
  pub short_name: Option<String>,
  pub long_name: Option<String>,
  /// Programmatic identifier. Forms part of the dot-separated tag path.
  pub tag: Option<String>,
  /// Reference to a named decoding to inline (type reuse).
  pub extend: Option<String>,
  /// Display format applied to the synthetic group value.
  pub format: Option<String>,
  /// Alternative absolute tag paths for cross-protocol references.
  pub aliases: Option<Vec<String>>,
  /// Explicit bit offset — makes this an overlay group (does not advance buffer).
  pub start: Option<ExpressionValue>,
  /// Nested child fields, parsed sequentially.
  pub fields: Vec<Arc<DecodingSchema>>,
  /// Guard condition — group is only parsed when this evaluates to truthy.
  pub enable: Option<ExpressionValue>,
  /// Loop configuration — causes the group to repeat (while, do_while, count, for).
  pub recursion: Option<Loop>,
  /// When `true` and this group is the root of a hook's decoding, messages
  /// produced by that hook are filtered from user-facing surfaces. Only
  /// meaningful on a decoding root.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub hidden: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Endianess {
  Little,
  Big,
}

/// A simple binary variable — reads a fixed or dynamic number of bits from the buffer.
/// This is the fallback when YAML has no `type` key (most common field type).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Variable {
  pub name: Option<String>,
  pub short_name: Option<String>,
  pub long_name: Option<String>,
  /// Programmatic identifier. If absent, derived from `name` (lowercase, spaces removed).
  pub tag: Option<String>,
  /// Alternative absolute tag paths (e.g. `["ip.proto"]`).
  pub aliases: Option<Vec<String>>,
  /// Reference to a named decoding to inherit properties from.
  pub extend: Option<String>,
  /// Display format: "decimal", "hex", "hex_decimal", "mac_address", "boolean".
  pub format: Option<String>,
  /// Size in bits. Can be constant or expression (e.g. `"^.data_length * 8"`).
  pub length: Option<ExpressionValue>,
  pub value: Option<ExpressionValue>,
  /// Enumerated value→name mappings for human-readable display.
  pub states: Option<Vec<State>>,
  /// Explicit bit offset — creates an overlay field that doesn't advance the buffer.
  pub start: Option<ExpressionValue>,
  /// Guard condition — field only parsed when truthy.
  pub enable: Option<ExpressionValue>,
  /// Whether to include in summary output.
  pub summary: Option<bool>,
  /// Byte order: big (default) or little.
  pub endian: Option<Endianess>,
  /// When `true` and this variable is the root of a hook's decoding, messages
  /// produced by that hook are filtered from user-facing surfaces. Only
  /// meaningful on a decoding root.
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub hidden: Option<bool>,
}

/// A named constant for a field value (e.g. protocol number 6 = "TCP").
/// States with a `tag` can be referenced in expressions via `#tag_name`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct State {
  /// Display name (e.g. "TCP")
  pub name: String,
  /// Optional identifier for `#` references in expressions (e.g. "Ethercat_CMD_APRD")
  pub tag: Option<String>,
  pub description: Option<String>,
  /// Exact match value. Mutually exclusive with start/end range.
  pub value: Option<u64>,
  /// Range start (inclusive). Used with `end` for value ranges.
  pub start: Option<u64>,
  /// Range end (inclusive). Used with `start` for value ranges.
  pub end: Option<u64>,
}

/// A hook field (`type: hook`) — protocol extension point where child protocols attach.
/// The parser checks all registered hooks for this location when it reaches this field.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Hook {
  pub name: Option<String>,
  pub short_name: Option<String>,
  pub long_name: Option<String>,
  pub tag: Option<String>,
  /// Alternative tag paths so child protocols can attach via alias (e.g. `eth.payload`).
  pub aliases: Option<Vec<String>>,
  /// Bit length of the hook's payload area.
  pub length: Option<ExpressionValue>,
  pub enable: Option<ExpressionValue>,
  /// Child fields within the hook. `#[serde(default)]` is critical: YAML hook fields
  /// often omit `fields`, and without this, serde would fail to deserialize Hook,
  /// causing the untagged enum to fall through to Variable (losing the hook semantics).
  #[serde(default)]
  pub fields: Vec<Arc<DecodingSchema>>,
}

/// Lua field (`type: lua`) — executes an inline Lua script and emits manually assigned child fields.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LuaField {
  pub name: Option<String>,
  pub short_name: Option<String>,
  pub long_name: Option<String>,
  pub tag: Option<String>,
  pub aliases: Option<Vec<String>>,
  pub lua: String,
  #[serde(default)]
  pub fields: Vec<Arc<DecodingSchema>>,
}

/// Derived-message field (`type: derived-message`) — assembles a new buffer and decodes child fields from it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DerivedMessageField {
  pub name: Option<String>,
  pub short_name: Option<String>,
  pub long_name: Option<String>,
  pub tag: Option<String>,
  pub aliases: Option<Vec<String>>,
  pub lua: String,
  #[serde(default)]
  pub fields: Vec<Arc<DecodingSchema>>,
}

/// Switch field (`type: switch`) — value-based dispatch.
/// Evaluates `expression`, then selects the matching case to decode.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Switch {
  /// Discriminator expression (e.g. `^.Type`).
  pub expression: ExpressionValue,
  /// Map of value → decoding. Only the matching case is parsed.
  pub cases: HashMap<i64, Arc<DecodingSchema>>,
}

/// Conditional chain (`type: else_if`) — evaluates children in order,
/// parses only the first whose `enable` is truthy. Produces if/else-if/else logic.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ElseIf {
  pub expressions: Vec<IfExpression>,
}

/// One branch of an else-if chain.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IfExpression {
  /// Guard condition for this branch.
  pub expression: ExpressionValue,
  /// Decoding to apply if this branch's expression is truthy.
  pub decoding: Arc<DecodingSchema>,
}
