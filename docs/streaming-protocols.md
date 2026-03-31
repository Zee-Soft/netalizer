# Streaming Protocol Support

This note describes how Netalizer could support protocols whose logical payload is spread across multiple lower-layer messages, or protocols that behave like a continuous byte stream.
Examples:

- TCP application protocols where one logical message spans multiple TCP segments
- ISO 15765-2 / ISO-TP over CAN where one payload is split across multiple CAN frames
- proprietary streams where framing is only known after inspecting accumulated bytes
The core problem is not the protocol name. It is that decoding can no longer assume one input message equals one decodable unit.

## Problem Shape

Netalizer is strongest when one input message contains one complete payload boundary. Streaming protocols break that assumption in two ways:

1. one logical payload is fragmented across many lower-layer messages
2. the end of a logical payload is only known after enough bytes have been accumulated

That means the system needs a stateful layer between lower-layer ingestion and normal payload decoding.

```mermaid
flowchart LR
  A[Raw lower-layer message] --> B{Single-message payload?}
  B -->|yes| C[binary_parser]
  B -->|no| D[Stream assembly layer]
  D --> E{Enough bytes for one unit?}
  E -->|no| D
  E -->|yes| F[Candidate decode unit]
  F --> C
```

## Design Goals

- keep transport reassembly separate from payload decoding
- preserve compatibility with ANDF, `protocol_to_hook`, and `binary_parser`
- make per-stream state explicit and inspectable
- support both bounded reassembly and rolling streams
- avoid repeated full reparses when buffers grow
- keep room for protocol-specific framing logic without turning the whole runtime into scripts

## High-Level Options

### Lua-Centered Reassembly

Idea: Lua owns protocol-specific stream assembly, maintains buffer-building logic, and decides when enough bytes exist to try decoding.

Pros:

- fast to prototype
- flexible for proprietary framing rules
- keeps protocol-local heuristics close to protocol logic
Cons:

- transport state becomes harder to inspect and test
- memory and retry behavior become harder to control
- easy to blur transport assembly with payload decoding
- repeated parse attempts can become expensive

Best use:

- experiments
- unusual proprietary framing where hard-coding a Rust implementation would be premature

### Rust Stream Assembler

Idea: Rust owns stream identity, buffering, ordering, timeouts, and emission of decodable units before handing bytes to the normal parser path.

Pros:

- clean separation of responsibilities
- predictable memory and lifecycle management
- easier testing and observability
- good fit for TCP, ISO-TP, and other standard stream-like transports

Cons:

- more infrastructure work up front
- some protocols still need custom framing rules above generic reassembly

Best use:

- standard transport reassembly
- productized implementations

### Hybrid Model

Idea: Rust owns stream lifecycle and buffer management. Lua is allowed to shape candidate buffers and inject predefined parser state values before each parse attempt.

Pros:

- strongest control over lifecycle and performance
- still flexible for weird framing rules
- keeps transport state visible in Rust
Cons:

- slightly more integration work
- requires a clean parser contract for incremental decode

Best use:

- most real product cases in this repo

## Recommended Direction

The best fit for this repo is the hybrid model.

Recommendation:

- Rust owns stream keys, stream lifecycle, buffering, memory limits, timeout policy, and retry scheduling
- Lua may assemble protocol-local candidate buffers
- Lua may inject predefined parser state before a parse attempt
- `binary_parser` must support incremental parsing and resume on a larger buffer

This keeps transport state debuggable while still giving protocol authors an escape hatch for ugly framing logic.

```mermaid
flowchart TB
  subgraph Input
    A[Captured lower-layer message]
  end

  subgraph LowerDecode[Existing lower-layer decode]
    B[Ethernet / CAN / IP / TCP / etc]
  end

  subgraph StreamLayer[New stream layer]
    C[Build stream key]
    D[Load or create stream state]
    E[Append bytes or segment data]
    F[Optional Lua shaping and state injection]
    G[binary_parser incremental attempt]
    H{Final / NeedMore / Error}
  end

  subgraph Output
    I[Emit decoded unit]
    J[Persist partial state]
    K[Resync or drop]
  end

  A --> B --> C --> D --> E --> F --> G --> H
  H -->|Final| I
  H -->|NeedMore| J
  H -->|Error| K
```

