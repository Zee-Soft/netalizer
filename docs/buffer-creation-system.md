# Buffer Creation System

This document describes how Netalizer will support creating new buffers from decoded protocol data. It covers how the system works for both known-length protocols (ISO-TP) and unknown-length protocols (TCP), and how it integrates with the existing codebase.

## Core Concept

Today, `binary_parser` decodes a single immutable buffer ("buffer 0") in one pass. The parse flow is:

```text
raw bytes → Buffer → ParseState::initialize() → parse_message(ROOT_TAG) → ProcessedState
```

That works when one input message contains one complete decodable payload. It breaks for protocols where the next-layer payload is either:

- split across multiple lower-layer messages (ISO-TP)
- accumulated over time with no declared length (TCP application protocols)

The buffer creation system sits **outside** the current single-message decode loop. It adds a layer that:

1. decodes buffer 0 as normal
2. inspects the decoded result for protocols that need to create new buffers
3. manages those new buffers across multiple messages
4. hands completed buffers back into `binary_parser` for decoding

```mermaid
flowchart TD
  A[Raw message arrives] --> B[Decode buffer 0]
  B --> C{Protocol creates a new buffer?}
  C -->|no| D[Done — single-message decode]
  C -->|yes| E[Create PendingBuffer]
  E --> F{BufferStatus?}
  F -->|InProgress| G[Accumulate data]
  G --> H{Expected length reached?}
  H -->|no| I[Wait for more messages]
  H -->|yes| J[Status → Complete]
  F -->|ForLoop| K[Append data, call hooks]
  K --> L{Hooks reach end state?}
  L -->|no — NeedMore| M[Wait for more messages]
  L -->|yes — Final| N[Cut buffer at consumed position<br>Status → Complete]
  F -->|Complete| O[Activate hooks — decode assembled buffer]
  J --> O
  N --> O
```

## How It Maps To Current Code

### Current Parse Flow

```rust
// message_parser/src/lib.rs
pub fn parse_buffer(&self, buffer: Arc<Buffer>) -> Option<Arc<RwLock<dyn ProcessedState>>>

// binary_parser/src/parser/mod.rs
pub fn parse_buffer(&self, buffer: Arc<Buffer>) -> Option<Arc<RwLock<dyn ProcessedState>>> {
    let state = ParseState::initialize(buffer, self.hooks.clone());
    self.parse_message(state, &ROOT_TAG)
}
```

`ParseState::initialize` wraps the raw bytes in an immutable `Arc<Buffer>`, creates a root `StaticSchema` spanning the entire buffer, and parses it. Hooks match against decoded state values and trigger sub-schema parsing at their hook locations.

### What Stays The Same

- `Buffer` remains immutable. Each buffer creation produces a new `Buffer` instance.
- `Parser`, `ParseState`, `Hook`, `Hooks`, and schema parsing are unchanged.
- ANDF YAML definitions, `protocol_to_hook`, and the hook expression system stay as-is.
- Single-message protocols continue to work exactly as today.

### What Is New

A new orchestration layer sits between the message source and `parser.parse_buffer()`. It:

- receives decoded `ProcessedState` from buffer 0
- detects buffer-creation triggers (protocol-specific)
- manages a map of in-progress buffers keyed by stream identity
- feeds completed buffers back into `parser.parse_buffer()` for next-layer decoding

## Buffer Status

Every `PendingBuffer` has a `BufferStatus` that drives what the system does next. There are three statuses:

### InProgress

The buffer is accumulating data. The system does **not** attempt to decode it — it just waits for more messages.

Used when the protocol declares the total payload length upfront (known-length protocols like ISO-TP). The buffer has an `expected_bytes` value, and the system auto-transitions to `Complete` when that many bytes have been appended.

Characteristics:

- first message announces total payload length
- subsequent messages carry continuation data
- the buffer is not decoded until it reaches the declared length
- decoding is a single `parse_buffer()` call on the completed buffer

Example: ISO-TP first frame `0x10 0x0D` announces 13 bytes. The system creates a pending buffer with `status: InProgress` and `expected_bytes: 13`. As continuation frames arrive and bytes are appended, the system checks `data.len() >= expected_bytes`. When reached, the status auto-transitions to `Complete`.

### ForLoop

The buffer does not know its own length. After each append, the system calls the hooked child protocols on the accumulated buffer and checks if they reach an end state.

The mechanism: create a `Buffer` from the current accumulated data, call `parser.parse_buffer()` (which runs any matching hooks), and inspect the `ParseAttemptResult`:

- **`Final { consumed_bits }`** — the hooked protocol successfully decoded. The buffer is complete. The system cuts it at `consumed_bits / 8` bytes, transitions to `Complete`, and keeps any remaining bytes for the next message.
- **`NeedMore`** — the hooked protocol started parsing but ran out of data. Stay in `ForLoop`, wait for more segments.
- **`NoMatch`** — no protocol matched the buffer contents. Handle accordingly.

Used for unknown-length stream protocols (TCP carrying application protocols).

Example: TCP carries SOME/IP. Each TCP segment appends bytes to the stream buffer. After each append, the system trial-parses. When the SOME/IP schema consumes all its expected fields and produces `Final { consumed_bits: 320 }`, the system knows the first message is 40 bytes. It emits the decoded result, trims the buffer, and if remaining bytes exist, immediately trial-parses again (pipelining).

