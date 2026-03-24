# protocol_to_hook

Transforms ANDF protocol definitions (YAML) into executable `binary_parser` hook objects. This is the bridge between the human-authored protocol descriptions and the runtime binary parser engine.

Network protocols are layered — Ethernet wraps IPv4, which wraps UDP, which wraps DHCP, and so on. Each layer needs to know how to identify and hand off to the next layer. In the ANDF system, each protocol is described declaratively in YAML (field layouts, conditional logic, hooks into child protocols), and `protocol_to_hook` compiles those descriptions into a runtime representation that `binary_parser` can execute against raw bytes. The result is a chain of hooks: each hook has a trigger expression (e.g., "the EtherType field equals 0x0800") and a schema tree that tells the parser how to extract fields and navigate the protocol's structure.

## High-Level Pipeline

```mermaid
flowchart LR
  A["YAML File\n(Protocol)"] -->|serde_yaml| B["Protocol\nstruct"]
  B --> C["extract_state_from_file"]
  C --> D["HashMap&lt;String, u64&gt;\n(state tags)"]
  B --> E["gen_hook_from_protocol"]
  D --> E
  E --> F["Vec&lt;Hook&gt;\n(binary_parser)"]
```

A single call to `gen_hook_from_protocol(protocol)` runs the entire pipeline and returns hooks ready for the binary parser:

```rust
use protocol_to_hook::{Protocol, gen_hook_from_protocol};

let yaml = std::fs::read_to_string("ethernet.yml")?;
let protocol: Protocol = serde_yaml::from_str(&yaml)?;
let hooks = gen_hook_from_protocol(protocol)?;
// hooks are Vec<binary_parser::Hook>
```

The caller is responsible for loading and deserializing the YAML file. This crate does not handle file I/O — it only transforms the in-memory `Protocol` struct. In practice, a higher-level application (like `file_reader` or `message_parser`) loads multiple YAML files, calls `gen_hook_from_protocol` on each, and registers all the returned hooks with a single `binary_parser` instance. The parser then uses hook expressions to decide which protocol to invoke at each layer boundary.

## Architecture

The architecture follows a compiler-like pattern: parse (YAML → typed structs), analyze (extract states), and generate (build runtime schema). Each stage is handled by a separate module with a clear input/output contract. This separation means you can reason about deserialization bugs independently from expression compilation bugs or schema generation bugs.

```mermaid
flowchart TB
  subgraph Input
    YAML["ANDF YAML"]
  end

  subgraph serde_decoding["serde_decoding.rs"]
    Protocol
    HookLister
    DecodingSchema
    Field
    Variable
    ExpressionValue
  end

  subgraph state_extractor["state_extractor.rs"]
    extract["extract_state_from_file()"]
    states["HashMap&lt;String, u64&gt;"]
  end

  subgraph expression_parser["expression_parser.rs"]
    gen_expr["gen_expression()"]
    tokenize["Regex tokenizer"]
    rec_parse["Recursive descent parser"]
  end

  subgraph segment_gen["segment_gen/"]
    gen_schema["gen_schema_from_protocol()"]
    BuildNS["BuildNextSegment tree"]
    builder["build_segment_to_next_segment()"]
  end

  subgraph variables["variables/"]
    RawVar["RawEditableVariable"]
    EditGrp["EditableGroup"]
    NumVar["Numeric"]
    StateVar["StateEncoded"]
  end

  subgraph Output
    Hook["binary_parser::Hook"]
    NextSeg["NextSegment"]
    Expression["Expression"]
  end

  YAML -->|"serde_yaml::from_str"| Protocol
  Protocol --> extract --> states
  Protocol --> gen_schema
  states --> gen_expr
  states --> gen_schema
  gen_expr --> tokenize --> rec_parse --> Expression
  gen_schema --> BuildNS --> builder --> NextSeg
  gen_schema --> RawVar & EditGrp
  NextSeg --> Hook
  Expression --> Hook
```

## Module Reference

### `serde_decoding` — YAML Deserialization

Defines the Rust types that mirror the ANDF YAML structure. The YAML is deserialized directly into these types via serde.

The central challenge here is that ANDF YAML is polymorphic — the same list of `fields` can contain simple variables (just a name and length), groups (containers with nested children), hooks (handoff points to child protocols), switches, and conditional blocks. Serde needs to distinguish between these at deserialization time without requiring the YAML author to add Rust-specific type markers. The solution uses a two-level enum strategy described below.