## Two Streaming Cases

### Segmented Message Protocols

Examples:

- ISO-TP over CAN
- transport layers where a known message is split across several frames

This case has a natural end condition. You know when the full message has been assembled.

Needed behavior:

- detect start and continuation frames
- validate ordering or sequence numbers
- reset on timeout or corruption
- emit a complete payload once finished

This should be the first case implemented.

### Rolling Byte Streams

Examples:

- TCP byte streams where the payload length is only known after reading a header
- streams that use delimiters or sentinels
- parser-driven streams where the next unit size is only known after partially decoding the buffer

This case needs framing logic on top of accumulation.

Useful built-in framing modes:

- fixed-size units
- length-prefixed units
- delimiter-terminated units
- header-then-length units
- parser-driven units, where decode progress determines whether more bytes are needed

## Where Lua Fits

Lua should not own the global stream lifecycle. It is better used for protocol-local decisions.

Good Lua responsibilities:

- reshape or normalize a protocol-local candidate buffer
- inject predefined parser state values
- decide protocol-specific framing when declarative rules would be awkward

Bad Lua responsibilities:

- owning transport-level buffering for every TCP or ISO-TP stream
- tracking global retry policy, timeout policy, or memory limits
- hiding stream lifecycle inside script-local state

Examples of predefined values Lua might inject:

- stream direction
- expected payload length, if already known
- parser mode or framing mode
- transport metadata like ports, session id, or channel id
- flags such as `tcp.reassembled = 1`

## Parser Contract

The current parser API is effectively terminal:

- `parse_buffer(buffer) -> Option<ProcessedState>`

That is not enough for streaming decode because it cannot distinguish:

- successful final parse
- partial buffer that needs more bytes
- malformed buffer
- no matching protocol hook

For stream protocols, `binary_parser` needs an incremental result.

Recommended result shape:

```text
ParseAttemptResult
- Final { state, consumed_bits }
- NeedMore { state, minimum_additional_bits: Option<u64> }
- NoMatch
- Error { recoverable: bool, reason }
```

Important details:

- `Final` means one logical decode unit was fully recognized
- `consumed_bits` tells the caller how much buffered data can be retired
- `NeedMore` must return resumable parser state
- `NoMatch` is distinct from malformed data

## Resume On A Larger Buffer

This is the key requirement for TCP-like streams.

When the parser returns `NeedMore`, it must be able to continue from the same parser state after more bytes are appended. Restarting from byte zero on every retry will work functionally, but it will scale badly.

In this codebase, most continuation data already exists inside parser state:

- `buffer_position`
- parser-owned state values
- accumulated schema instances
- already decoded variable instances

So the goal is not to invent a separate checkpoint model from scratch. The goal is to make the existing state resumable against a larger buffer.

Practical shape:

```text
Resumable ParseState
- existing parser state
- rebound or extendable buffer
- last_stable_frontier_bits
- consumed_prefix_bits
```

Possible API shapes:

```text
start_parse(buffer, injected_state) -> ParseAttemptResult
resume_parse(state, larger_buffer, injected_state_delta) -> ParseAttemptResult
```

or:

```text
append_to_state_buffer(state, appended_bytes)
resume_parse(state, injected_state_delta) -> ParseAttemptResult
```

The second shape is closer to the current architecture.

```mermaid
sequenceDiagram
  participant L as Lua or stream layer
  participant P as binary_parser

  L->>P: start_parse(buffer[0..N], state)
  P-->>L: NeedMore { state }
  L->>L: append more bytes
  L->>P: resume_parse(state, buffer[0..N+M], state_delta)
  P-->>L: Final or NeedMore or Error
```

## What Counts As Resumable State

State should only be reusable when the parser has reached a stable frontier.

Good resume boundary:

- a schema prefix has already been validated
- previous bytes are immutable
- the parser knows what field, branch, or length dependency it is waiting on

Bad resume boundary:

- speculative logic that still needs backtracking
- unresolved variable-length decisions that could invalidate earlier assumptions
- branches where earlier bytes could still change the parse path

So the parser needs a stable frontier, not just a raw cursor.

## Buffer Implications

The current `Buffer` type is immutable and `ParseState` stores an `Arc<Buffer>`. That means resumable parsing requires one of these changes:

- let `ParseState` swap to a replacement buffer that preserves the old prefix and adds new bytes
- make `Buffer` appendable or layered
- introduce a stream-backed buffer view that can grow while preserving the old prefix

## Suggested Stream State

```text
StreamState
- key
- protocol_family
- created_at
- updated_at
- last_message_index
- buffer
- assembly_metadata
- pending_expected_length
- status
```

`assembly_metadata` can hold transport-specific fields such as:

- ISO-TP sequence number and total expected length
- TCP contiguous byte offset or direction
- custom session markers

## Decode Flow

```mermaid
sequenceDiagram
  participant M as Lower-layer message
  participant A as Stream layer
  participant S as Stream state store
  participant L as Lua
  participant P as binary_parser

  M->>A: ingest(message)
  A->>S: load state by stream key
  S-->>A: state
  A->>A: append and normalize bytes
  A->>L: optional buffer shaping and state injection
  L-->>A: candidate buffer plus injected state
  A->>P: parse or resume
  alt final
    P-->>A: Final { consumed_bits }
    A->>A: trim consumed prefix
  else need more
    P-->>A: NeedMore { state }
    A->>S: persist partial state
  else error
    P-->>A: Error
    A->>A: resync or drop
  end
```

## Integration Points

The clean insertion point is between lower-layer message extraction and final payload decoding.

Likely responsibilities by crate:

- `message_parser` remains the orchestration layer
- `protocol_to_hook` continues compiling protocol definitions, not managing stream state
- `binary_parser` continues decoding bytes plus parser state, but gains incremental and resumable behavior
- a new crate or module owns stream lifecycle, something like `stream_assembler` or `transport_streams`

That stream layer should be reusable by the server and offline parsing tools.

## Pros And Cons Summary

| Approach | Pros | Cons | Best Use |
| --- | --- | --- | --- |
| Lua-centered reassembly | flexible, fast to prototype, protocol-local logic | weak lifecycle control, weaker observability, risk of expensive retries | experiments and unusual proprietary framing |
| Rust stream assembler | clean architecture, strong testing, explicit lifecycle | more up-front engineering | standard transport reassembly |
| hybrid Rust plus Lua | best balance of control and flexibility | more interface design work | most product cases in this repo |
| fully stateful ANDF | long-term declarative story | highest complexity and easiest to overbuild | later evolution only |

## Rollout

### Phase 1

Build the stream lifecycle layer.

Deliverables:

- stream key model
- in-memory stream state map
- timeout and eviction policy
- first segmented-message implementation, ideally ISO-TP-like

### Phase 2

Extend `binary_parser` for incremental decode.

Deliverables:

- `ParseAttemptResult`
- resumable parser state
- consumed-length reporting
- larger-buffer resume support

### Phase 3

Add rolling-stream helpers.

Deliverables:

- built-in framing modes
- buffer growth strategy
- resync behavior for malformed streams

### Phase 4

Add optional Lua integration.

Deliverables:

- predefined-state injection contract
- Lua callback surface for shaping or framing
- tests for malformed, partial, and resumed buffers

### Phase 5

Expose diagnostics in the product.

Deliverables:

- stream inspection in backend logs
- dropped or timed-out stream stats
- source-message to assembled-unit traceability

## Practical Recommendation

If the short answer is all you need:

- do not make Lua the global reassembly engine
- do let Lua participate in protocol-local shaping and parser state injection
- make `binary_parser` incremental and resumable using its existing parser state

That gives Netalizer a path for TCP, ISO-TP, and future streaming protocols without hiding transport state inside scripts.

# Streaming Protocol Support

This note covers how Netalizer could support protocols whose payload is assembled across multiple lower-layer messages, or protocols that are really just a rolling byte stream with no natural packet boundary.

Examples:

- TCP application protocols where one logical message spans multiple TCP segments
- ISO 15765-2 / ISO-TP over CAN where payload is split across multiple CAN frames
- Custom byte streams where there is no fixed end and the decoder has to keep consuming bytes over time

If you meant a standard other than ISO 15765, the same design still applies. The core problem is stream reassembly and framing, not the exact transport name.

## Problem Shape

Netalizer today is strongest when one input message contains one decodable payload boundary. Streaming protocols break that assumption in two different ways:

1. A logical payload is fragmented across many lower-layer messages.
2. There may be no payload boundary until enough bytes have been accumulated and interpreted.

That means the system needs a stateful layer between raw message ingestion and normal binary parsing.

```mermaid
flowchart LR
  A[Raw lower-layer message] --> B{Single-message payload?}
  B -->|yes| C[binary_parser]
  B -->|no| D[Stream assembler]
  D --> E{Enough bytes for unit?}
  E -->|no| D
  E -->|yes| F[Reassembled decode unit]
  F --> C[binary_parser]
```

## Design Goals

- Keep transport reassembly separate from protocol field decoding
- Preserve compatibility with existing ANDF plus `protocol_to_hook` plus `binary_parser`
- Make per-stream state explicit and inspectable
- Support both bounded messages and endless rolling streams
- Avoid pushing hard-to-debug transport state into ad hoc decoder logic

## Main Options

### Option A: Do It Mostly In Lua Variables

Idea: use a Lua-backed variable or hook to hold stream state, append bytes, and decide when enough data exists to decode something.

Pros:

- Fastest path to experimentation
- Good for protocol-specific heuristics
- Flexible when framing rules are weird or proprietary
- Avoids a large Rust refactor up front

Cons:

- Transport reassembly logic becomes hidden inside decoder scripts
- Harder to test deterministically
- Harder to introspect in UI or backend logs
- More difficult to share state safely across threads or paging boundaries
- Easy to blur responsibilities between transport assembly and payload decoding
- Performance can degrade if Lua is asked to manage every byte append and buffer copy

Verdict:

Good for prototyping or highly custom framing rules. Not a strong primary architecture for TCP-style or ISO-TP-style reassembly across the platform.

### Option B: Add A Dedicated Rust Stream Assembler Layer

Idea: introduce a stateful Rust layer that consumes decoded lower-layer messages, tracks stream state, emits fully assembled decode units, and only then hands those units to the existing parser stack.

Pros:

- Clear separation of responsibilities
- Easy to test with fixture streams and edge cases
- Better performance and memory control
- Easier timeouts, eviction, sequence tracking, retransmit handling, and partial state inspection
- Works well for both transport fragmentation and rolling byte streams
- Keeps ANDF focused on decoding complete units rather than rebuilding them

Cons:

- More infrastructure work up front
- Requires defining stream keys, lifecycle rules, timeout policy, and state storage
- Some protocols still need custom framing logic above the assembler

Verdict:

This should be the default foundation.

### Option C: Hybrid Rust Assembler Plus Lua Framing

Idea: let Rust own stream identity, buffering, ordering, and lifecycle. Let Lua optionally decide how many bytes form the next logical unit when the protocol is too irregular for pure declarative YAML.

Pros:

- Strong base architecture without losing flexibility
- Lua is used where it adds value, not where it creates hidden transport state
- Easier debugging because the byte buffer and stream metadata stay in Rust
- Good fit for proprietary or poorly documented application protocols over TCP

Cons:

- Slightly more moving parts than pure Rust or pure Lua
- Requires a clean interface between assembler and Lua framing callback

Verdict:

Best overall direction for this repo.

### Option D: Make ANDF Fully Stateful For Streams

Idea: extend ANDF so protocols can declare stream buffers, reassembly rules, and rolling consumption semantics directly in YAML.

Pros:

- Most declarative long-term model
- Potentially very powerful once mature

Cons:

- High design complexity
- Very easy to overbuild
- Stateful grammars in YAML become hard to reason about and debug
- Likely duplicates logic that belongs in runtime infrastructure

Verdict:

Not the first move. This is a later evolution after the runtime model is proven.

