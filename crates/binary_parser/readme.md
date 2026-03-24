# binary_parser

The runtime engine that parses raw binary data into structured, queryable variable instances. Given a byte buffer and a set of protocol schemas (compiled from ANDF YAML by `protocol_to_hook`), it walks the buffer bit-by-bit, evaluates expressions to resolve dynamic field positions and control flow, and produces a flat list of typed `VariableInstance` values.

This is the core of Netalizer's packet decoding pipeline — the part that actually reads bytes.

---

## Architecture

```mermaid
graph TD
    subgraph "Public API"
        Parser["Parser"]
        Buffer["Buffer"]
    end

    subgraph "Hook System"
        Hooks["Hooks (Registry)"]
        Hook["Hook"]
    end

    subgraph "Schema Layer"
        StaticSchema["StaticSchema"]
        VariableSchema["VariableSchema"]
        LuaSchema["LuaSchema (placeholder)"]
        NextSegment["NextSegment (control flow tree)"]
    end

    subgraph "Expression Engine"
        Expression["Expression"]
        ShuntingYard["Shunting Yard"]
        RPN["Reverse Polish Solver"]
        Token["Token"]
    end

    subgraph "Type System"
        Variable["Variable (trait)"]
        RawVariable["RawVariable"]
        VariableInstance["VariableInstance (trait)"]
        Instance["Instance"]
        GroupVariable["GroupVariable"]
    end

    subgraph "Runtime State"
        ParseState["ParseState"]
        Tag["Tag (interned)"]
    end

    Parser -->|"parse_buffer()"| ParseState
    Parser -->|"owns"| Hooks
    Hooks -->|"maps Tag →"| Hook
    Hook -->|"condition"| Expression
    Hook -->|"schema"| StaticSchema
    Hook -->|"schema"| VariableSchema

    VariableSchema -->|"walks"| NextSegment
    NextSegment -->|"If / Switch / Loop"| NextSegment
    NextSegment -->|"Hook lookup"| Hooks
    NextSegment -->|"Schema embed"| StaticSchema
    NextSegment -->|"GroupStart/End"| GroupVariable

    StaticSchema -->|"creates"| Instance
    Instance -->|"reads bits"| Buffer
    Instance -->|"evaluates start/length"| Expression

    Expression -->|"compile"| ShuntingYard
    ShuntingYard -->|"RPN tokens"| RPN
    RPN -->|"callbacks"| ParseState
    ParseState -->|"variable lookup"| VariableInstance
    ParseState -->|"bit extraction"| Buffer

    Tag -->|"intern key"| ParseState
    RawVariable -.->|"implements"| Variable
    Instance -.->|"implements"| VariableInstance
```

The architecture splits into six subsystems. The **Parser** is the entry point that owns the **Hook Registry** and creates **ParseState** for each buffer. Hooks dispatch to **Schemas** (Static for fixed layouts, Variable for dynamic control flow). Schemas create **Instances** by evaluating **Expressions** against the current state, which in turn read raw bits from the **Buffer**.

---

## End-to-End Parse Flow

```mermaid
sequenceDiagram
    participant Caller
    participant Parser
    participant ParseState
    participant Hooks
    participant Schema
    participant Expression
    participant Buffer

    Caller->>Parser: parse_buffer(buffer)
    Parser->>ParseState: new(buffer, hooks)
    Note over ParseState: Creates root variable<br/>"parser.main" spanning<br/>entire buffer

    Parser->>Hooks: get_schema("parser.main", state)
    Hooks-->>Parser: matched Hook (e.g. Frame schema)

    Parser->>Schema: hook.schema.parse(state, hooks)

    loop For each NextSegment node
        Schema->>Expression: evaluate condition/offset
        Expression->>ParseState: variable_callback(tag)
        ParseState->>Buffer: get_value_range(bit_start, bit_end)
        Buffer-->>ParseState: raw f64 value
        ParseState-->>Expression: resolved value
        Expression-->>Schema: result

        alt NextSegment::Schema
            Schema->>ParseState: add_schema_instance()
            Schema->>ParseState: increment_buffer_position()
        else NextSegment::Hook
            Schema->>Hooks: get_schema(sub_tag, state)
            Note over Hooks: Recursive sub-protocol<br/>parsing (e.g. Ethernet→IPv4→UDP)
        else NextSegment::If / Switch
            Note over Schema: Branch based on<br/>expression result
        else NextSegment::Loop
            Note over Schema: Update state vars,<br/>re-evaluate condition
        end
    end

    Parser->>ParseState: clean_state()
    ParseState-->>Caller: Arc<RwLock<dyn ProcessedState>>
    Caller->>ParseState: get_variable_instances()
    ParseState-->>Caller: Vec<Arc<dyn VariableInstance>>
```