```mermaid
classDiagram
  class Protocol {
    +hooks: Vec~HookLister~
  }

  class HookLister {
    +expression: ExpressionValue
    +location: String
    +decoding: Arc~DecodingSchema~
  }

  class ExpressionValue {
    <<enum untagged>>
    String(String)
    Integer(u64)
    Float(f64)
  }

  class DecodingSchema {
    <<enum untagged>>
    Field(Field)
    Variable(Variable)
  }

  class Field {
    <<enum tagged "type">>
    Group(Group)
    ElseIf(ElseIf)
    Hook(Hook)
    Switch(Switch)
  }

  class Variable {
    +name: Option~String~
    +tag: Option~String~
    +aliases: Option~Vec~String~~
    +length: Option~ExpressionValue~
    +start: Option~ExpressionValue~
    +enable: Option~ExpressionValue~
    +format: Option~String~
    +endian: Option~Endianess~
    +states: Option~Vec~State~~
    +extend: Option~String~
    +summary: Option~bool~
  }

  class Group {
    +name: Option~String~
    +tag: Option~String~
    +aliases: Option~Vec~String~~
    +fields: Vec~Arc~DecodingSchema~~
    +start: Option~ExpressionValue~
    +enable: Option~ExpressionValue~
    +recursion: Option~Loop~
    +extend: Option~String~
  }

  class Hook {
    +name: Option~String~
    +tag: Option~String~
    +aliases: Option~Vec~String~~
    +length: Option~ExpressionValue~
    +fields: Vec~Arc~DecodingSchema~~
  }

  class State {
    +name: String
    +tag: Option~String~
    +value: Option~u64~
    +start: Option~u64~
    +end: Option~u64~
  }

  Protocol --> HookLister
  HookLister --> ExpressionValue
  HookLister --> DecodingSchema
  DecodingSchema --> Field
  DecodingSchema --> Variable
  Field --> Group
  Field --> Hook
  Variable --> State
  Group --> DecodingSchema
```

#### The Untagged Enum Design

`DecodingSchema` uses `#[serde(untagged)]` — serde tries `Field` first, then `Variable`:

```mermaid
flowchart TD
  YAML["YAML object"] --> TryField{"Has 'type' key?"}
  TryField -->|"Yes: group/hook/switch/else_if"| Field["DecodingSchema::Field"]
  TryField -->|"No"| Var["DecodingSchema::Variable"]
```

`Field` uses `#[serde(tag = "type")]` internally, so: `type: group` → `Field::Group`, `type: hook` → `Field::Hook`, `type: switch` → `Field::Switch`, `type: else_if` → `Field::ElseIf`.

If no `type` key exists, the YAML is deserialized as a `Variable` (simple binary field).

This design is elegant but has a subtle pitfall: since `Variable` is the fallback, **any malformed `Field` silently deserializes as a `Variable` instead of producing an error.** For example, if you write `type: gruop` (a typo), serde won't complain — it will fail the `Field` match, fall through to `Variable`, and silently succeed because `Variable` ignores unknown keys. The symptom is that nested fields disappear and the parser produces fewer variable instances than expected. This was a real bug encountered during development: forgetting `type: group` on container elements caused their children to vanish.

Another important detail: the `Hook` struct's `fields` attribute uses `#[serde(default)]` so that hooks without inline decoding fields (i.e., hooks that reference an external decoding) don't fail deserialization. Without this annotation, a missing `fields` key causes the entire `Hook` deserialization to fail, which — due to the untagged fallback — silently converts the hook into a `Variable`.

### `state_extractor` — State Tag Collection

Recursively walks the entire `Protocol` tree and collects all state `tag → value` mappings into a single `HashMap<String, u64>`. These are used to resolve `#StateName` references in expressions.

States are ANDF's mechanism for named constants — they let protocol authors write readable expressions like `^.cmd == #Ethercat_CMD_APRD` instead of magic numbers like `^.cmd == 1`. The state extractor runs as a pre-pass before any expression compilation because expressions need the full state map available at parse time. It walks every decoding in every hook, recursing into groups and their children, collecting every `State` struct's tag/value pair.

