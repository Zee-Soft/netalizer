# Library Structure Proposal

This note captures my current recommendation for how the Rust crates should be organized based on the current codebase and the direction of the streaming and derived-message work.

Short version:

- `message_parser` is currently the real top-level runtime crate.
- `derived_messages` is currently not a high-level concept crate. It is a runtime store.
- the names are now misleading relative to responsibility.
- if streaming and derived-message orchestration becomes the main product concept, the crate boundaries should be adjusted to reflect that.

## Current Layout

Today the crates effectively split like this:

- `binary_parser`: low-level parsing engine, hooks, schemas, state, runtime traits.
- `protocol_to_hook`: compiles protocol definitions into parser hooks.
- `yml_parser`, `dbc_parser`, `vsdb_parser`: input-format loaders.
- `message_parser`: top-level orchestration crate that loads protocol files, owns parser instance, owns runtime context, and exposes parse entrypoints.
- `derived_messages`: backing store for pending derived buffers and completed derived messages.

That means the real dependency direction today is:

```text
input formats -> protocol_to_hook -> binary_parser
                                   -> message_parser -> derived_messages
```

The important detail is that `message_parser` currently owns:

- parser construction
- file loading
- runtime context lifetime
- top-level parse entrypoints
- collection of derived child messages

By contrast, `derived_messages` currently owns only:

- keyed pending buffers
- completed derived-message queue

So the current crate name `derived_messages` describes a feature area, but not the actual level of abstraction implemented by that crate.

## Main Structural Problem

The current problem is not only code placement. It is concept placement.

At the moment:

- `message_parser` sounds narrow, but is actually the application-facing runtime facade.
- `derived_messages` sounds high-level, but is actually a small runtime storage detail.

That inversion makes the system harder to reason about.

If the project direction is:

- stream-aware parsing
- derived-message orchestration
- multi-message emission
- resumable stream sessions

then those behaviors should live under the crate that represents the runtime system, not under a crate that sounds like a storage helper.

## Recommendation

I would not make the current `derived_messages` crate “own” the current `message_parser` crate as-is.

I would instead do one of these two layouts.

## Option A: Rename For Clarity

This is the lowest-risk option.

### Proposed names

- rename `message_parser` -> `protocol_runtime`
- rename `derived_messages` -> `stream_runtime` or `derived_runtime`

### Result

```text
binary_parser      = low-level parsing engine
protocol_to_hook   = compiler from protocol definitions to hooks
protocol_runtime   = top-level runtime facade
stream_runtime     = stream and derived-buffer/session storage
```

### Why this is good

- preserves the existing dependency shape
- makes the current ownership model obvious
- avoids pretending the current `derived_messages` crate is already the top-level system

### My view

This is the best immediate move if the goal is to reduce confusion without forcing a large refactor right now.

## Option B: Promote Derived/Stream Runtime To The Top-Level Concept

This is the better option if you want the product concept to center around reassembly, streaming, and derived-message emission.

### Proposed shape

- create or rename the top-level orchestration crate to `stream_runtime` or `derived_runtime`
- move the current `MessageParser` facade into that crate
- move the current `DerivedMessageStore` into an internal module of that same crate
- keep `binary_parser` as the low-level parser engine
- keep `protocol_to_hook` and input loaders separate

### Result

```text
binary_parser      = low-level engine
protocol_to_hook   = protocol compiler
stream_runtime     = top-level orchestration, session storage, derived-message emission
```

Internally that crate would contain modules like:

```text
stream_runtime/
  src/
    lib.rs
    runtime.rs
    session_store.rs
    derived_messages.rs
    loaders.rs
    parser_facade.rs
```

### Why this is better long-term

Because once stream continuation exists, the runtime system will be responsible for:

- parser ownership
- stream-session ownership
- continuation checkpoints
- derived-message emission
- buffer growth and trimming
- retry policy
- multi-message output

At that point, the stream/derived runtime really is the higher-level concept.

### My view

This is the right end-state if streaming is now a core architectural feature and not just an extension.

## What I Would Do Right Now

I would restructure in two stages.

### Stage 1: Rename for truth

Near-term rename:

- `message_parser` -> `protocol_runtime`
- `derived_messages` -> `stream_store`

This makes the current code honest.

Under the current implementation, `derived_messages` is not the owner of the runtime. It is a store used by the runtime.

### Stage 2: Promote the higher-level runtime once continuation lands

When resumable stream parsing is implemented, move toward:

- `protocol_runtime` -> `stream_runtime`
- `stream_store` becomes an internal module, not its own top-level crate unless reuse really justifies it

That avoids naming the future before the implementation actually matches it.

## Specific Opinion On `derived_messages` Owning `message_parser`

My answer is: not yet, and not with the current contents.

Reasons:

- the current `derived_messages` crate only stores buffers and completed messages
- it does not own loading, parsing, orchestration, or protocol compilation
- making it the top-level crate without changing its contents would only move confusion around

If you want that crate to become the top-level concept, then it should first be expanded into the actual orchestration runtime.

So the correct order is:

1. decide the conceptual center
2. move responsibilities to match that concept
3. rename the crate to match its real role

not:

1. rename a storage crate as if it already owns the runtime

## Suggested Concrete Naming

If I had to choose names today, I would use:

- `binary_parser`
- `protocol_to_hook`
- `protocol_runtime`
- `stream_store`

If I had to choose names for the target architecture after continuation support lands, I would use:

- `binary_parser`
- `protocol_to_hook`
- `stream_runtime`

with stream session storage folded inside `stream_runtime` unless another crate actually needs it independently.

## Why `message_parser` Is Too Small A Name

The current `MessageParser` type does more than parse messages.

It currently:

- loads protocol definitions from multiple sources
- owns the runtime context
- supports multiple emitted messages from one source buffer
- bridges derived-message execution back into parser output

That is runtime orchestration, not just message parsing.

So even if you do nothing else, I would change that name.

## Why `derived_messages` Is Too Large A Name For The Current Crate

The current crate does not define the derived-message system.

It only implements:

- pending buffer map
- completed-message queue

That is a store or session-state component.

So the current name overstates what it owns.

## Recommended End-State Architecture

```text
binary_parser
  low-level parse engine
  schemas
  hooks
  resumable parse core

protocol_to_hook
  protocol compiler
  ANDF/YAML/DBC/VSDB conversion into hook graphs

stream_runtime
  parser facade
  stream session management
  derived-message orchestration
  multi-message emission
  loader integration
```

And if stream continuation becomes important, the continuation/session types should live in `stream_runtime`, not in `binary_parser`, unless you want `binary_parser` itself to become transport-aware.

## Final Recommendation

If you want the least disruption now:

- rename `message_parser` to `protocol_runtime`
- rename `derived_messages` to `stream_store`

If you want the architecture to reflect the direction of the product:

- move toward a top-level `stream_runtime` crate
- fold the current `DerivedMessageStore` into it as an implementation detail

That is the structure I think best matches the code you have now and the direction the streaming work is heading.