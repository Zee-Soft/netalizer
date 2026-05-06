# Streaming Protocol Support

This note outlines the design I would use for stream-oriented protocol support in Netalizer based on the current parser model and the tradeoffs we discussed.

Short version:

- Rust should own stream lifecycle and buffering.
- Lua should remain an optional protocol-local extension point.
- `binary_parser` should become incremental and resumable.
- Resume should reuse existing parser state rather than introducing a separate checkpoint model.

## Problem

Netalizer currently works best when one input message already contains one complete decodable payload. That assumption breaks for stream-oriented protocols.

Examples:

- TCP application protocols where one logical message spans multiple TCP segments
- ISO 15765-2 / ISO-TP over CAN where one payload is split across multiple CAN frames
- proprietary byte streams where message boundaries are only known after inspecting buffered data

The core problem is not only byte parsing. It also includes:

- accumulating fragmented data
- deciding when a logical unit is complete
- resuming parsing when more data arrives
- trimming consumed bytes without losing parser progress

```mermaid
flowchart LR
  A[Lower-layer message] --> B{Complete payload present?}
  B -->|yes| C[binary_parser]
  B -->|no| D[Stream layer]
  D --> E[Accumulate bytes or segments]
  E --> F[Parse or resume]
  F --> G{Final / NeedMore / Error}
  G -->|Final| H[Emit decoded unit]
  G -->|NeedMore| D
  G -->|Error| I[Resync or drop]
```

## Recommended Architecture

The right split for this repo is:

- Rust owns stream keys, stream maps, buffer growth, retry policy, timeouts, eviction, and resync behavior.
- Lua remains optional and only handles protocol-local shaping or framing logic.
- Lua may inject predefined parser state values before a parse attempt.
- `binary_parser` remains the byte decoder, but it gains incremental and resumable behavior.

This is a hybrid architecture, but it should remain Rust-led.

Lua is a useful extension point. It should not become the global reassembly engine.

## Why Lua Should Not Own Stream Lifecycle

Lua is flexible enough to assemble buffers, but making it the main stream runtime would create the wrong tradeoffs for this codebase:

- stream state becomes harder to inspect
- memory growth becomes harder to control
- retry behavior becomes less predictable
- debugging partial parses becomes harder
- transport behavior becomes hidden inside scripts

## Where Lua Fits Well

Lua remains useful for protocol-local behavior that would be awkward to hard-code in Rust or force into declarative YAML.

Good Lua responsibilities:

- normalize or reshape a candidate payload buffer
- derive framing hints from buffered data
- inject predefined parser state values
- decide protocol-local framing boundaries when needed

Bad Lua responsibilities:

- owning global stream maps
- owning timeout, eviction, or memory policy
- being the only place where transport progress exists

Examples of injected parser state:

- stream direction
- expected payload length, if already known
- parser mode flags
- transport metadata such as ports, addressing mode, session id, or channel id

## Two Stream Families

### Segmented Message Protocols

Examples:

- ISO-TP over CAN
- any transport where one logical message is explicitly split across multiple frames

These are simpler because they have a natural end condition.

Required behavior:

- start detection
- continuation handling
- sequence validation
- timeout or reset policy
- emission of one complete payload once assembly finishes

This should be implemented first.

### Rolling Byte Streams

Examples:

- TCP application protocols
- delimiter-based streams
- header-then-length streams
- parser-driven streams where partial decode determines whether more bytes are needed

These require both accumulation and framing.

Useful built-in framing modes:

- fixed-size
- length-prefixed
- delimiter-terminated
- header-then-length
- parser-driven framing based on incremental decode

## Parser Contract

The current parser API is effectively terminal:

- `parse_buffer(buffer) -> Option<ProcessedState>`

That is not enough for streaming support because it cannot distinguish:

- final success
- partial parse that needs more bytes
- malformed data
- no matching protocol

`binary_parser` should move to an incremental result model.

Recommended shape:

```text
ParseAttemptResult
- Final { state, consumed_bits }
- NeedMore { state, minimum_additional_bits: Option<u64> }
- NoMatch
- Error { recoverable: bool, reason }
```

Meaning:

- `Final` means one logical decode unit was fully recognized.
- `consumed_bits` tells the caller how much buffered data can be retired.
- `NeedMore` means the current parse is still valid and can continue once the buffer grows.
- `NoMatch` means there was no valid protocol entry point.
- `Error` means the buffer is invalid for the current parse path.

## Resume Should Reuse Existing Parser State

After reviewing the current parser code, the key conclusion is that we do not need a separate checkpoint abstraction as the primary model.

Most continuation data already exists inside parser state:

- `buffer_position`
- parser-owned state values
- accumulated schema instances
- decoded variable instances

So the missing feature is not “invent checkpoint objects.” The missing feature is “make existing parse state resumable against a larger buffer.”

That is the core architectural change.

## Resume On A Larger Buffer

For TCP-like streams, restarting from byte zero every time more data arrives is not a good long-term design. It may work functionally, but it will scale poorly.

The parser should support one of these shapes:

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
  participant S as Stream layer
  participant L as Lua
  participant P as binary_parser

  S->>L: optional shaping and injected state
  L-->>S: buffer hints plus state values
  S->>P: start_parse(buffer[0..N], state)
  P-->>S: NeedMore { state }
  S->>S: append more bytes
  S->>L: optional shaping and state delta
  L-->>S: updated hints
  S->>P: resume_parse(state, buffer[0..N+M], state_delta)
  P-->>S: Final or NeedMore or Error
```

## Stable Frontier

Resumable state should only be returned when the parser has reached a stable frontier.

That means:

- earlier bytes have already been committed to one parse path
- the parser knows what it is waiting for next
- extending the buffer cannot invalidate the accepted prefix

Good frontier:

- a validated prefix plus a known missing field or length dependency

Bad frontier:

- speculative parsing that may still require backtracking
- unresolved branches where earlier bytes could still change the parse path

So the parser needs more than a raw cursor. It needs a stable frontier.

## Buffer Implications

Right now `Buffer` is immutable and `ParseState` holds an `Arc<Buffer>`. That means resumable parsing requires one of these changes:

- let `ParseState` rebind to a larger replacement buffer that preserves the old prefix and adds new bytes
- make `Buffer` appendable or layered
- introduce a growable stream-backed buffer view

I would start with the simplest workable option: keep `Buffer` logically immutable and allow `ParseState` to swap to a larger replacement buffer.

## Stream Layer Responsibilities

The stream layer should be a first-class Rust module or crate.

It should own:

- stream key generation
- stream state storage
- byte or segment accumulation
- timeout and eviction policy
- invocation of optional Lua shaping or state injection
- calls into `binary_parser`
- trimming of consumed bytes after final decode
- persistence of partial state when more bytes are needed
- resync or drop behavior on invalid data

Suggested state shape:

```text
StreamState
- key
- protocol_family
- created_at
- updated_at
- last_message_index
- buffer
- parser_state
- assembly_metadata
- pending_expected_length
- status
```

`assembly_metadata` can contain protocol-specific transport fields such as:

- ISO-TP sequence number
- total expected length
- TCP contiguous byte offset
- direction
- session markers

## Decode Flow

```mermaid
sequenceDiagram
  participant M as Lower-layer message
  participant T as Stream layer
  participant R as Stream state store
  participant L as Lua
  participant P as binary_parser

  M->>T: ingest(message)
  T->>R: load state by stream key
  R-->>T: state
  T->>T: append bytes or segment data
  T->>L: optional shaping and injected state
  L-->>T: candidate buffer plus state values
  T->>P: parse or resume
  alt final
    P-->>T: Final { consumed_bits }
    T->>T: trim consumed prefix
    T->>R: persist updated state
  else need more
    P-->>T: NeedMore { state }
    T->>R: persist partial state
  else no match or error
    P-->>T: NoMatch or Error
    T->>T: drop, resync, or mark failed
  end
```

## ISO-TP Worked Example

If we implement this architecture for ISO-TP first, the whole system becomes much easier to reason about because ISO-TP has explicit transport structure.

Assume the lower-layer capture contains these CAN frames on one conversation:

```text
Frame 101
CAN ID 0x7E8
Data: 10 0D 62 F1 90 57 30 30  