### Complete

The buffer is ready. The system activates hooks — it creates a new `ParseState` backed by the assembled buffer and feeds it into child protocol hooks for decoding.

This is a terminal state for the current buffer. After decoding, the buffer is consumed. (For ForLoop buffers that had leftover bytes, a new `PendingBuffer` may already be in progress with the remainder.)

### Status Transitions

```text
InProgress ──(expected_bytes reached)──→ Complete
ForLoop ───(hooks return Final)────────→ Complete
Complete ──(hooks activated, buffer consumed)──→ [done]
```

## How A User Implements A Streaming Protocol

There are two categories:

### Category 1: ANDF-Defined (ISO-TP, DoIP, etc.)

Most streaming protocols can be defined entirely in ANDF YAML. The user does not need to write Rust code.

The design uses **two hooks** that chain together:

1. **Hook 1: Standard ANDF decoding** — a normal `type: group` (or switch/else_if) that decodes the raw protocol frame format using declarative YAML. This is no different from any other protocol. It produces decoded fields and exposes a `type: hook` payload variable.

2. **Hook 2: Lua buffer creator** — a `type: lua` hook that attaches to the payload hook point from Hook 1. It receives all the already-decoded fields as input and uses them to manage buffer assembly. It exposes its own `type: hook` variable backed by the assembled buffer, which higher-level protocols hook into.

This separation is important because:

- the basic frame format decoding stays declarative — no Lua needed for simple bit parsing
- the Lua script only handles assembly logic, and it gets clean access to already-decoded fields (`isotp.pci_type`, `isotp.data_length`, etc.) instead of doing raw bit manipulation
- it follows the existing hook chain pattern naturally

#### Example: ISO-TP

**File 1: `isotp.yml` — standard protocol decoding**

```yaml
version: 1.0.0
hooks:
  # Single frame (PCI type 0)
  - expression: (can.data >> (can.dlc * 8 - 4)) == 0x0
    location: can.data
    decoding:
      name: ISO-TP Single Frame
      tag: isotp
      type: group
      fields:
        - name: PCI type
          tag: pci_type
          length: 4
        - name: Data length
          tag: data_length
          length: 4
        - name: Payload
          tag: payload
          type: hook
          length: isotp.data_length * 8

  # First frame (PCI type 1)
  - expression: (can.data >> (can.dlc * 8 - 4)) == 0x1
    location: can.data
    decoding:
      name: ISO-TP First Frame
      tag: isotp
      type: group
      fields:
        - name: PCI type
          tag: pci_type
          length: 4
        - name: Data length
          tag: data_length
          length: 12
        - name: Payload bytes
          tag: raw_payload_bytes
          length: can.data:length - 16

  # Consecutive frame (PCI type 2)
  - expression: (can.data >> (can.dlc * 8 - 4)) == 0x2
    location: can.data
    decoding:
      name: ISO-TP Consecutive Frame
      tag: isotp
      type: group
      fields:
        - name: PCI type
          tag: pci_type
          length: 4
        - name: Sequence number
          tag: sequence
          length: 4
        - name: Payload bytes
          tag: raw_payload_bytes
          length: can.data:length - 8

  # Flow control (PCI type 3)
  - expression: (can.data >> (can.dlc * 8 - 4)) == 0x3
    location: can.data
    decoding:
      name: ISO-TP Flow Control
      tag: isotp
      type: group
      fields:
        - name: PCI type
          tag: pci_type
          length: 4
        - name: Flow status
          tag: flow_status
          length: 4
        - name: Block size
          tag: block_size
          length: 8
        - name: Separation time
          tag: st_min
          length: 8
```

This is a completely standard ANDF file. It decodes all four ISO-TP frame types into clean fields. The single frame exposes `isotp.payload` as `type: hook` — for single frames, higher protocols can hook directly without any Lua involvement.

**File 2: `isotp_assembler.yml` — Lua buffer creator**

```yaml
version: 1.0.0
hooks:
  # Hooks into the ISO-TP payload for multi-frame assembly
  - expression: isotp.pci_type == 0x1 || isotp.pci_type == 0x2
    location: isotp.raw_payload_bytes
    decoding:
      name: ISO-TP Assembler
      tag: isotp_assembler
      type: lua
      creates_buffer: true
      fields:
        - name: Assembled Payload
          tag: payload
          type: hook
          length: isotp.data_length * 8
      lua: |
        function on_message(state, buffer_manager)
            local buf = buffer_manager:get_buffer(
                state:get("frame.network"),
                state:get("can.id")
            )

            local pci = state:get("isotp.pci_type")

            if pci == 0x1 then
                -- First frame: set expected length, append first payload bytes
                buf:set_expected_length(state:get("isotp.data_length"))
                buf:append(state:get_payload("isotp.raw_payload_bytes"))

            elseif pci == 0x2 then
                -- Consecutive frame: append payload bytes
                buf:append(state:get_payload("isotp.raw_payload_bytes"))
            end
        end
```

The Lua hook attaches to `isotp.raw_payload_bytes` — the hook point exposed by Hook 1. It receives already-decoded fields like `isotp.pci_type` and `isotp.data_length` — no raw bit manipulation needed. It only runs for first frames and consecutive frames (the expression filters).