```mermaid
flowchart TD
  P["Protocol"] --> H1["Hook 1 → decoding"]
  P --> H2["Hook 2 → decoding"]
  H1 --> R1["Recurse DecodingSchema"]
  H2 --> R2["Recurse DecodingSchema"]
  R1 --> S{"Variable with states?"}
  R2 --> S
  S -->|"Yes"| C["Collect tag → value"]
  S -->|"No"| D["Recurse into children"]
  C --> HM["HashMap&lt;String, u64&gt;"]
  D --> S
```

Example: a state `{ name: APRD, tag: Ethercat_CMD_APRD, value: 1 }` becomes `"Ethercat_CMD_APRD" → 1` in the map. Then the expression `^.cmd == #Ethercat_CMD_APRD` resolves `#Ethercat_CMD_APRD` to `1`.

Note that states are scoped per-file, not globally. Each YAML file's states are extracted independently. If two protocols both define states, they each produce their own map. State names should be globally unique by convention (typically prefixed with the protocol name) to avoid collisions when multiple protocols are loaded into the same parser.

### `expression_parser` — Expression Compilation

Converts ANDF expression strings into `binary_parser::Expression` objects (reverse Polish notation token arrays).

Expressions appear throughout ANDF — in hook triggers (`eth.type == 0x0800`), field lengths (`^.hdr_len * 8 - 160`), conditional enables (`^.version == 4`), and switch dispatchers. They support arithmetic, comparison, logical, and bitwise operators, plus variable references and named constants. The expression parser compiles these from human-readable infix strings into postfix (RPN) token arrays that the binary parser can efficiently evaluate at runtime using a simple stack machine.

The compilation has two phases: **tokenization** (regex-based, splits the string into meaningful tokens) and **parsing** (recursive descent, handles operator precedence and parentheses to produce the correct postfix order).

```mermaid
flowchart LR
  subgraph Input
    EV["ExpressionValue"]
  end

  subgraph Tokenization
    R["Regex match_all"] --> Tokens["Token strings"]
  end

  subgraph Parsing
    Tokens --> RP["rec_expression()\nRecursive descent"]
    RP --> TFS["token_from_str()\nMap to binary_parser Token"]
  end

  subgraph Output
    TFS --> Expr["Expression\n(Vec of Tokens)"]
  end

  EV -->|"String"| R
  EV -->|"Integer"| Const1["Constant(n)"]
  EV -->|"Float"| Const2["Constant(n)"]
```

#### Tokenization Rules

The regex tokenizer handles these patterns (in priority order). **Order matters** — the regex uses alternation (`|`), and the first matching branch wins. Hex literals (`0x...`) must appear before decimal numbers, otherwise `0x0800` would tokenize as `0`, `x`, `0800` instead of a single value `2048`. This was a real bug that was caught and fixed during development.

| Pattern | Example | Token |
|---------|---------|-------|
| Hex literal | `0x0800` | `Constant(2048.0)` |
| Binary literal | `0b1010` | `Constant(10.0)` |
| Octal literal | `0o17` | `Constant(15.0)` |
| Decimal | `42`, `3.14` | `Constant(42.0)` |
| State ref | `#Ethercat_CMD_APRD` | `Constant(1.0)` (looked up in states map) |
| Operators | `+`, `-`, `*`, `/`, `**` | `Operator(Add/Sub/Mul/Div/Pow)` |
| Comparison | `==`, `!=`, `>`, `<`, `>=`, `<=` | `Operator(Eq/Ne/Gt/Lt/Gte/Lte)` |
| Logical | `&&`, `\|\|` | `Operator(And/Or)` |
| Bitwise | `&`, `\|`, `^`, `<<`, `>>` | `Operator(BitAnd/BitOr/Xor/Shl/Shr)` |
| Functions | `min`, `max` | `Function(Min/Max)` |
| Caret ref | `^.field` | `Variable(tag)` — resolves by walking up scope |
| Dot ref | `.field` | `Variable(tag)` — current scope |
| Absolute ref | `eth.type` | `Variable(tag)` |
| Suffix | `var:length`, `var:start`, `var:end` | `Variable(tag, VariableType)` |
| Parens | `(`, `)` | Recursive sub-expression |

#### Caret (`^.`) Resolution

`^.field` references are resolved relative to the current tag path. This allows fields within a protocol to reference sibling fields without knowing their full absolute path — essential because the same protocol definition might be embedded at different nesting depths depending on the encapsulation chain. Each caret pops one segment off the current path, so `^.^.field` goes up two levels:

```
Current path: "ipv4.flags"
Expression:   "^.hdr_len"
Resolved:     "ipv4.hdr_len"     (pop "flags", append "hdr_len")

Expression:   "^.^.frame_type"
Resolved:     "frame_type"       (pop "flags", pop "ipv4", append "frame_type")
```

The resolution happens at compile time (during `gen_hook_from_protocol`), not at runtime. The resulting `Expression` contains fully-qualified variable tags, so the parser doesn't need to know about path scoping at all.

### `segment_gen` — Schema Generation

The main transformation engine. Converts the `DecodingSchema` tree into a `BuildNextSegment` tree (mutable, under construction), then freezes it into `NextSegment` (immutable, for the parser).

This is where the conceptual translation happens: ANDF describes protocols as a flat list of fields with properties, but the binary parser needs an execution graph — a linked chain of nodes that tells it what to read next, what decisions to make, and where to hand off to child protocols. The `segment_gen` module bridges this gap by walking the ANDF tree and emitting the appropriate `BuildNextSegment` nodes.

The two-phase design (mutable build → immutable freeze) exists because during construction, elements may need to be modified retroactively. For example, batch-collecting adjacent simple variables into a single `Schema` node requires knowing what comes next. `RwLock` wrappers on the build-phase nodes allow this flexibility. Once the tree is fully constructed, it's frozen into `Arc`-wrapped immutable `NextSegment` nodes that the parser can traverse safely from multiple threads.

```mermaid
flowchart TB
  subgraph Phase1["Phase 1: Build"]
    DS["DecodingSchema tree"] --> RSM["get_segment_recur_multi()\n(process fields in reverse)"]
    RSM --> RSS["get_segment_recur_single()\n(per-element dispatch)"]
    RSS --> BNS["BuildNextSegment tree\n(RwLock-wrapped)"]
  end

  subgraph Phase2["Phase 2: Freeze"]
    BNS --> BTSNS["build_segment_to_next_segment()"]
    BTSNS --> NS["NextSegment\n(immutable, Arc-wrapped)"]
  end
```

#### BuildNextSegment Variants

```mermaid
classDiagram
  class BuildNextSegment {
    <<enum>>
  }
  class Schema {
    schema: Vec~SchemaVar~
    next_segment: Option
  }
  class If {
    expression: Arc~Expression~
    if_true_segment: Arc
    if_false_segment: Option~Arc~
  }
  class Switch {
    expression: Arc~Expression~
    cases: HashMap~i64, Option~Arc~~
    default: Option~Arc~
  }
  class Loop {
    condition: Arc~Expression~
    if_continue_segment: Arc
    if_break_segment: Option~Arc~
    loop_states: Vec~LoopState~
  }
  class HookNode["Hook"] {
    hook: Arc~Tag~
    aliases: Vec~Arc~Tag~~
    variable: Arc~dyn EditableVariable~
    next_segment: Option
  }
  class GroupStart {
    group: Arc~dyn EditableVariable~
    next_segment: Arc
  }
  class GroupEnd {
    next_segment: Option
  }

  BuildNextSegment --> Schema
  BuildNextSegment --> If
  BuildNextSegment --> Switch
  BuildNextSegment --> Loop
  BuildNextSegment --> HookNode
  BuildNextSegment --> GroupStart
  BuildNextSegment --> GroupEnd
```

#### Reverse-Order Processing

Fields are processed in **reverse order** to build a linked list from tail to head. This is a common functional programming pattern for constructing singly-linked lists — you start with the last element (which has no successor) and prepend elements one at a time, each pointing to the previously built chain. This avoids the need for a second pass to wire up the `next_segment` pointers.

Adjacent simple variables (those with constant start, constant length, and no enable condition) are batched into a single `Schema` node for efficiency. Instead of creating one node per field, they're collected into a `Vec<SchemaVar>` inside one node. This reduces the number of linked-list hops during parsing and keeps the schema compact:

```mermaid
flowchart LR
  subgraph "YAML fields (forward order)"
    F1["Version\nlength: 8"] --> F2["Flags\ntype: group"] --> F3["Protocol\nlength: 8"] --> F4["Payload\ntype: hook"]
  end

  subgraph "BuildNextSegment chain (built tail-first)"
    S1["Schema\n[Version]"] --> GS["GroupStart\n(Flags)"] --> GE["GroupEnd"] --> S2["Schema\n[Protocol]"] --> H["Hook\n(Payload)"]
  end
```