The parse starts at the `"parser.main"` hook — a synthetic root registered by `protocol_to_hook` when loading the frame ANDF file. From there, schemas recursively delegate to sub-protocol hooks whenever a `NextSegment::Hook` node is encountered. The entire Ethernet → IPv4 → UDP → DHCP chain is driven by this recursive hook dispatch.

---

## Module Reference

### `buffer.rs` — Bit-Level Extraction

```mermaid
graph LR
    subgraph "Buffer"
        Data["Arc&lt;Vec&lt;u8&gt;&gt;"]
        GVR["get_value_range()"]
    end

    Input["(bit_start, bit_end, big_endian)"] --> GVR
    GVR --> Single["Single-byte path<br/>shift + mask"]
    GVR --> Multi["Multi-byte path<br/>accumulate bytes"]
    Single --> Output["Option&lt;f64&gt;"]
    Multi --> Output
```

`Buffer` wraps a shared byte array and provides `get_value_range(bit_start, bit_end, big_endian) -> Option<f64>`. All offsets are in **bits**, not bytes — this is critical because many network protocols have fields that aren't byte-aligned (e.g., IP header flags are 3 bits, fragment offset is 13 bits).

The extraction has two paths:

- **Single-byte path** — When the entire range falls within one byte: right-shift to align, mask to extract.
- **Multi-byte path** — When the range spans multiple bytes: accumulate each byte with appropriate masking for the first partial byte, full bytes in the middle, and the last partial byte. The `big_endian` flag controls accumulation order.

`Number` is `f64` throughout the entire crate. This is deliberate — it gives 52 bits of integer precision (enough for any protocol field up to ~4.5 petabytes), and lets arithmetic, comparisons, and bitwise operations share a single numeric type without casting at expression boundaries.

---

### `tags.rs` — Global String Interning

```mermaid
graph TD
    Call["Tag::get_tag(&quot;ethernet.type&quot;)"] --> Check{"RwLock&lt;HashMap&gt;"}
    Check -->|"exists"| Return["Arc&lt;Tag&gt;"]
    Check -->|"new"| Create["Tag { number: N,<br/>depth: 1,<br/>name: &quot;ethernet.type&quot; }"]
    Create --> Insert["Insert into HashMap"]
    Insert --> Return
```

Every protocol field, hook location, and state variable is identified by a `Tag` — an interned string with a unique numeric ID. The global registry is a `lazy_static! { RwLock<HashMap<String, Arc<Tag>>> }`.

Each Tag carries:

- **`number: u64`** — Unique monotonic ID. `Hash` and `Eq` are implemented on this field alone, so Tag comparison is an integer compare, not a string compare.
- **`depth: u32`** — The number of dots in the name (e.g., `"ethernet.type"` → depth 1, `"ipv4.header.length"` → depth 2). Used for hierarchy queries.
- **`name: String`** — The original dotted name, used only for display/debug.

This means once a tag is interned, all downstream lookups in HashMaps, expression evaluation, and hook registries operate on a single `u64` comparison.

---

### `expression/` — The Expression Engine

The expression engine compiles human-readable expressions from ANDF YAML (like `ethernet.type == 0x0800`) into an evaluable form, then executes them at parse time against the current buffer state.

#### Compilation Pipeline