Frame 102
CAN ID 0x7E8
Data: 21 30 30 30 30 30 30 31
```

Interpretation:

- `0x10 0x0D` is an ISO-TP first frame announcing a 13-byte payload
- the first frame carries the first 6 payload bytes
- `0x21` is a consecutive frame with sequence number 1
- the second frame carries the remaining 7 payload bytes
- once all 13 bytes are assembled, the stream layer emits one logical ISO-TP payload to the parser

Assembled payload:

```text
62 F1 90 57 30 30 30 30 30 30 30 30 31
```

That is the payload `binary_parser` should ultimately see. The parser should not need to understand ISO-TP fragmentation details.

### Stream Key

The Rust stream layer first computes a stable stream key.

For ISO-TP over CAN, a reasonable first key is:

```text
StreamKey {
  protocol_family: "isotp",
  bus: 0,
  can_id: 0x7E8,
  direction: "rx"
}
```

This can become richer later if addressing mode or session context matters, but it is enough for a first implementation.

### State After First Frame

When the first frame arrives, the stream layer creates or updates stream state:

```text
StreamState {
  key: isotp:bus0:0x7E8:rx,
  buffer: [62 F1 90 57 30 30],
  parser_state: None,
  assembly_metadata: {
    frame_type: first_frame,
    expected_payload_length: 13,
    collected_payload_length: 6,
    next_sequence_number: 1
  },
  status: waiting_for_continuation
}
```

At this point there is nothing useful to give `binary_parser` yet. The stream layer knows the transport unit is incomplete.

So the result is effectively:

```text
NeedMoreTransportData
```

This is intentionally a stream-layer concern, not a parser-layer concern.

### State After Consecutive Frame

When the consecutive frame arrives:

- the stream key matches the existing ISO-TP state
- the sequence number is validated
- the new payload bytes are appended
- collected length now reaches expected length

Updated state:

```text
StreamState {
  key: isotp:bus0:0x7E8:rx,
  buffer: [62 F1 90 57 30 30 30 30 30 30 30 30 31],
  parser_state: None,
  assembly_metadata: {
    frame_type: complete,
    expected_payload_length: 13,
    collected_payload_length: 13,
    next_sequence_number: 2
  },
  status: ready_to_decode
}
```

Now the stream layer can invoke the protocol parser.

### Parser Handoff

At the handoff boundary, Rust has already finished transport assembly.

The parser sees a single logical payload and optional injected state:

```text
Injected parser state
- transport.protocol = "isotp"
- transport.source_can_id = 0x7E8
- transport.direction = "rx"
- transport.payload_length = 13
```

Call shape:

```text
start_parse(assembled_payload, injected_state) -> ParseAttemptResult
```

If the payload matches a UDS response schema, the parser returns:

```text
Final {
  state,
  consumed_bits: 13 * 8
}
```

The stream layer then:

- emits one decoded logical unit
- marks the ISO-TP assembly complete
- clears or retires the stream state

### Provenance Back To Source Messages

We also need a way to trace any value shown on the parent protocol back to the underlying source messages.

That means a decoded value should not only carry its semantic meaning. It should also carry provenance.

For streaming protocols, provenance should answer:

- which lower-layer messages contributed bytes to this decoded unit
- which byte ranges from those messages were consumed
- which byte range in the assembled logical payload produced this field
- whether the value is final or only provisional

Suggested shape:

```text
ValueProvenance
- logical_range
  - start_byte
  - end_byte_exclusive
- source_segments[]
  - message_index
  - protocol
  - source_offset
  - length
- status
  - provisional | final
```

And at the decoded field level:

```text
DecodedField
- path
- value
- display_value
- provenance
```

For the ISO-TP example above, the assembled logical payload is:

```text
offset  value
0       62
1       F1
2       90
3       57
4       30
5       30
6       30
7       30
8       30
9       30
10      30
11      30
12      31
```

Source contribution map:

```text
Frame 101 payload contribution
- assembled bytes 0..6
- came from CAN data bytes 2..8