#### Static vs Dynamic Variable Decision

Each variable is classified based on whether its properties (start, length, enable) are known at compile time or depend on runtime values. This classification drives the entire structure of the generated schema:

```mermaid
flowchart TD
  V["Variable"] --> HasStart{"start is\nVariable expr?"}
  HasStart -->|Yes| DynStart["Insert Schema break\n(dynamic start)"]
  HasStart -->|No| HasLen{"length is\nVariable expr?"}
  HasLen -->|Yes| DynLen["Schema entry\nchange_buffer_position=true"]
  HasLen -->|No| HasEnable{"enable is\nVariable expr?"}
  HasEnable -->|Yes| Wrap["Wrap in If node"]
  HasEnable -->|No| Static["Static schema entry\noverlay if has start"]
```

- **Static**: All expressions are constants. Batched into a `Schema` node with other statics. This is the fast path — the parser reads a block of fields in one shot without decision-making.
- **Dynamic start**: The variable's position depends on a runtime value (e.g., a payload starts at byte `^.hdr_len * 4`). Forces a schema break because the parser must evaluate the expression to know where to read. The variable gets its own node in the chain.
- **Dynamic length**: Position is known but length is runtime (e.g., a string field whose length is specified in a preceding field). Still in the same schema but marked `change_buffer_position=true` so the parser advances the read cursor by the evaluated length rather than a constant.
- **Conditional**: Wrapped in an `If` node with the enable expression. The parser evaluates the condition and either processes the field or skips to the `if_false_segment` path.

The key insight is that most protocol fields are static — fixed position, fixed size, always present. By batching these into schema nodes, the common case is fast. Dynamic fields force breaks in the chain, but these are typically few (usually just payload/length fields).

### `segment_builder` — Build → Freeze

Converts `BuildNextSegment` (mutable, `RwLock`-wrapped) into `NextSegment` (immutable, `Arc`-wrapped).

This is the final compilation step. The mutable build tree has served its purpose — all variables are placed, all next-segment pointers are wired up, all groups are closed. Now the tree needs to be hardened into an immutable form that the parser can safely share and traverse.

The key operation is **Schema flattening**: `SchemaVar` entries are converted into `StaticSchema` objects with calculated bit offsets. During the build phase, variables are stored without absolute offsets — they know their own length but not their position within the schema. The flattening pass walks the schema entries and accumulates bit offsets, assigning each variable its final position. Variables with `change_buffer_position=true` advance the accumulator; overlay variables (those with an explicit `start`) get positioned at offset 0 and don't advance the cursor.

```mermaid
flowchart TD
  SV["Vec&lt;SchemaVar&gt;"] --> Fold["Fold in reverse order"]
  Fold --> Check{"change_buffer_position?"}
  Check -->|"true"| Advance["Add to offset accumulator\nvariable.as_arc_variable(offset)"]
  Check -->|"false"| Overlay["Overlay at position 0\nvariable.as_arc_variable(0)"]
  Advance --> SSB["StaticSchemaBuilder"]
  Overlay --> SSB
  SSB --> VS["VariableSchema\n(binary_parser)"]
```

### `variables` — Variable Type Implementations

The variable system uses a two-tier design: **editable variables** (used during schema construction) and **frozen variables** (used at parse time). This separation exists because during construction, a variable's start offset isn't known yet — it depends on which other variables precede it and how they're batched into schema nodes. The `EditableVariable` trait provides a `get_length()` method (needed during construction to accumulate offsets) and an `as_arc_variable(offset)` method that produces the final immutable variable with its absolute bit offset baked in.

This mutable→immutable bridge pattern ensures that once schema construction is complete, the runtime parser operates on a fully resolved, thread-safe, immutable data structure with no remaining unknowns.