```mermaid
graph LR
    Source["Infix tokens<br/>(from protocol_to_hook)"] --> SY["Shunting Yard"]
    SY --> RPN["RPN token list"]
    RPN --> Try["Try static solve"]
    Try -->|"all constants"| Const["Expression::Constant(value)"]
    Try -->|"has variables"| Var["Expression::Variable(tokens)"]
```

Expressions arrive as infix token lists from `protocol_to_hook`. The Shunting Yard algorithm converts them to Reverse Polish Notation using a precedence table:

| Precedence | Operators |
| ---------- | --------- |
| 2 | `Not`, `Power` |
| 3 | `Divide`, `Multiply`, `Modulo` |
| 4 | `Add`, `Subtract` |
| 5 | `BitShiftLeft`, `BitShiftRight` |
| 6 | `GreaterThan`, `LessThan`, `GreaterThanOrEqual`, `LessThanOrEqual` |
| 7 | `Equal`, `NotEqual` |
| 8 | `BitwiseAnd` |
| 9 | `BitwiseXor` |
| 10 | `BitwiseOr` |
| 11 | `And` |
| 12 | `Or` |
| 15 | `Comma` |

After conversion, `Expression::new()` attempts **static simplification** — if the RPN can be fully evaluated without any variable or state callbacks (i.e., it's all constants), it collapses to `Expression::Constant(value)`. This means expressions like `0x0800` or `8 * 4` are resolved once at schema-build time and never re-evaluated.

#### Runtime Evaluation

```mermaid
graph TD
    Solve["expression.solve()"] --> Match{"Expression type?"}
    Match -->|"Constant(v)"| Direct["Return Some(v)"]
    Match -->|"Variable(rpn)"| RPN["reverse_polish_solver()"]

    RPN --> Stack["Pre-allocated stack"]
    Stack --> Loop["For each token"]

    Loop --> TConst["Constant → push"]
    Loop --> TOp["Operator → pop 2, compute, push"]
    Loop --> TFn["Function → pop args, compute, push"]
    Loop --> TVar["Variable → callback → push"]
    Loop --> TState["State → callback → push"]

    TVar --> VCB["variable_callback(tag, type)"]
    VCB --> Lookup["ParseState.get_variable_instance(tag)"]
    Lookup --> VInst["instance.get_variable_value(type)"]

    TState --> SCB["state_callback(tag)"]
    SCB --> SLookup["ParseState.get_state_value(tag)"]
```

`Expression::solve()` takes two callbacks — one for variable lookups and one for state lookups. The RPN solver walks the token list with a pre-allocated stack (`reserve((tokens.len()/2)+1)`) and dispatches each token type.

Variable tokens carry both a `Tag` (which field) and a `VariableType` (what aspect):

- **`Value`** — The extracted numeric value of the field
- **`Start`** — Bit offset where the field begins
- **`End`** — Bit offset where the field ends
- **`Length`** — Length in bits

This lets expressions reference not just field values but also their positions — enabling patterns like "the payload starts at offset `header.length * 8`".

Bitwise operations cast to `u64` and back to `f64` for the computation, preserving full 64-bit precision for masks and shifts.

---

### `hooks/` — Protocol Dispatch

```mermaid
graph TD
    Registry["Hooks<br/>HashMap&lt;Arc&lt;Tag&gt;, Vec&lt;Arc&lt;Hook&gt;&gt;&gt;"]

    Registry -->|"get_schema(tag, state)"| Lookup["Find hooks for tag"]
    Lookup --> Candidates["Vec&lt;Hook&gt;"]
    Candidates --> Eval["For each hook:<br/>evaluate expression"]

    Eval -->|"result ≠ 0"| Match["Return first match"]
    Eval -->|"all zero/None"| NoMatch["Return None"]

    Hook1["Hook { schema, expression, location }"]
    Hook2["Hook { schema, expression, location }"]
    Candidates --> Hook1
    Candidates --> Hook2
```

The `Hooks` struct is a `HashMap<Arc<Tag>, Vec<Arc<Hook>>>` — each protocol location (like `"frame.payload"` or `"ethernet.payload"`) can have multiple registered hooks. When the parser reaches a `NextSegment::Hook`, it calls `hooks.get_schema(tag, state)` which evaluates each hook's expression against the current state.

**First-match-wins**: hooks are evaluated in registration order, and the first one whose expression returns non-zero is selected. This is how protocol multiplexing works — `ethernet.type == 0x0800` routes to IPv4, `ethernet.type == 0x0806` routes to ARP, etc.

Each `Hook` contains:

- **`schema: Arc<dyn Schema>`** — The already-initialized schema to parse with
- **`expression: Arc<Expression>`** — The condition that must be true
- **`location: Arc<Tag>`** — The tag this hook is registered at

---

### `schemas/` — Parsing Strategies

There are three schema types, though only two are active:

#### StaticSchema — Fixed-Layout Protocols

`StaticSchema` handles protocols where all fields have known positions relative to the schema start. It's built with `StaticSchemaBuilder`:

```rust
StaticSchemaBuilder::new()
    .add_variable(dest_mac, true)   // true = advances buffer position
    .add_variable(src_mac, true)
    .add_variable(ether_type, true)
    .build()
```

On parse, it creates a `StaticSchemaInstance` at the current buffer position, computes its total length as `max(start + length)` across all variables (using a recursive `Max` expression tree for efficiency), then advances the buffer position by that length.

The `change_buffer_position` flag on `add_variable` controls whether a variable counts toward the schema's length calculation. Variables with `false` are overlays — they exist at specific offsets but don't contribute to advancing the cursor (useful for the "entire frame" root variable or for reinterpreted unions).

#### VariableSchema — Dynamic Control Flow

This is where the real complexity lives. A `VariableSchema` wraps a `NextSegment` tree — a recursive enum that the parser walks at runtime:

```mermaid
graph TD
    VS["VariableSchema"] --> PS["process_schema()"]

    PS --> GS["GroupStart<br/>Push group onto stack"]
    GS --> S["Schema<br/>Parse embedded StaticSchema"]
    S --> IF["If<br/>Evaluate expression,<br/>pick branch"]
    IF -->|"true"| H["Hook<br/>Lookup sub-protocol,<br/>parse recursively"]
    IF -->|"false"| GE["GroupEnd<br/>Pop group, set end position"]
    H --> GE

    SW["Switch<br/>Match expression to cases"]
    LP["Loop<br/>Init/increment state vars,<br/>check condition"]
    LP -->|"continue"| LP
    LP -->|"break"| Next["next_segment"]
```

The `NextSegment` variants:

| Variant | Purpose | Parser Action |
| ------- | ------- | ------------- |
| `GroupStart` | Open a container variable | Push group onto instance stack, record start position |
| `GroupEnd` | Close the container | Pop group, set its end position to current buffer position |
| `Schema` | Embed a `StaticSchema` | Parse the static schema, advance buffer |
| `Hook` | Delegate to a sub-protocol | Look up hook by tag (+ aliases), parse matched schema, advance by variable length |
| `If` | Conditional branch | Evaluate expression; if non-zero take true branch, else false branch |
| `Switch` | Multi-way branch | Evaluate expression, match `i64` value to case map, fall back to default |
| `Loop` | Repeating structure | Initialize state variables on first iteration, increment on subsequent; check condition to continue or break |

The `process_schema()` function is tail-recursive — each variant returns an `Option<Arc<NextSegment>>` for the next step, and the function loops until `None`.

#### LuaSchema — Placeholder

Implements the `Schema` trait but does nothing. The `mlua` dependency suggests future support for Lua-scripted protocol parsing.

---

### `traits/` — The Trait System

```mermaid
classDiagram
    class State {
        &lt;&lt;trait&gt;&gt;
        +solve(expression) Option~Number~
        +get_buffer_position() u64
        +set_buffer_position(u64)
        +increment_buffer_position(u64)
        +get_hook(tag) Option~Hook~
        +clean_state()
    }

    class PreprocessedState {
        &lt;&lt;trait&gt;&gt;
        +get_state_value(tag) Option~Number~
        +set_state_value(tag, value)
        +add_schema_instance(inst)
        +get_schema_instances() Vec
    }

    class ProcessedState {
        &lt;&lt;trait&gt;&gt;
        +get_buffer() Arc~Buffer~
        +get_value_range(start, end, big_endian) Option~Number~
        +get_variable_instance(tag) Option~VariableInstance~
        +get_variable_instances() Vec~VariableInstance~
    }

    class Variable {
        &lt;&lt;trait&gt;&gt;
        +get_tags() Vec~Tag~
        +get_start() Expression
        +get_length() Expression
        +get_endianess() Endianess
        +get_value(inst) Option~Number~
    }

    class VariableInstance {
        &lt;&lt;trait&gt;&gt;
        +get_variable() Variable
        +get_start() u64
        +get_end() u64
        +get_length() u64
        +get_raw_value() Option~Number~
        +get_value() Option~Number~
        +get_variable_value(type) Option~Number~
    }

    class Schema {
        &lt;&lt;trait&gt;&gt;
        +parse(state, hooks) Result
        +get_instance(state) SchemaInstance
    }

    class SchemaInstance {
        &lt;&lt;trait&gt;&gt;
        +get_start() u64
        +get_end() u64
        +get_variable_instance(tag) Option~VariableInstance~
        +get_variable_instances() Vec~VariableInstance~
    }

    class SchemaInitializer {
        &lt;&lt;trait&gt;&gt;
        +init() Schema
    }

    State --|> PreprocessedState
    State --|> ProcessedState
    Schema ..> SchemaInstance : creates
    SchemaInitializer ..> Schema : creates
    Variable ..> VariableInstance : instantiated as
    VariableInstance ..> Variable : references
```

The trait system separates concerns into three phases:

- **`PreprocessedState`** — Mutable during parsing. Stores state variables (`set_state_value`), accumulates schema instances. This is the "write" side.
- **`ProcessedState`** — Read-only buffer access. Provides `get_value_range()` for bit extraction and `get_variable_instance()` for lookups. This is the "read" side.
- **`State`** — Combines both, plus expression solving and hook access. This is the full interface that schemas receive during parsing.

The split matters because after parsing completes, `Parser::parse_buffer()` returns `Arc<RwLock<dyn ProcessedState>>` — callers can read results but can't mutate parse state.

`Variable` vs `VariableInstance` is the definition/instance split. A `Variable` is a reusable schema element (e.g., "Ethernet Type is 16 bits big-endian at offset 96"). A `VariableInstance` is a concrete occurrence of that variable at a specific buffer position, bound to a specific `State` for expression evaluation.

---

### `parser/` — The Parse Engine

```mermaid
stateDiagram-v2
    [*] --> CreateParseState: parse_buffer(buffer)
    CreateParseState --> RootSchema: Create root "parser.main" variable
    RootSchema --> HookLookup: Look up "parser.main" hook
    HookLookup --> SchemaDispatch: Hook matched

    state SchemaDispatch {
        [*] --> StaticParse: StaticSchema
        [*] --> VariableParse: VariableSchema

        StaticParse --> CreateInstances: Create Instance per Variable
        CreateInstances --> AdvanceBuffer: Increment position by schema length

        VariableParse --> WalkNextSegment: process_schema()
        WalkNextSegment --> WalkNextSegment: Recursive until None
    }

    SchemaDispatch --> SubHookLookup: NextSegment::Hook encountered
    SubHookLookup --> SchemaDispatch: Recursive parse

    SchemaDispatch --> CleanState: All segments exhausted
    CleanState --> [*]: Return ProcessedState
```

`Parser` is the public entry point. It holds the global `Hooks` registry (populated by `protocol_to_hook` at startup) and provides two methods:

- **`parse_buffer(buffer)`** — Creates a `ParseState`, looks up the `"parser.main"` hook, parses its schema, cleans transient state, and returns the result.
- **`parse_message(state, hook_tag)`** — Parses a specific hook entry point. Used internally for recursive sub-protocol parsing.

`ParseState` is where everything lives during a parse:

- **`buffer: Arc<Buffer>`** — The raw bytes
- **`buffer_position: u64`** — Current bit cursor
- **`instances: Vec<Arc<RwLock<dyn SchemaInstance>>>`** — Accumulated parse tree
- **`state: HashMap<Arc<Tag>, Number>`** — Runtime state variables (for loop counters, etc.)

Variable lookup in `ParseState` searches instances in **reverse order** — the most recently parsed schema is checked first. This gives natural scoping: if both Ethernet and IPv4 define a "type" field, a lookup from within the IPv4 parser finds IPv4's type, not Ethernet's.

After parsing, `clean_state()` clears the transient `HashMap` but preserves all instances and the buffer.

---

### `instance.rs` / `raw_variable.rs` — Concrete Types

`RawVariable` implements the `Variable` trait for standard protocol fields. It stores:

- **`tags: Arc<Vec<Arc<Tag>>>`** — Primary tag plus any aliases (e.g., `["ethernet.type", "eth.type"]`)
- **`endianess: Endianess`** — `BigEndian` or `LittleEndian`
- **`start: Arc<Expression>`** — Bit offset expression (may reference other fields)
- **`length: Arc<Expression>`** — Bit length expression (may be dynamic)

`Instance` binds a `Variable` to a specific `location` (absolute bit offset) and `State`. When you call `get_raw_value()`, it:

1. Evaluates the variable's `length` expression against the current state
2. Calls `state.get_value_range(location, location + length, big_endian)`
3. Returns the extracted `f64`

This lazy evaluation means an `Instance` doesn't eagerly extract its value — it computes on demand, which matters when building the parse tree because later variables may not have been parsed yet when earlier instances are created.

---

## Key Design Decisions

### Everything is `f64`

The `Number` type is `f64` everywhere — field values, bit offsets, expression results, state variables. This avoids the combinatorial explosion of type-specific evaluation paths. With 52 bits of mantissa, `f64` can exactly represent any integer up to 2^53, which covers every practical protocol field. Bitwise operations temporarily cast to `u64` and back.

### `Arc<RwLock<dyn State>>` Threading Model

All state is behind `Arc<RwLock<>>`, making the parser `Send + Sync`. This isn't for concurrent parsing of a single buffer (that's sequential) — it's so parsed results can be shared across threads after parsing completes. The `ProcessedState` trait provides the read-only view.