The Lua script does not need to return a status. After the script runs, the `BufferManager` inspects the buffer and auto-detects the `BufferStatus` transition:

- if `buf:set_buffer()` was called → status transitions to `Complete`
- if `buf:append()` was called and `expected_bytes` is reached → status transitions to `Complete`
- if `buf:append()` was called and `expected_bytes` is not reached → status stays `InProgress`
- if no buffer method was called → no status change

When the status is `Complete`, the assembled buffer backs `isotp_assembler.payload`, which is a `type: hook` that higher-level protocols (UDS, etc.) hook into.

#### The Hook Chain

```text
can.data
  └─ Hook 1: isotp.yml (standard ANDF decode)
       ├─ isotp.pci_type = 0
       │   └─ isotp.payload (type: hook) ← UDS hooks here directly (single frame)
       │
       ├─ isotp.pci_type = 1 or 2
       │   └─ isotp.raw_payload_bytes
       │        └─ Hook 2: isotp_assembler.yml (type: lua)
       │             └─ isotp_assembler.payload (type: hook) ← UDS hooks here (multi-frame)
       │
       └─ isotp.pci_type = 3
            └─ (flow control — no payload)
```

#### What The Lua Script Receives

Because Hook 2 runs after Hook 1 has already decoded the frame, the Lua script has access to all decoded fields via `state:get()`:

- `isotp.pci_type` — already parsed as a 4-bit field
- `isotp.data_length` — already parsed (12 bits for first frame, 4 bits for single frame)
- `isotp.sequence` — already parsed for consecutive frames
- `isotp.raw_payload_bytes` — the raw payload bytes from the current frame
- `can.id`, `frame.network`, etc. — any field from earlier in the decode chain

The Lua script never needs to do bit shifting or byte extraction for protocol fields. It only orchestrates buffer assembly using values the declarative parser already produced.

#### `type: lua` Semantics

The `type: lua` field type works like `type: group` with two differences:

1. **The `lua` property contains the full Lua script inline.** YAML `|` block scalar syntax keeps it readable.
2. **`creates_buffer: true`** indicates this decoding manages buffer creation for streaming/multi-message protocols.

The `fields` inside a `type: lua` block are normal field declarations. They can include `type: hook` variables, regular variables, groups, etc. The key difference is that the Lua script controls when and how the hook variable's backing buffer is populated.

A `type: lua` decoding without `creates_buffer` is just a Lua-driven decoder — useful for protocols with complex logic that is awkward to express in YAML but does not involve streaming.

### How `type: lua` Compiles

In `serde_decoding.rs`, this adds a new variant to the `Field` enum:

```rust
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case")]
pub enum Field {
    Group(Group),
    ElseIf(ElseIf),
    Hook(Hook),
    Switch(Switch),
    Lua(LuaField),         // ← NEW
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LuaField {
    pub name: Option<String>,
    pub tag: Option<String>,
    pub aliases: Option<Vec<String>>,
    pub creates_buffer: Option<bool>,
    pub lua: String,                        // inline Lua script
    pub fields: Vec<Arc<DecodingSchema>>,   // child field declarations
}
```

When `protocol_to_hook` encounters `Field::Lua`, it:

1. compiles `fields` normally — including any child `type: hook` variables
2. stores the Lua source string on the `LuaSchemaInitializer`
3. produces a `LuaSchemaInitializer` instead of a `VariableSchemaInitializer`
4. if `creates_buffer: true`, marks the hook as buffer-creating

At runtime, `LuaSchema.parse()` (currently a placeholder) executes the inline Lua script via `mlua`. The script receives access to the already-decoded parser state and a `buffer_manager` API for assembly.

### When The Buffer Is Complete

After the Lua script runs, the `BufferManager` checks whether the buffer is complete. If it is:

1. the assembled bytes become a new `Arc<Buffer>`
2. the `type: hook` variable (`isotp_assembler.payload`) now points to this new buffer
3. higher-level protocols (UDS, DoIP diagnostic, etc.) hook into it exactly as they would hook into `tcp.payload` or `udp.payload`

If the buffer is not complete, the hook variable is not populated and no child protocol runs for this message.

No Rust changes are needed to add ISO-TP or any similar segmented protocol. The user writes two YAML files: one for frame decoding (pure declarative), one for buffer assembly (Lua).

### Category 2: Hardcoded (TCP)

Some protocols are fundamentally different and need to be hardcoded in Rust. TCP is the primary example because:

- TCP reassembly depends on sequence numbers, ACKs, window management, and retransmissions
- TCP does not know the application payload length — it requires `ForLoop` status
- TCP reassembly interacts with IP fragmentation
- the performance and correctness requirements are high

For TCP, the buffer creation logic lives in Rust as a `BufferCreator` implementation. The ANDF YAML file for TCP stays as-is — it only decodes the TCP header fields. The Rust-side `TcpBufferCreator` handles stream reassembly separately.

The TCP YAML already defines `tcp.payload` as `type: hook`:

```yaml
# existing tcp.yml (unchanged)
- name: Payload
  tag: payload
  length: "ip.payload:length - ( ^.offset * 4 * 8 )"
  type: hook
```

Higher-level protocols (SOME/IP, HTTP, etc.) hook into `tcp.payload` as normal. The difference is that for TCP, the bytes behind `tcp.payload` may come from a reassembled stream buffer instead of the raw packet.