Frame 102 payload contribution
- assembled bytes 6..13
- came from CAN data bytes 1..8
```

So if the parent decoded protocol exposes:

```text
uds.service = 0x62
uds.did = 0xF190
uds.vin_chunk = "W00000001"
```

the provenance can be represented as:

```text
uds.service
- logical_range: 0..1
- source_segments:
  - { message_index: 101, protocol: "can", source_offset: 2, length: 1 }

uds.did
- logical_range: 1..3
- source_segments:
  - { message_index: 101, protocol: "can", source_offset: 3, length: 2 }

uds.vin_chunk
- logical_range: 3..13
- source_segments:
  - { message_index: 101, protocol: "can", source_offset: 5, length: 3 }
  - { message_index: 102, protocol: "can", source_offset: 1, length: 7 }
```

This is the critical capability if we want the UI to let a user click a value on the parent protocol and answer:

- which lower-layer frame did this come from
- which bytes in that frame produced it
- did this field span multiple source messages

That traceability should be first-class. It should not be reconstructed heuristically in the UI.

### Compressed Provenance Storage

If we store full `source_segments` on every decoded field, the metadata will grow too quickly.

We need a compressed representation.

The simpler and better approach is to store `static_schema` instances for every decoded message and derive field provenance from the schema itself when needed.

This should be the universal storage model, not something reserved only for multi-message assembly.

That means:

- a normal single-source decoded message stores the `static_schema` instance that produced it
- a multi-message decoded message stores multiple contributing `static_schema` instances
- field provenance is always derived from schema layout plus stored schema instances

So we do not need to reference every decoded field directly.

Instead, for each decoded message we store one or more schema instances:

```text
StaticSchemaInstance
- schema_instance_id
- message_index
- protocol
- start_offset
- end_offset_exclusive
- schema_id
```

Then, when we need to explain where a parent value came from, we do not look up a stored field reference table.

We instead:

- find the schema instances that contributed to the decoded message
- inspect the variables inside the schema
- map the decoded field's logical range back through those schema-instance ranges

So the storage model becomes:

```text
DecodedMessage
- message_id
- decoded_protocol
- schema_instances[]
- decoded_state
```

This gives us two useful properties:

- per-message provenance is stored once
- field provenance can be reconstructed from the schema definition instead of duplicated as metadata

For a normal non-stream decoded message, this is just the trivial case:

```text
DecodedMessage {
  message_id: 101,
  decoded_protocol: "ipv4",
  schema_instances: [
    {
      schema_instance_id: 1,
      message_index: 101,
      protocol: "ethernet",
      start_offset: 14,
      end_offset_exclusive: 34,
      schema_id: "ipv4"
    }
  ],
  decoded_state: ...
}
```

For a multi-message decode such as ISO-TP, the only difference is that `schema_instances[]` has more than one entry.

For the ISO-TP example, the stored schema-instance list could be:

```text
I1 = {
  schema_instance_id: 1,
  message_index: 101,
  protocol: "can",
  start_offset: 2,
  end_offset_exclusive: 8,
  schema_id: "isotp.payload_fragment"
}