### Expression Constant Folding

`Expression::new()` always attempts to evaluate the expression with null callbacks. If it succeeds (no variable references), the expression collapses to `Expression::Constant(value)`. This means simple lengths like `16`, multiplications like `8 * header_words`, and even complex constant sub-expressions are resolved once at schema construction time. Only expressions that actually reference runtime variables remain as `Expression::Variable(tokens)`.

### Tag Interning

Rather than comparing strings at every hook lookup and expression evaluation, all identifiers are interned into `Arc<Tag>` with `Hash`/`Eq` on the numeric ID. The `lazy_static` `RwLock<HashMap>` takes a write-lock only on first occurrence of each unique string — after warm-up, all lookups are read-only.

### Reverse Instance Search

`ParseState::get_variable_instance()` iterates instances in reverse. Since schemas are added in parse order, this naturally gives "most local scope wins" semantics. When IPv4 is being parsed and an expression references `"type"`, it finds IPv4's type field (the most recently parsed schema containing it), not Ethernet's.

### Recursive Hook Dispatch

Protocol chaining isn't hardcoded — it's driven entirely by the hook registry. `NextSegment::Hook` nodes carry a primary tag and a list of alias tags. The parser tries the primary first, then falls back through aliases. This decoupling means adding a new protocol is purely a matter of registering hooks; the parser engine doesn't change.