## Recommended Architecture

Recommendation: build a Rust stream assembler layer first, and reserve Lua for optional framing logic at the application-protocol level.

In short:

- Rust owns stream state
- Rust owns ordering, timeouts, sequence checks, and byte accumulation
- Rust emits candidate byte buffers for decoding
- ANDF and `binary_parser` decode complete logical units
- Lua is optional for deciding message boundaries when the stream protocol is too irregular for a simple built-in framing mode

```mermaid
flowchart TB
  subgraph Input
    A[Captured message]
  end

  subgraph LowerDecode[Existing lower-layer decode]
    B[Ethernet / CAN / IP / TCP / etc]
  end

  subgraph StreamLayer[New stream assembler layer]
    C[Build stream key]
    D[Load stream state]
    E[Append segment or bytes]
    F{Emit decode unit now?}
    G[Persist updated state]
  end

  subgraph Decode[Existing parser path]
    H[binary_parser]
    I[Signals / fields / child hooks]
  end

  subgraph OptionalLua[Optional Lua framing]
    J[Lua next-unit callback]
  end

  A --> B --> C --> D --> E --> F
  F -->|no| G
  F -->|yes, built-in framing| H
  F -->|yes, custom framing| J --> H
  H --> I
```

## What The New Layer Should Do

The new layer should operate on transport-specific stream state before the normal protocol decoder runs.

Core responsibilities:

- identify which incoming messages belong to the same stream
- buffer and reorder payload fragments when needed
- handle partial units and incomplete tails
- emit one or more decodable byte slices when enough data exists
- keep enough metadata for diagnostics and UI inspection

Suggested core interface:

```text
trait StreamAssembler {
  ingest(event, state) -> StreamIngestResult
}

StreamIngestResult:
- NoOutput
- Emit(Vec<DecodeUnit>)
- Drop(reason)
- Error(reason)
```

Where a `DecodeUnit` would contain:

- stream key
- timestamp range
- source message ids or frame indices
- contiguous payload bytes
- decoder hint for the next protocol

## Stream Keys

The stream key is critical. If this is wrong, the whole design falls apart.

Examples:

- TCP: source IP, destination IP, source port, destination port, direction, maybe connection epoch
- ISO-TP: CAN ids, addressing mode, bus/channel, direction
- Some proprietary stream: session id, channel id, endpoint pair, or transport conversation id

```mermaid
flowchart LR
  A[Lower-layer message] --> B[Extract transport identity]
  B --> C{Which family?}
  C -->|TCP| D[5-tuple plus direction]
  C -->|ISO-TP| E[CAN id pair plus bus info]
  C -->|Custom| F[Protocol-specific session key]
  D --> G[Stream state map]
  E --> G
  F --> G
```

## Two Distinct Streaming Cases

### Case 1: Segmented Message Protocols

Examples:

- ISO-TP over CAN
- application PDUs fragmented across multiple transport frames

This case has a logical end condition. You know when a full message has been assembled.

What the assembler needs:

- start-of-message detection
- continuation handling
- sequence validation
- timeout or reset policy
- optional duplicate or overlap handling

This is the easier case and should be implemented first.

### Case 2: Rolling Byte Streams With No Natural End

Examples:

- TCP byte streams where message size is only known after reading a header
- proprietary streams that use sentinels, escapes, or parser-driven consumption
- truly continuous streams where you just keep decoding structures as bytes arrive

This case requires a framing strategy.

Built-in framing modes worth supporting:

- fixed-length units
- length-prefixed units
- delimiter-terminated units
- header-then-length units
- parser-consumed units, where a callback says how many bytes were consumed

## Where Lua Fits Best

Lua can be useful, but it should not be the first place that raw stream state lives.

There is one stronger Lua-centered variant that is worth describing separately because it is closer to what you proposed:

- Lua owns protocol-specific stream assembly rules
- Lua writes predefined parser state variables before each parse attempt
- Lua builds the candidate byte buffer passed to `binary_parser`
- `binary_parser` must report whether decoding reached a final state or needs more bytes

That model is workable, but it changes the parser contract significantly.