### Why This Split Makes Sense

| | ANDF + Lua | Hardcoded Rust |
|---|---|---|
| **Examples** | ISO-TP, DoIP, proprietary segmented protocols | TCP, SCTP |
| **When to use** | `InProgress` — explicit segmentation, simple assembly rules | `ForLoop` — complex state machines, performance-critical |
| **User writes** | YAML for frame decode + YAML with `type: lua` for assembly | Rust `BufferCreator` implementation |
| **Frame decoding** | Standard declarative ANDF (no Lua) | Standard declarative ANDF (no Lua) |
| **Assembly logic** | Lua script receives decoded fields, manages buffer | Rust owns stream lifecycle and reassembly |
| **Hook point** | `type: hook` variable on the Lua block, backed by assembled buffer | `type: hook` variable backed by reassembled stream |
| **Higher protocols** | Hook in the same way as today | Hook in the same way as today |

The critical design point: **from the perspective of higher-level protocols, there is no difference.** They hook into a `type: hook` variable. Whether the bytes came from the current packet, an ISO-TP assembly, or a TCP stream is invisible to them.

## How The Hook Variable Gets Its Buffer

Today, when the parser reaches a `NextSegment::Hook` node, it looks up registered hooks by tag and parses the sub-schema against the **same buffer** that the parent schema is using. The hook reads bytes starting at the current `buffer_position`.

For `type: lua` with `creates_buffer: true`, this changes. When the `BufferStatus` transitions to `Complete`, the assembled buffer is stored on the parser state. The `type: hook` variable inside the Lua block then creates a new `ParseState` backed by the assembled buffer and hands it to child protocols.

At the implementation level, `LuaSchema.parse()` stores the assembled buffer in a way that the subsequent `NextSegment::Hook` processing can detect:

```text
LuaSchema.parse():
    1. execute Lua script
    2. BufferManager auto-detects status from buffer operations
    3. if status is Complete:
        a. get assembled bytes from buffer_manager
        b. store assembled buffer in parser state (keyed by hook tag)
    4. continue to process child fields (including type: hook)

NextSegment::Hook processing:
    if state has an assembled buffer for this hook tag:
        create new ParseState backed by assembled buffer
        parse sub-schema against new state
    else:
        existing behavior: parse sub-schema against current buffer
```

The child protocol has no idea the bytes were assembled — it sees a normal `Buffer`.

## Buffer Creation Triggers

Buffer creation is driven by the decoded state of buffer 0. After decoding the lower-layer message, the orchestration layer checks whether any protocol has signaled that it wants to create or extend a buffer.

### How Triggers Work In Each Category

**ANDF + Lua triggers:**

The Lua script is invoked during parsing when the parser reaches the `type: lua` hook. By this point, Hook 1 has already decoded the frame fields. The Lua script reads those decoded values via `state:get()` and tells the `buffer_manager` what to do: create, append, or finalize. The result is immediate — no post-decode inspection needed.

**Rust hardcoded triggers:**

The Rust `BufferCreator` is invoked by the orchestration layer after buffer 0 is decoded. It inspects the `ProcessedState` and decides whether to create, extend, or finalize a pending buffer.

Both paths converge at the same point: a completed buffer that gets fed into `parser.parse_buffer()`.

## Stream Identity

Each in-progress buffer needs a stable key so continuation messages route to the correct buffer. Without this, all ISO-TP frames would land in one shared buffer regardless of arb ID.

### How Keys Work

The Lua script calls `buffer_manager:get_buffer(...)` with the key components as arguments. The `BufferManager` hashes them into a `BufferKey`, finds or creates the `PendingBuffer` for that key, and returns a handle to it. All subsequent operations (`append`, `is_complete`, etc.) happen on that handle.

```lua
local buf = buffer_manager:get_buffer(
    state:get("frame.network"),   -- bus number
    state:get("can.id")           -- arbitration ID
)
```

This means:

- CAN ID `0x7E8` on bus 0 gets its own buffer
- CAN ID `0x7E0` on bus 0 gets a separate buffer
- CAN ID `0x7E8` on bus 1 gets yet another buffer

On a first frame (`pci == 1`), `get_buffer()` creates a new pending buffer. On a consecutive frame (`pci == 2`), `get_buffer()` returns the existing buffer for that key. The Lua script then calls `buf:append()` etc. on the returned handle.

### Key Structure

```text
BufferKey {
    protocol_family: String,       // "isotp", "tcp", etc. (derived from the hook tag)
    components: Vec<u64>,          // the values passed to get_buffer()
}
```

Examples:

| Protocol | `get_buffer()` arguments | Resulting key |
|----------|-----------------------|---------------|
| ISO-TP | `frame.network`, `can.id` | `isotp:[0, 0x7E8]` |
| ISO-TP (extended addressing) | `frame.network`, `can.id`, `isotp.target_address` | `isotp:[0, 0x7E8, 0x01]` |
| DoIP | `doip.source_address`, `doip.target_address` | `doip:[0x0E80, 0x1000]` |

For hardcoded Rust protocols (TCP), the `BufferCreator` trait computes the key directly from decoded state — same concept, different implementation path.

## Orchestration Layer

### Data Structures