---

## Concrete Example: Parsing an Ethernet Frame

Given a 42-byte ARP packet, here's what happens inside binary_parser:

```text
1. Parser::parse_buffer() called with 336-bit buffer

2. ParseState::new()
   - Creates root RawVariable: tag="parser.main", start=0, length=336
   - Wraps in StaticSchema, parses → instance at bits [0..336]

3. Hook lookup: "parser.main"
   - Expression: Constant(1.0)   → always matches
   - Schema: Frame's VariableSchema

4. Frame VariableSchema walks NextSegment tree:
   GroupStart("frame")
   ├── Schema: StaticSchema with frame.protocol (16 bits)
   │   → Instance: frame.protocol = 1 (Ethernet) at bits [0..16]
   │   → buffer_position advances to bit 16
   ├── If: frame.protocol == 1
   │   → Expression evaluates: state lookup finds frame.protocol=1
   │   → 1 == 1 → true branch
   │   └── Hook: "frame.payload"
   │       → Hook lookup: checks "frame.payload" hooks
   │       → Expression: frame.protocol == 1 → true
   │       → Matched: Ethernet schema
   │
   │       5. Ethernet VariableSchema:
   │       GroupStart("ethernet")
   │       ├── Schema: dest_mac (48b), src_mac (48b), ether_type (16b)
   │       │   → 3 instances at bits [16..128]
   │       │   → ethernet.type = 0x0806 (ARP)
   │       ├── Hook: "ethernet.payload"
   │       │   → Expression: ethernet.type == 0x0806 → true
   │       │   → Matched: ARP schema
   │       │   → ARP fields parsed at bits [128..336]
   │       GroupEnd("ethernet")
   │
   GroupEnd("frame")

6. clean_state() → clears transient HashMap
7. Returns ProcessedState with all VariableInstances
```