Best Lua role:

- inspect an already buffered stream window
- decide whether enough bytes exist for one unit
- return consumed length and decoder hint
- apply proprietary framing logic that would be awkward in YAML

Bad Lua role:

- owning transport-level buffering for every TCP or ISO-TP stream
- tracking retransmit or timeout state
- doing low-level reassembly bookkeeping across all captures

Recommended Lua callback shape:

```text
next_unit(buffer, metadata) ->
- need_more
- emit { consumed_bytes, decode_slice_start, decode_slice_len, next_protocol }
- drop { consumed_bytes, reason }
```

That keeps Lua stateless or nearly stateless from the transport perspective.

## Variant: Lua-Assembled Buffer Plus Parser Final-State Feedback

This is the version you described more closely.

The flow would be:

1. lower-layer messages arrive
2. Lua appends or reshapes bytes into a protocol-specific candidate buffer
3. Lua sets predefined variables into parser state before decode starts
4. `binary_parser` attempts a decode on the current candidate buffer
5. if the parser reports final success, emit a decoded unit
6. if the parser reports `need_more`, keep extending the buffer and try again

```mermaid
flowchart TB
  A[Lower-layer message] --> B[Lua stream logic]
  B --> C[Append or reshape buffer]
  B --> D[Set predefined state variables]
  C --> E[binary_parser incremental parse]
  D --> E
  E --> F{Parse result}
  F -->|final| G[Emit decoded unit]
  F -->|need_more| H[Keep buffering]
  F -->|error| I[Drop or resync]
  H --> B
```

Examples of predefined variables Lua might set:

- stream direction
- expected payload length, if already known
- parser mode or framing mode
- transport metadata such as ports, sequence-derived offsets, channel id, session id
- flags like `tcp.reassembled = 1`

This is better than fully opaque Lua because the parser still sees explicit state inputs instead of hidden script-local assumptions.

## What `binary_parser` Would Need

Right now the parser entry point is effectively terminal:

- `parse_buffer(buffer) -> Option<ProcessedState>`

That is not enough for streaming decode because it cannot distinguish these cases cleanly:

- no hook matched
- malformed buffer
- partial buffer that might succeed with more bytes
- valid parse that completed a logical unit

For TCP-style streaming, the parser needs an incremental result model.

Recommended result shape:

```text
ParseAttemptResult
- Final { state, consumed_bits }
- NeedMore { state, minimum_additional_bits: Option<u64> }
- NoMatch
- Error { recoverable: bool, reason }
```

The most important part is that `NeedMore` is first-class.

Optional but strongly recommended additions:

- `consumed_bits` or `consumed_bytes`
- last successful parser position
- last matched hook or schema tag
- expected next boundary hint when known
- resumable parser state

Without consumed length, rolling streams are awkward because even a successful parse will not tell the caller how much of the buffer should be dropped before parsing the next unit.

Without resumable state, `NeedMore` still forces the caller to restart parsing from the beginning of the enlarged buffer on every retry.

## Continuing With A Larger Buffer

For rolling streams, `NeedMore` is not enough by itself. The parser also needs to continue where it left off once the candidate buffer grows.

In this repo, most of that continuation data already lives inside parser state:

- `buffer_position`
- parser-owned state values
- accumulated schema instances and decoded variables

So the goal is not to invent a completely separate checkpoint object. The real requirement is to make the existing state resumable against a larger buffer.

That means parse progress has to be kept in the existing state object while the input buffer becomes replaceable or extendable so the same state can continue on a larger prefix.

In practice, resume needs:

```text
Resumable ParseState
- existing parser state
- rebound or extendable buffer
- last_stable_frontier_bits
- consumed_prefix_bits
```

Recommended API shape:

```text
start_parse(buffer, injected_state) -> ParseAttemptResult
resume_parse(state, larger_buffer, injected_state_delta) -> ParseAttemptResult
```

Where `larger_buffer` is the previous bytes plus appended bytes, not a different view of the stream.

Another valid API shape would be:

```text
append_to_state_buffer(state, appended_bytes)
resume_parse(state, injected_state_delta) -> ParseAttemptResult
```