```text
BufferStatus {
    InProgress { expected_bytes: Option<u64> },  // accumulate, auto-complete when length reached
    ForLoop,                                      // trial-parse hooks after each append
    Complete,                                     // ready — activate hooks
}

PendingBuffer {
    key: BufferKey,
    status: BufferStatus,
    data: Vec<u8>,
    source_messages: Vec<SourceContribution>,
    created_at: Instant,
    updated_at: Instant,
}

SourceContribution {
    message_index: u64,
    source_byte_offset: u64,
    length: u64,
}
```

### Buffer Manager

```text
BufferManager {
    pending: HashMap<BufferKey, PendingBuffer>,
    timeout: Duration,
}

impl BufferManager {
    fn on_message_decoded(&mut self, state: &ProcessedState, message_index: u64)
        -> Vec<BufferEvent>;
    fn tick(&mut self) -> Vec<BufferEvent>;  // timeout eviction
}

BufferEvent {
    BufferCreated { key },
    BufferExtended { key },
    BufferReady { key, buffer: Arc<Buffer> },
    BufferTimeout { key },
    BufferError { key, reason },
}
```

This sits at the `message_parser` level — one layer above `binary_parser`.

## Detailed Flow: Known-Length / InProgress (ISO-TP)

### Message 1: First Frame Arrives

```text
Raw CAN frame → decode buffer 0
  → Frame { type: CAN, network: 0, Payload: ... }
    → CAN { id: 0x7E8, data: [10 0D 62 F1 90 57 30 30] }
      → Hook 1 (isotp.yml): ISO-TP First Frame
          isotp.pci_type = 1
          isotp.data_length = 13
          isotp.raw_payload_bytes = [62 F1 90 57 30 30]
        → Hook 2 (isotp_assembler.yml): Lua runs
            buf = buffer_manager:get_buffer(frame.network, can.id)
            buf:set_expected_length(13)
            buf:append([62 F1 90 57 30 30])
```

The parse chain runs in one pass. Hook 1 decodes the ISO-TP first frame using standard ANDF. Hook 2 (Lua) fires because `isotp.pci_type == 1` matches its expression. The Lua script reads the already-decoded `isotp.data_length` and creates a pending buffer with `expected_bytes: 13`.

After the Lua script runs, the `BufferManager` auto-detects: `append()` was called but `expected_bytes` (13) has not been reached (only 6 bytes). The status stays `InProgress`. The `type: hook` variable (`isotp_assembler.payload`) is not populated yet. No higher-level decode happens.

Buffer state:

```text
PendingBuffer {
    key: isotp:bus0:0x7E8:rx,
    status: InProgress { expected_bytes: 13 },
    data: [62 F1 90 57 30 30],            // 6 bytes so far
    source_messages: [
        { message_index: 101, source_byte_offset: 2, length: 6 }
    ],
}
```

### Message 2: Consecutive Frame Arrives

```text
Raw CAN frame → decode buffer 0
  → Frame { type: CAN, network: 0, Payload: ... }
    → CAN { id: 0x7E8, data: [21 30 30 30 30 30 30 31] }
      → Hook 1 (isotp.yml): ISO-TP Consecutive Frame
          isotp.pci_type = 2
          isotp.sequence = 1
          isotp.raw_payload_bytes = [30 30 30 30 30 30 31]
        → Hook 2 (isotp_assembler.yml): Lua runs
            buf = buffer_manager:get_buffer(frame.network, can.id)
            buf:append([30 30 30 30 30 30 31])
```

After the Lua script runs, the `BufferManager` auto-detects: `append()` was called and `expected_bytes` (13) has been reached (13 == 13). The status transitions to `Complete`.

Buffer state:

```text
PendingBuffer {
    status: Complete,
    data: [62 F1 90 57 30 30 30 30 30 30 30 30 31],  // 13 bytes
    source_messages: [
        { message_index: 101, source_byte_offset: 2, length: 6 },
        { message_index: 102, source_byte_offset: 1, length: 7 },
    ],
}
```

### Decode The Completed Buffer

Because the status is `Complete`, the assembled buffer now backs `isotp_assembler.payload` (the `type: hook` variable inside the Lua block). The parser continues processing that hook node — it creates a new `ParseState` backed by the 13-byte assembled buffer and looks up registered hooks for `isotp_assembler.payload`.

```rust
// Internally, when the BufferStatus is Complete:
let assembled = Arc::new(Buffer::new(Arc::new(assembled_bytes)));
let new_state = ParseState::initialize(assembled, hooks);
parser.parse_message(new_state, &isotp_assembler_payload_tag);
```

If a UDS hook matches, it decodes the 13-byte payload as a normal single-buffer parse. UDS has no idea the bytes were assembled from two CAN frames.

### Summary Diagram

```mermaid
sequenceDiagram
    participant S as Message source
    participant P as binary_parser
    participant H1 as Hook 1: isotp.yml
    participant H2 as Hook 2: Lua assembler

    S->>P: CAN frame 101
    P->>H1: decode ISO-TP FF
    H1-->>P: pci_type=1, data_length=13, raw_payload_bytes
    P->>H2: Lua on_message()
    H2-->>P: InProgress (buffer: 6/13 bytes)

    S->>P: CAN frame 102
    P->>H1: decode ISO-TP CF
    H1-->>P: pci_type=2, sequence=1, raw_payload_bytes
    P->>H2: Lua on_message()
    H2-->>P: Complete (buffer: 13/13 bytes)
    P->>P: create Buffer from assembled bytes
    P->>P: parse_message(assembled_buffer) → UDS decoded
```