---

## Source Files

| File | Lines | Purpose |
| ---- | :---: | ------- |
| `lib.rs` | ~25 exports | Public API surface — re-exports all public types |
| `buffer.rs` | ~90 | Bit-level extraction from byte arrays |
| `tags.rs` | ~70 | Global string interning with numeric IDs |
| `expression/mod.rs` | ~80 | `Expression` enum with constant folding and builder methods |
| `expression/token.rs` | ~80 | `Token`, `OperatorType`, `FunctionType`, `VariableType` enums |
| `expression/shunting_yard.rs` | ~100 | Infix → RPN conversion with precedence and associativity |
| `expression/reverse_polish.rs` | ~80 | Stack-based RPN evaluation with callbacks |
| `hooks/hook.rs` | ~30 | Individual hook: schema + expression + location |
| `hooks/mod.rs` | ~50 | Hook registry: HashMap&lt;Tag, Vec&lt;Hook&gt;&gt; with first-match-wins |
| `parser/mod.rs` | ~60 | `Parser` struct: entry point, hook management, `parse_buffer()` |
| `parser/state.rs` | ~130 | `ParseState`: buffer cursor, instance accumulation, expression solving |
| `schemas/statics_schema.rs` | ~200 | Fixed-layout schema with `Max(start+length)` sizing |
| `schemas/variable_schema/mod.rs` | ~200 | `NextSegment` control flow tree, `process_schema()` recursive walker |
| `schemas/variable_schema/state.rs` | ~160 | `VariableSchemaInstance`: group stack, scope-aware lookups |
| `schemas/variable_schema/group_variable.rs` | ~120 | Group container variables with dynamic start/end |
| `schemas/lua_schema/mod.rs` | ~100 | Placeholder for Lua-scripted parsing |
| `raw_variable.rs` | ~60 | `RawVariable`: standard field implementing `Variable` trait |
| `instance.rs` | ~70 | `Instance`: binds Variable + location + State for lazy evaluation |
| `traits/variable.rs` | ~60 | `Variable`, `VariableInstance`, `Endianess` trait definitions |
| `traits/state.rs` | ~50 | `State`, `PreprocessedState`, `ProcessedState` traits |
| `traits/schema.rs` | ~40 | `Schema`, `SchemaInitializer`, `SchemaInstance` traits |