That is probably even closer to the current architecture.

```mermaid
sequenceDiagram
  participant L as Lua or stream layer
  participant P as binary_parser

  L->>P: start_parse(buffer[0..N], state)
  P-->>L: NeedMore { state }
  L->>L: append more bytes
  L->>P: resume_parse(state, buffer[0..N+M], state_delta)
  P-->>L: Final or NeedMore or Error
```

## What Counts As Resumable State

State should only be exposed as resumable when the parser can safely continue on a larger buffer without replaying earlier work.

Good checkpoint boundary:

- a schema prefix is fully validated
- all previously consumed bytes remain immutable
- the parser knows the next field or branch it is waiting on

Bad checkpoint boundary:

- in the middle of speculative logic that may need to backtrack
- before a variable-length field whose length expression is still unresolved
- when earlier bytes might still change the chosen parse branch

So the parser likely needs a last stable frontier, not just a raw cursor.

This matters because the current `Buffer` type is immutable and the current `ParseState` stores an `Arc<Buffer>`. So the concrete engineering work is probably one of these:

- let `ParseState` swap to a replacement buffer that preserves the old prefix and adds new bytes
- make `Buffer` itself appendable or layered
- wrap the current buffer in a stream-backed buffer view that can grow over time

## What Final State Should Mean

`final` should not mean only that parsing did not crash. It should mean:

- a target logical unit was fully recognized
- the parser reached a protocol-defined terminal condition
- the amount of consumed buffer is known
- the caller can safely decide what bytes remain pending

For a streaming protocol, this is the real contract:

```text
attempt_parse(buffer, injected_state) ->
- final and consumed N
- need more bytes plus resumable state
- unrecoverable error
```

That makes the parser usable as a framing oracle.

## Pros Of Your Lua-Driven Model

- Very flexible for TCP and custom stream protocols
- Lets you inject parser hints without inventing a giant declarative DSL immediately
- Makes framing decisions protocol-local
- Can reuse existing Lua/state concepts already present around `binary_parser`
- Avoids hard-coding every stream protocol into Rust upfront

## Cons Of Your Lua-Driven Model

- The parser API has to become incremental, which is a real architecture change
- The parser state has to become resumable across buffer growth, not just return a `NeedMore` flag
- Lua now sits on the hot path for repeated parse attempts as buffers grow
- Retry loops can become expensive if the same prefix is reparsed many times
- Debugging can get messy if buffer assembly and parse-finality logic are split across many Lua scripts
- You still need strong guardrails for buffer growth, retries, and resync behavior

The real risk is not that the idea is wrong. The risk is accidental quadratic behavior:

- append a few bytes
- rerun the parser from the beginning
- append a few more bytes
- rerun again

For TCP, that can get expensive fast unless you also reuse parser state or at least track consumption boundaries.

## Better Version Of The Same Idea

If you want to stay close to your idea, I would tighten it like this:

- Lua may assemble protocol-local candidate buffers
- Lua may inject predefined state variables
- Rust owns the outer stream state map, memory limits, timeout policy, and retry scheduling
- `binary_parser` returns `Final`, `NeedMore(state)`, or `Error`

That keeps the useful part of your idea while avoiding a fully script-owned runtime.

```mermaid
flowchart LR
  A[Stream state in Rust] --> B[Lua framing plus state injection]
  B --> C[binary_parser attempt]
  C -->|NeedMore| A
  C -->|Final and consumed| D[Emit decoded unit and trim buffer]
  C -->|Error| E[Resync or drop policy]
```

This is the version I would actually recommend if you want Lua deeply involved.

## Recommendation Update

Given your refinement, I would adjust the earlier recommendation slightly:

- Do not let Lua own global stream lifecycle by itself
- Do let Lua prepare candidate buffers and inject predefined parser variables for stream protocols
- Extend `binary_parser` with an explicit incremental parse result, consumed-length reporting, and resumable parser state

That gives you a practical TCP path without forcing every framing rule into Rust on day one.

If you do not add parser final-state reporting, then the Lua-buffer idea is too weak because there is no reliable way to know whether to keep extending the buffer or emit a decoded unit.