## Detailed Flow: Unknown Length / ForLoop (TCP)

### The Problem

TCP does not know how many bytes the application protocol needs. A single TCP segment might contain:

- a partial application message
- exactly one application message
- multiple application messages
- the tail of one message and the start of another

The only way to know when a message ends is to ask the hooked protocol.

### How ForLoop Works

After each TCP segment arrives:

1. decode buffer 0 to extract the TCP payload
2. append the TCP payload bytes to the stream buffer
3. attempt to decode the stream buffer
4. check the result:
   - **Final**: the protocol consumed N bytes — emit the decoded message, trim the buffer, check if remaining bytes contain another message
   - **NeedMore**: the protocol needs more data — wait for the next segment
   - **NoMatch / Error**: no protocol matched or data is malformed — handle accordingly

### Message 1: First TCP Segment

```text
Raw Ethernet frame → decode buffer 0
  → Frame { type: Ethernet, ... }
    → Ethernet → IPv4 → TCP { srcport: 30490, dstport: 30490, payload: [...] }
```

TCP payload is extracted. The orchestration layer:

1. computes stream key: `tcp:10.0.0.1:30490:10.0.0.2:30490`
2. no pending buffer exists → create one with `status: ForLoop`
3. append TCP payload bytes

Action:

```text
PendingBuffer {
    key: tcp:10.0.0.1:30490:10.0.0.2:30490,
    status: ForLoop,
    data: [first segment payload bytes],
    source_messages: [{ message_index: 201, ... }],
}
```

4. because status is `ForLoop`, immediately trial-parse:

```rust
let buffer = Arc::new(Buffer::new(Arc::new(current_data.clone())));
let result = parser.parse_buffer(buffer);  // returns ParseAttemptResult
```

If the parse returns `NeedMore` → stay in `ForLoop`, wait for next segment.

If the parse returns `Final { consumed_bits }` → the application message is complete. Cut the buffer at `consumed_bits / 8` bytes, transition to `Complete`.

### Message 2: Second TCP Segment

More payload bytes arrive. The orchestration layer:

1. looks up pending buffer by stream key
2. appends new bytes
3. creates a new `Buffer` from the accumulated data
4. attempts decode again

```text
PendingBuffer {
    status: ForLoop,
    data: [first segment bytes ++ second segment bytes],
    source_messages: [
        { message_index: 201, ... },
        { message_index: 202, ... },
    ],
}
```

If the hooked protocol (e.g., SOME/IP) finds a complete message in the buffer, it returns `Final { consumed_bits: N }`.

The orchestration layer then:

1. emits the decoded message
2. trims the first `N / 8` bytes from the buffer
3. if remaining bytes > 0, immediately attempts another decode (there may be a second message in the same buffer)
4. repeats until the buffer is empty or the next decode returns `NeedMore`

### Summary Diagram

```mermaid
sequenceDiagram
    participant S as Message source
    participant O as Orchestration layer
    participant P as binary_parser
    participant B as BufferManager

    S->>O: TCP segment 201
    O->>P: parse_buffer(frame_201)
    P-->>O: ProcessedState (TCP decoded)
    O->>B: on_message_decoded(state, 201)
    B->>B: create ForLoop buffer, append payload
    B->>P: parse_buffer(stream_buffer)
    P-->>B: NeedMore
    B-->>O: BufferCreated (waiting)

    S->>O: TCP segment 202
    O->>P: parse_buffer(frame_202)
    P-->>O: ProcessedState (TCP decoded)
    O->>B: on_message_decoded(state, 202)
    B->>B: append payload to stream buffer
    B->>P: parse_buffer(stream_buffer)
    P-->>B: Final { consumed_bits }
    B->>B: trim consumed bytes
    B-->>O: BufferReady → emit decoded message
```

## Parser Changes Required

The current `parse_buffer()` returns `Option<ProcessedState>` — either it decoded or it did not. For the `ForLoop` model, we need richer feedback.

### ParseAttemptResult

```text
ParseAttemptResult
- Final { state: ProcessedState, consumed_bits: u64 }
- NeedMore { state: ProcessedState, minimum_additional_bits: Option<u64> }
- NoMatch
- Error { recoverable: bool, reason: String }
```

- **Final**: decode succeeded. `consumed_bits` tells the caller exactly how much data was consumed, which matters for TCP where the buffer may contain more data beyond the first message.
- **NeedMore**: a valid parse path was found but the buffer ran out of data before the schema was satisfied. The existing `ParseState` can be held and resumed when more bytes arrive.
- **NoMatch**: no hook matched the buffer contents at the current position.
- **Error**: data matched a hook but was structurally invalid.

For `InProgress` buffers (ISO-TP), we do not need `NeedMore` at the parser level — the orchestration layer already knows when the buffer is complete (expected_bytes reached). A simple `parse_buffer()` call returning `Final` is sufficient.

For `ForLoop` buffers (TCP), `NeedMore` is essential because only the parser (via the hooked protocol schema) knows whether enough data is present.

### Resume Support