```mermaid
classDiagram
  class EditableVariable {
    <<trait>>
    +get_length() Arc~Expression~
    +as_arc_variable(offset: Expression) Arc~dyn Variable~
  }

  class RawEditableVariable {
    +tags: Arc~Vec~Arc~Tag~~~
    +endianess: Endianess
    +start: Arc~Mutex~Expression~~
    +length: Arc~Expression~
  }

  class EditableGroup {
    +tags: Arc~Vec~Arc~Tag~~~
    +endianess: Endianess
    +variables: Arc~Vec~Arc~dyn Variable~~~
    +start: Arc~Mutex~Expression~~
    +length: Arc~Expression~
  }

  class Variable {
    <<trait, binary_parser>>
    +get_start() Arc~Expression~
    +get_length() Arc~Expression~
    +get_tags() Arc~Vec~Arc~Tag~~~
    +get_value(inst) Option~f64~
    +get_value_as_string(inst) Option~String~
  }

  class RawVariable {
    tags, endianess, start, length
  }

  class Group {
    tags, endianess, variables, start, length
  }

  class Numeric {
    tags, endianess, start, length
    +offset: f64
    +multiplier: f64
  }

  class StateEncoded {
    tags, endianess, start, length
    +states: HashMap~u64, String~
  }

  EditableVariable <|.. RawEditableVariable
  EditableVariable <|.. EditableGroup
  Variable <|.. RawVariable
  Variable <|.. Group
  Variable <|.. Numeric
  Variable <|.. StateEncoded
  RawEditableVariable ..> RawVariable : "as_arc_variable()"
  EditableGroup ..> Group : "as_arc_variable()"
```

| Type | Purpose | `get_value_as_string` behavior |
|------|---------|-------------------------------|
| `RawVariable` | Basic integer field | Returns raw numeric value |
| `Group` | Container with children | Returns raw value of the group's bits |
| `Numeric` | Scaled/offset value | Returns `raw * multiplier + offset` (useful for fields like temperature sensors where the raw integer maps to a physical unit) |
| `StateEncoded` | Enumerated field | Looks up value in states map, returns name (e.g., raw value `6` → `"TCP"` for IP protocol fields) |

The `Group` type deserves special attention: it's both a container (it has child variables) and a variable itself (it occupies bits in the buffer). This duality means a group like "IPv4 Flags" can be displayed as a single value while also expanding to show its individual flag bits.

### `variable_selector` — Tag Path Construction

Utility functions for building hierarchical tag paths and resolving names to tags.

Tags are the fundamental addressing mechanism in the parsed output — every variable instance is identified by its tag, and expressions reference variables by tag path. Getting tag construction right is critical because a wrong tag means expressions can't find their operands, hooks can't locate their insertion points, and the output variable tree becomes disconnected.

The tag derivation logic is simple: if an explicit `tag` is provided in the YAML, use it; otherwise, take the `name`, lowercase it, and replace spaces with underscores. The full path is then constructed by joining the parent's tag path with the derived tag using a dot separator (e.g., parent `"ipv4"` + tag `"hdr_len"` → `"ipv4.hdr_len"`).

```mermaid
flowchart LR
  subgraph TagDerivation
    N["name: 'Header Length'"] --> GTS["get_tag_string()"]
    T["tag: 'hdr_len'"] --> GTS
    GTS --> Tag["'hdr_len'"]
  end

  subgraph PathBuilding
    Tag --> GFPT["get_full_path_tag()"]
    TP["tag_path: 'ipv4'"] --> GFPT
    GFPT --> Full["Tag('ipv4.hdr_len')"]
  end
```

Tag derivation: uses explicit `tag` if present, otherwise lowercases `name` and replaces spaces with underscores.

Aliases provide alternative tag paths for the same variable. When a hook declares `aliases: [ip.proto]`, the binary parser registers an additional lookup so that both the canonical path (`ipv4.protocol`) and the alias (`ip.proto`) resolve to the same variable instance at runtime. This is important for cross-protocol references — an IPv4 YAML file might refer to a field using a different naming convention than what the UDP YAML expects.

## End-to-End Example

To tie everything together, here's a walkthrough of what happens when the pipeline processes a simple IPv4-like protocol. Each stage transforms the data into a form closer to what the binary parser needs:

```yaml
hooks:
  - expression: eth.type == 0x0800
    location: eth.payload
    decoding: Decoding
decodings:
  Decoding:
    tag: ipv4
    type: group
    fields:
      - name: Version
        length: 4
      - name: Protocol
        tag: proto
        aliases: [ip.proto]
        length: 8
      - name: Payload
        tag: payload
        type: hook
```

The pipeline produces:

1. **serde_decoding** parses the YAML into typed Rust structs. The `decodings.Decoding` block becomes a `Field::Group` because it has `type: group`. Its children become a mix of `Variable` (Version, Protocol) and `Field::Hook` (Payload).