If you add final-state reporting but do not add resume support, the design still works functionally, but it will be much less efficient for large rolling streams.

## Why Not Put Full Reassembly In Lua

The main problem is not flexibility. Lua is flexible enough. The problem is operational quality.

If full stream reassembly lives in Lua:

- state becomes opaque
- memory growth becomes harder to bound
- replay and deterministic testing become weaker
- error handling becomes inconsistent across protocols
- backend storage and pagination become harder because the reconstructed units are no longer a first-class runtime concept

In this repo, that is a bad trade because Netalizer already has strong Rust infrastructure and the parsing pipeline is clearly layered.

## Suggested Data Model

Keep the model simple.

```text
StreamState
- key
- protocol_family
- created_at
- updated_at
- last_message_index
- buffer
- assembly_metadata
- pending_expected_length
- status
```

`assembly_metadata` can hold protocol-specific fields such as:

- ISO-TP sequence number and total expected length
- TCP contiguous byte offset or stream direction
- custom session markers

## Decode Flow

```mermaid
sequenceDiagram
  participant M as Lower-layer message
  participant A as Stream assembler
  participant S as Stream state store
  participant L as Optional Lua framing
  participant P as binary_parser

  M->>A: ingest(message)
  A->>S: load state by stream key
  S-->>A: state
  A->>A: append and normalize bytes
  A->>A: detect complete unit or buffered window
  alt custom framing needed
    A->>L: next_unit(buffer, metadata)
    L-->>A: consumed_bytes plus decode slice
  end
  alt unit ready
    A->>P: decode(decode unit bytes)
    P-->>A: structured fields and hooks
  else need more bytes
    A->>S: persist updated partial state
  end
```

## Integration Points In This Repo

The clean insertion point is between lower-layer message extraction and final protocol decoding.

Likely places to integrate:

- `message_parser` should remain the orchestration layer
- `protocol_to_hook` should continue compiling protocol definitions, not own stream state
- `binary_parser` should continue decoding a provided byte slice, not reconstructing transport streams

That means the streaming support likely wants its own crate or module, something like:

- `stream_reassembly`
- `stream_assembler`
- `transport_streams`

This crate would be reusable by the server and by offline parsing tools.

## Pros And Cons Summary

| Approach | Pros | Cons | Best Use |
| --- | --- | --- | --- |
| Lua-only reassembly | fast to prototype, very flexible, protocol-local customization | hidden state, weaker observability, weaker testing, worse lifecycle control | experiments and one-off proprietary logic |
| Rust assembler only | clean architecture, strong testing, good performance, explicit state | more initial engineering | standard transport reassembly |
| Rust assembler plus Lua framing | best balance of control and flexibility | slightly more integration work | most real product cases |
| fully stateful ANDF | declarative long-term story | high complexity, easy to overdesign | later evolution only |

## Recommended Rollout

### Phase 1

Build the generic Rust stream assembler abstraction.

Deliverables:

- stream key model
- in-memory stream state map
- timeout and eviction policy
- `StreamAssembler` trait
- one segmented-message implementation, ideally ISO-TP-like

### Phase 2

Add byte-stream framing modes.

Deliverables:

- length-prefixed mode
- delimiter mode
- fixed-size mode
- parser-consume callback interface

### Phase 3

Add optional Lua framing callbacks.

Deliverables:

- callback contract
- safe metadata surface
- tests for malformed and partial buffers

### Phase 4

Expose stream diagnostics in the product.

Deliverables:

- stream inspection in backend logs
- dropped or timed-out stream stats
- source-message to assembled-unit traceability

## Practical Recommendation

If you want the shortest answer: do not make Lua variables the main reassembly engine.

Use Rust for stream assembly and state management. Then, if a specific streaming protocol has ugly framing rules, let Lua decide how to carve complete units out of an already assembled byte buffer.

That gives you:

- a debuggable transport layer
- a reusable architecture for TCP, ISO-TP, and future streaming protocols
- a contained escape hatch for weird protocols

It is the lowest-risk design that still gives you flexibility.