For TCP-style streams, re-parsing from byte 0 on every segment is wasteful. The parser should support resuming from existing state when the buffer grows.

Two options:

1. **Buffer swap**: keep the `ParseState` alive, replace its `Arc<Buffer>` with a larger one, resume parsing from where it left off.
2. **Re-parse**: create a fresh `Buffer` and `ParseState` each time. Simpler but slower for large streams.

Start with option 2 (re-parse). Move to option 1 as an optimization once the system works.

## Integration With Existing Codebase

### Where The Buffer Manager Lives

```text
                    ┌─────────────────────┐
                    │   message source     │
                    │  (pcap, socket, etc) │
                    └──────────┬──────────┘
                               │ raw bytes
                               ▼
                    ┌─────────────────────┐
                    │  message_parser      │
                    │  (orchestration)     │
                    │                     │
                    │  ┌───────────────┐  │
                    │  │ BufferManager │  │
                    │  └───────┬───────┘  │
                    │          │          │
                    │  ┌───────▼───────┐  │
                    │  │ binary_parser │  │
                    │  │ (byte decode) │  │
                    │  └───────────────┘  │
                    └─────────────────────┘
```

`BufferManager` lives at the `message_parser` crate level. It calls `Parser.parse_buffer()` for both buffer 0 and any created buffers. `binary_parser` remains a pure byte decoder with no knowledge of streaming or multi-message assembly.

### Protocol-Specific Logic

There are two paths depending on the protocol category:

**ANDF + Lua protocols** (ISO-TP, DoIP, etc.):

The Lua script is the buffer creator. It is invoked during parsing when the `type: lua` hook is reached — **after** the standard ANDF hook has already decoded the frame fields. The script receives a `buffer_manager` handle and calls methods on it:

```text
state:get("isotp.pci_type")             -- read already-decoded field values
state:get_payload("isotp.raw_payload_bytes") -- get raw bytes from a decoded payload field

local buf = buffer_manager:get_buffer(v1, v2, ...) -- get/create buffer by key
buf:set_expected_length(n)               -- set the expected byte count (InProgress mode)
buf:append(bytes)                        -- add bytes to the buffer
buf:set_buffer(bytes)                    -- set complete buffer directly (single frame)
buf:is_complete()                        -- check if expected length reached
```

The Lua script reads decoded field values — it never needs to do raw bit manipulation for protocol fields.

**Hardcoded Rust protocols** (TCP):

A Rust trait handles the buffer creation logic:

```text
trait BufferCreator {
    fn should_create_or_extend(&self, state: &ProcessedState, key: &BufferKey)
        -> Option<BufferAction>;
    fn extract_payload(&self, state: &ProcessedState) -> Option<Vec<u8>>;
    fn get_buffer_key(&self, state: &ProcessedState) -> Option<BufferKey>;
}

BufferAction {
    Create { status: InProgress { expected_bytes } | ForLoop },
    Extend,
}
```

### How ANDF Hooks Compile

The two hooks compile independently:

**Hook 1 (isotp.yml)** compiles as a standard ANDF protocol — `type: group` with normal fields, producing `VariableSchemaInitializer` instances. The `type: hook` field (`isotp.payload`) and non-hook fields (`isotp.raw_payload_bytes`) compile exactly like any other protocol. No special handling.

**Hook 2 (isotp_assembler.yml)** contains `Field::Lua`. When `protocol_to_hook` encounters it:

1. The hook registers at its location tag (`isotp.raw_payload_bytes`) with its expression — same as any hook
2. The `fields` are compiled normally — including child `type: hook` variables that become hook attachment points
3. The inline Lua source is stored on the `LuaSchemaInitializer`
4. If `creates_buffer: true`, the schema is flagged as buffer-creating

At runtime, the existing hook dispatch (`Hooks::get_schema()`) matches Hook 2 at `isotp.raw_payload_bytes` when `isotp.pci_type == 1 || isotp.pci_type == 2`. When `LuaSchema.parse()` runs, it executes the inline Lua script via `mlua`. The script reads already-decoded values via `state:get()` and manages buffers via `buffer_manager`. After the script runs, the `BufferManager` auto-detects the `BufferStatus`. If it transitions to `Complete`, the assembled buffer backs the child `type: hook` variable (`isotp_assembler.payload`), and the parser continues into higher-level protocol hooks.

This means the `LuaSchema` (currently a placeholder with `mlua` already in `Cargo.toml`) needs a real implementation, and `serde_decoding.rs` needs the `LuaField` variant added to the `Field` enum.

## Recursive Buffer Creation

The system should support recursive buffer creation. After a created buffer is decoded, the decoded result may itself trigger further buffer creation.

Example: DoIP over TCP. TCP first assembles application data. The assembled data is decoded as DoIP. DoIP may carry a diagnostic message payload that uses ISO-TP-like segmentation.

The orchestration loop handles this naturally:

```text
for each decoded result:
    check if it triggers buffer creation
    if yes → feed into BufferManager
    if BufferManager produces a completed buffer → decode it → repeat
```

The recursion depth is bounded by the protocol stack depth.

## Timeout And Eviction

Pending buffers that never complete must be cleaned up.

Policy:

- configurable timeout per protocol family (e.g., ISO-TP: 1 second, TCP: 30 seconds)
- `BufferManager.tick()` called periodically to evict stale entries
- evicted buffers can optionally emit a partial decode for diagnostic purposes