2. **state_extractor** walks the tree and finds no state definitions, so the state map is empty.

3. **expression_parser** compiles `eth.type == 0x0800` into RPN tokens: `[Variable("eth.type"), Constant(2048.0), Operator(Eq)]`. The hex literal `0x0800` is converted to float `2048.0` at compile time.

4. **segment_gen** processes the group's fields in reverse order. `Payload` (a hook) becomes a `Hook` node. `Protocol` and `Version` are both simple static variables, so they're batched into a single `Schema` node. The chain is wrapped in `GroupStart`/`GroupEnd` nodes for the `ipv4` group.

5. **Output**: A `Hook` struct is returned with the compiled expression and a `VariableSchemaInitializer` containing the frozen `NextSegment` chain. When the binary parser encounters `eth.type == 0x0800` at runtime, it will invoke this hook's schema to parse the IPv4 header.

```mermaid
flowchart TB
  subgraph "1. serde_decoding"
    P["Protocol { hooks: [HookLister] }"]
    HL["HookLister {\n  expression: 'eth.type == 0x0800'\n  location: 'eth.payload'\n  decoding: Field::Group\n}"]
  end

  subgraph "2. state_extractor"
    SE["No states defined → empty HashMap"]
  end

  subgraph "3. expression_parser"
    EX["'eth.type == 0x0800'\n→ [Variable(eth.type), Constant(2048), Operator(Eq)]"]
  end

  subgraph "4. segment_gen"
    BNS["GroupStart(ipv4)\n → Schema([Version, Protocol])\n   → Hook(payload)\n     → GroupEnd"]
  end

  subgraph "5. Output"
    Hook["Hook {\n  initializer: VariableSchemaInitializer(NextSegment chain)\n  expression: Expression([eth.type, 2048, ==])\n}"]
  end

  P --> HL
  HL --> SE
  HL --> EX
  SE --> BNS
  EX --> Hook
  BNS --> Hook
```

## Dependencies

| Crate | Purpose |
|-------|---------|
| `binary_parser` | Runtime parser types: Hook, NextSegment, Expression, Variable, Tag |
| `serde` + `serde_yaml` | YAML deserialization with derive macros |
| `regex` | Expression tokenization |
| `anyhow` | Error propagation |
| `thiserror` | Error type definitions |

## Design Decisions & Pitfalls

### Why Reverse Polish Notation for Expressions?

RPN (postfix) evaluation requires only a simple stack and a linear scan — no recursion, no precedence handling at runtime. This makes expression evaluation in the binary parser extremely fast and allocation-free. The complexity of precedence parsing is paid once at compile time (in `expression_parser`) so the runtime parser stays lean.

### Why Two-Phase Build → Freeze?

The mutable build phase exists because schema construction isn't purely top-down. Adjacent static variables are batched together, group boundaries inject start/end nodes, and the reverse-order processing means each node needs to reference the "next" node that was built in the previous iteration. `RwLock` wrappers allow this flexibility during construction. Once complete, freezing into `Arc`-wrapped immutable nodes eliminates the locking overhead entirely and enables safe concurrent access during multi-threaded parsing.

### Why Are Tags Interned via `Tag::get_tag()`?

The `Tag` system uses an interning cache — identical tag strings share a single `Arc<Tag>` allocation. This matters because tags are compared frequently during parsing (every hook expression evaluation, every variable lookup). Interning means tag equality can be checked by pointer comparison rather than string comparison, and memory usage stays constant regardless of how many variable instances reference the same tag.

### Common Pitfalls

- **Missing `type: group`**: The most common YAML authoring error. Without it, a container element silently deserializes as a `Variable`, and all its children vanish. The symptom is fewer variable instances than expected in the parser output.
- **Hex literal tokenization order**: The regex tokenizer must try hex (`0x...`) before decimal, otherwise `0x0800` splits into three tokens.
- **Overlay variables and offset accumulation**: Variables with an explicit `start` (overlays) must not advance the offset accumulator during schema flattening. Only variables with `change_buffer_position=true` advance the cursor.
- **Expression variable name patterns**: The variable name regex must accept digits and underscores (e.g., `ipv4.hdr_len`), not just letters. A restrictive regex silently truncates variable names.
- **Buffer byte-alignment edge case**: When reading multi-byte values at byte-aligned positions, the bit mask must handle the `bit_start % 8 == 0` case correctly (mask should be `0xFF`, not `0`).