I2 = {
  schema_instance_id: 2,
  message_index: 102,
  protocol: "can",
  start_offset: 1,
  end_offset_exclusive: 8,
  schema_id: "isotp.payload_fragment"
}
```

Now suppose the parent decoded protocol exposes:

```text
uds.service
uds.did
uds.vin_chunk
uds.service = 0x62
uds.did = 0xF190
uds.vin_chunk = "W00000001"
```

To trace `uds.did`, we do not need a stored field-level provenance entry.

We can derive it by:

- reading the UDS schema
- finding that `did` occupies logical bytes `1..3`
- projecting logical bytes `1..3` back through the contributing schema-instance ranges

That tells us `uds.did` came entirely from message `101`.

Likewise, `uds.vin_chunk` spans logical bytes `3..13`, so its value maps partly into schema instance `I1` and partly into schema instance `I2`.

This is much more compact than repeating field-level source metadata on every decoded value.

It also gives the UI a simple lookup model:

- resolve the contributing schema instances for the decoded message
- use the schema definition to compute the field's logical byte range
- highlight the corresponding source messages and byte ranges
- show whether a parent value came from one message or many

This compression matters even more for TCP-like streams, where many decoded fields may point into the same assembled buffer and the same underlying source spans.

So the recommended storage model is:

- one `schema_instances` list per decoded message
- field provenance derived from schema layout plus schema-instance ranges
- optional expansion to explicit field-level provenance only when the UI or export layer needs it

### Root Message Annotations

This same provenance model also makes partial root-message decoding safe.

For example, after only Frame 101 arrives, the root CAN message could already show:

```text
transport.protocol = "isotp"
transport.frame_type = "first_frame"
transport.expected_length = 13
preview.uds.service = 0x62
preview.uds.did = 0xF190
```

But those preview values should be marked as:

```text
status = provisional
source_segments = [Frame 101 only]
```

Once Frame 102 arrives and the assembled decode finishes, the final parent protocol fields can be emitted with:

```text
status = final
source_segments = [Frame 101, Frame 102]
```

That gives us a clean model where:

- root messages can show early meaning
- parent protocols can show final meaning
- every displayed value can be traced back to the underlying messages
- provisional and final values are clearly distinguished

### Optional Lua Role

Lua is optional here.

For ISO-TP, Lua is not needed for core transport reassembly. Rust should do that directly.

If Lua is used at all, it should only do protocol-local shaping such as:

- mapping transport metadata into parser state fields
- normalizing addressing mode details
- applying a protocol-specific payload transform before decode

Lua should not own:

- first-frame detection
- sequence number tracking
- timeout behavior
- stream eviction

### Error Cases

This example also shows how errors should be split.

Transport-layer errors handled by the stream layer:

- consecutive frame arrives with wrong sequence number
- timeout expires before remaining frames arrive
- announced payload length exceeds configured limits
- another first frame arrives before the previous assembly finishes

Parser-layer errors handled by `binary_parser`:

- assembled payload does not match any entry point
- payload is structurally invalid for the selected schema
- parser reaches a recoverable or unrecoverable decode error

That boundary is important. ISO-TP assembly failure is not the same thing as application payload decode failure.

### Why ISO-TP Is A Good First Target

ISO-TP is the right first implementation because it exercises the whole architecture without the ambiguity of TCP-style rolling streams.

It forces us to define:

- stream keys
- stream state lifecycle
- accumulation rules
- completion rules
- error and timeout handling
- parser handoff

But it does not yet require:

- delimiter scanning
- parser-driven framing
- arbitrary buffer trimming and resync on rolling byte streams

So ISO-TP is the cleanest first proof that the system split is correct.

## Integration Points

The clean split in this repo is:

- `message_parser` remains the orchestration layer
- `protocol_to_hook` continues compiling protocol definitions into runtime hooks
- `binary_parser` gains incremental and resumable behavior
- a new crate or module owns stream lifecycle and buffering

Reasonable names:

- `stream_assembler`
- `derived_messages`

I would keep stream lifecycle outside `binary_parser`. The parser should decode. The stream layer should decide when and how to call it.

## Rollout

### Phase 1

Build the Rust stream lifecycle layer.

Deliverables:

- stream key model
- stream state map
- timeout and eviction policy
- first segmented-message implementation

### Phase 2

Extend `binary_parser`.

Deliverables:

- `ParseAttemptResult`
- resumable parser state
- consumed-length reporting
- larger-buffer resume support

### Phase 3

Add rolling-stream framing helpers.

Deliverables:

- fixed-size mode
- length-prefixed mode
- delimiter mode
- parser-driven framing mode

### Phase 4

Add Lua integration.

Deliverables:

- predefined-state injection contract
- protocol-local shaping hooks
- tests for partial, resumed, and malformed streams

### Phase 5

Expose diagnostics.

Deliverables:

- stream inspection in logs
- timeout and drop stats
- traceability from source messages to emitted decode units

## Final Recommendation

If reduced to one paragraph:

Netalizer should add a Rust stream layer that owns stream lifecycle and buffering, let Lua participate only in protocol-local shaping and injected state, and extend `binary_parser` so it can return `Final`, `NeedMore`, `NoMatch`, or `Error` while resuming from its existing parser state on a larger buffer. That gives you a practical path for TCP, ISO-TP, and future stream-like protocols without hiding core transport behavior inside scripts.