## Provenance

Each `PendingBuffer` tracks `source_messages` — which lower-layer messages contributed bytes and at what offsets. When the buffer is decoded, this source map is attached to the result so the UI can trace any decoded field back to the original messages.

This uses the schema-instance-range model described in [streaming-protocols.md](streaming-protocols.md):

- store `StaticSchemaInstance` list per decoded message
- derive field provenance from schema variable layout + schema-instance ranges
- works identically for single-message and multi-message decodes

## Example: End-To-End With Current Types

For ANDF + Lua protocols, buffer creation happens during the parse chain — not as a separate post-decode step. The Lua script runs when the parser reaches the `type: lua` hook, and the assembled buffer is immediately available for child hooks.

```rust
// The orchestration layer processes each raw message:
let raw_bytes: Vec<u8> = /* from pcap, socket, etc */;
let buffer_0 = Arc::new(Buffer::new(Arc::new(raw_bytes)));

// parse_buffer decodes the full chain in one call:
//   Frame → CAN → ISO-TP (Hook 1) → Lua assembler (Hook 2)
// If the BufferStatus transitions to Complete, the assembled buffer is decoded inline:
//   → isotp_assembler.payload → UDS (or whatever hooks in)
let state = parser.parse_buffer(buffer_0);

// If status is still InProgress, the parse stops at the Lua hook.
// The BufferManager holds the partial assembly.
// On the next message, the same chain runs again and status may become Complete.
```

For hardcoded Rust protocols (TCP), the orchestration layer manages buffer creation explicitly:

```rust
// Step 1: Decode buffer 0 (existing flow)
let buffer_0 = Arc::new(Buffer::new(Arc::new(raw_bytes)));
let state_0: Arc<RwLock<dyn ProcessedState>> = parser.parse_buffer(buffer_0)?;

// Step 2: Check for Rust-side buffer creation triggers (TCP)
let events = buffer_manager.on_message_decoded(&*state_0.read().unwrap(), msg_index);

for event in events {
    match event {
        BufferEvent::BufferReady { key, buffer } => {
            // Step 3: Decode the completed stream buffer
            let assembled = Arc::new(Buffer::new(Arc::new(buffer)));
            let state_n = parser.parse_buffer(assembled)?;
            // ... emit decoded message
        }
        BufferEvent::BufferCreated { .. } => { /* pending, wait for more segments */ }
        BufferEvent::BufferTimeout { .. } => { /* evict, log warning */ }
        _ => {}
    }
}
```

The key insight: for Lua-driven protocols, buffer assembly and child-protocol decoding happen inline during the parse chain. For Rust-driven protocols, it is a separate post-decode step. Both paths produce the same result — a decoded `ProcessedState` — and higher-level protocols see no difference.

## Rollout Plan

### Phase 1: `type: lua` + BufferManager + ISO-TP

- add `LuaField` variant to `Field` enum in `serde_decoding.rs`
- add `type: lua` handling in `protocol_to_hook` segment generation
- implement real `LuaSchema.parse()` using the existing `mlua` dependency
- define Lua API: `state:get()`, `state:get_payload()`, `buffer_manager:create()`, `buffer_manager:append()`, `buffer_manager:set_buffer()`, `buffer_manager:is_complete()`
- implement `BufferManager` and `PendingBuffer` in `message_parser`
- add assembled-buffer handling in `NextSegment::Hook` processing
- write `isotp.yml` (standard ANDF frame decode) and `isotp_assembler.yml` (`type: lua` buffer creator)
- test with captured ISO-TP CAN traffic

### Phase 2: ParseAttemptResult + TCP (Hardcoded)

- add `ParseAttemptResult` to `binary_parser`
- implement TCP `BufferCreator` in Rust with `ForLoop` status
- test with captured TCP application protocol traffic (e.g., SOME/IP)

### Phase 3: Resume Optimization

- add buffer-swap resume support to `ParseState`
- benchmark re-parse vs resume for large TCP streams
- optimize if re-parse is too slow

### Phase 4: Provenance + UI

- attach source contribution maps to decoded buffers
- expose provenance in the API
- add UI support for tracing decoded fields back to source messages

## Summary

The buffer creation system supports two ways to implement a streaming protocol:

1. **ANDF + Lua** (user-defined): The user writes a YAML file with `creates_buffer: true` and a Lua script that manages buffer assembly. A `type: hook` variable with a `buffer:` attribute exposes the assembled bytes. Higher-level protocols hook into it as normal. This is the path for ISO-TP, DoIP, and any user-defined segmented protocol.

2. **Hardcoded Rust** (built-in): Protocols like TCP that need complex state machines and high performance are implemented as Rust `BufferCreator` traits. The `type: hook` variable still exposes the reassembled stream. Higher-level protocols hook in identically.

From a higher-level protocol's perspective, there is no difference between hooking into `tcp.payload`, `udp.payload`, or `isotp.payload`. The buffer creation system is invisible. This is the key design property.

The `BufferManager` lives at the `message_parser` level. `binary_parser` remains a stateless byte decoder. The `LuaSchema` (currently a placeholder with `mlua` already in `Cargo.toml`) becomes the runtime for ANDF-defined streaming protocols.
