# Messages And Signals Pages

## Purpose

This document explains how the Messages page and the Signals page currently work in Netalizer, how data flows from backend to frontend, how replay mode works, and why replay is the stepping stone toward a future live mode.

The key architectural rule is:

- the backend owns the capture data
- the backend decides which slice of data is visible
- the frontend renders the current slice and sends user intent back to the backend

That rule matters because captures can be large, replay requires a time cursor, and live mode will need the same backend-owned cursor model rather than a browser-owned full dataset.

## Shared Model

Both pages are built on top of the same persisted capture session.

Shared frontend entry points:

- `apps/web/netalizer/src/features/analysis/pages/messages-page.tsx`
- `apps/web/netalizer/src/features/analysis/pages/signals-page.tsx`
- `apps/web/netalizer/src/features/analysis/components/analysis-workspace.tsx`

Shared backend endpoints:

- `GET /captures/:capture_id/messages`
- `POST /captures/:capture_id/signals/evaluate`

Shared concepts:

- selected capture
- selected page of decoded messages
- server-side filters
- replay cursor expressed as elapsed milliseconds from the first valid message timestamp
- current message timestamp as the anchor for detail and chart highlighting

## Top-Level Flow

```mermaid
flowchart LR
  User[User] --> UI[Messages or Signals page]
  UI --> Session[Shared capture session]
  Session --> MessagesAPI[GET paged messages]
  Session --> SignalsAPI[POST persisted signal evaluation]
  MessagesAPI --> Backend[netalizer_server]
  SignalsAPI --> Backend
  Backend --> SectorCache[Decoded sector cache]
  SectorCache --> Backend
  Backend --> UI
```

## Shared Analysis Workspace

`AnalysisWorkspace` is the shared orchestration component for both pages.

Responsibilities in the frontend:

- restore the selected capture session from browser storage
- fetch the current server page of messages
- keep track of the currently selected message row
- manage expression filter state
- manage replay state
- render either the Messages layout or the Signals layout

Important local state held by the frontend:

- `session`
- `page`
- `messages`
- `selectedMessageId`
- `filters`
- `replayEnabled`
- `replayPlaying`
- `replayElapsedMs`
- `replaySpeed`

Important detail:

- this is UI state, not ownership of the full decoded capture
- the frontend only keeps the current working slice that came back from the backend

## Messages Page

### What the Messages page is for

The Messages page is the protocol/frame-oriented view over a persisted capture.

It is used to:

- browse decoded messages in order
- filter the visible dataset
- inspect one message in detail
- promote signal fields into expression filters
- replay the visible message set by timestamp

### What the user sees

The Messages page consists of:

- replay controls at the top
- expression and jump controls
- the paged message grid
- a right-side message inspector panel

The message grid shows:

- index
- timestamp
- protocol
- source
- destination
- summary
- size
- optional dynamic signal columns added by the user

The inspector shows:

- signal tree
- protocol/time/summary/size metadata
- raw payload hex dump
- flattened decoded signal list

### Data flow for the Messages page

```mermaid
sequenceDiagram
  participant User
  participant UI
  participant API
  participant Cache as Decoded sector cache

  User->>UI: Open capture in Messages
  UI->>UI: Restore capture session
  UI->>API: GET /captures/:id/messages with filters and replayElapsedMs
  API->>Cache: Load matching cached sectors
  Cache-->>API: Stored decoded sector payloads
  API-->>UI: Message page, totals, protocols, signal formats, nextOffset
  User->>UI: Scroll or jump
  UI->>API: GET next or target page
  API-->>UI: Another shaped message window
```

### Backend behavior for the Messages page

The backend route is:

- `GET /captures/:capture_id/messages`

The request can include:

- `offset`
- `limit`
- `query`
- `protocol`
- `source`
- `destination`
- `expression`
- `replayElapsedMs`

The backend does the following:

1. Verifies the user can access the capture.
2. Ensures decoded sectors exist for the capture.
3. Normalizes the message query.
4. Uses filtered sector metadata to narrow the search space where possible.
5. Loads the needed sector payloads from object storage.
6. Applies message filters.
7. Applies replay cutoff when `replayElapsedMs` is present.
8. Returns only the current page window and metadata needed by the UI.

The important point is that the browser is not sent the whole capture. The browser receives a page window.

### Message paging model

The current paging model is offset-based.

The page response includes:

- `captureId`
- `fileName`
- `fileSize`
- `ingestedAt`
- `totalMessages`
- `totalMatchingMessages`
- `totalSectors`
- `offset`
- `limit`
- `nextOffset`
- `filters`
- `protocols`
- `signalFormats`
- `messages`

This lets the frontend:

- render the grid
- render protocol summary/filter UI
- append more rows on scroll
- jump to a specific offset
- keep the current page stable while the user inspects data

### Message filtering model

Current server-side filters include:

- free-text query
- top-level protocol
- source endpoint
- destination endpoint
- expression filter
- replay cutoff

Free-text query checks fields such as:

- message id
- protocol name
- raw hex
- flattened signal keys and values

Expression filters are evaluated against the flattened signal map of each message.

### Replay on the Messages page

Replay is timestamp-driven.

Current frontend controls:

- enable/disable replay
- play/pause
- reset
- speed selector
- elapsed replay time display

Current backend semantics:

- replay time starts at the first valid message timestamp in the capture
- `replayElapsedMs` is measured from that start timestamp
- only messages with timestamps at or before the replay cutoff are visible

This means replay does not invent a second dataset. It is just another backend-owned filter over the persisted decoded capture.

## Signals Page

### What the Signals page is for

The Signals page is the signal-oriented view over the same capture session.

It is used to:

- explore decoded signal fields
- define derived signals using expressions
- plot one or more saved signal definitions
- inspect chart statistics and the selected point
- replay plotted signal points by timestamp

### What the user sees

The Signals page consists of:

- the same replay controls used by the Messages page
- a main chart preview card
- a right-side signal panel for saved and draft signal definitions

The chart view shows:

- plotted signal series
- time axis based on message timestamps
- current selected chart row
- aggregate stats such as samples, latest value, range, and delta

The side panel lets the user:

- browse the current signal catalog
- create a new derived signal
- edit a saved signal
- choose which saved signals are plotted

### Signal catalog behavior

Current catalog behavior is hybrid.

The catalog is currently derived in the frontend from the currently loaded message slice by inspecting:

- message flattened signals
- shared signal format metadata

This means the signal catalog is not yet fully backend-owned across the whole capture.

That is one of the main remaining differences between Messages and Signals.

### Derived signal evaluation flow

```mermaid
sequenceDiagram
  participant User
  participant UI
  participant API
  participant Cache as Decoded sector cache

  User->>UI: Create or select derived signal
  UI->>API: POST /captures/:id/signals/evaluate with expressions and replayElapsedMs
  API->>Cache: Iterate decoded sectors
  Cache-->>API: Decoded messages
  API->>API: Apply replay cutoff and include expression
  API->>API: Evaluate value expression
  API-->>UI: Timestamped signal points
  UI->>UI: Render chart rows and stats
```

### Backend behavior for the Signals page

The persisted signal evaluation route is:

- `POST /captures/:capture_id/signals/evaluate`

The request includes:

- `valueExpression`
- `includeExpression`
- optional `replayElapsedMs`

The backend does the following:

1. Verifies the user can access the capture.
2. Ensures decoded sectors exist.
3. Validates the supplied expressions.
4. Iterates decoded messages across cached sectors.
5. Applies replay cutoff when `replayElapsedMs` is present.
6. Applies the include expression.
7. Evaluates the value expression.
8. Returns timestamped signal points.

The output points include:

- `messageId`
- `index`
- `timestamp`
- `value`

### Current hybrid behavior on the Signals page

Signals is not yet fully server-owned in the same way Messages is.

Today:

- persisted derived-signal evaluation is backend-side
- chart series for persisted captures can be replayed by server cutoff time
- the signal catalog is still derived from the current loaded message slice in the frontend
- if there is no persisted capture id, the fallback evaluator runs against in-memory messages in the browser

That fallback exists for mock or local flows, but it is not the long-term architecture for production-scale captures.

### Replay on the Signals page

Replay on Signals uses the same shared replay cursor as Messages.

Current semantics:

- replay starts from the first valid message timestamp in the capture
- the frontend sends the current `replayElapsedMs` to the persisted signal evaluator
- the backend returns only signal points at or before the replay cutoff
- the chart therefore grows over time as replay advances

This keeps Messages and Signals aligned to the same backend-owned notion of time.

## Why Replay Is The Stepping Stone To Live Mode

Replay and live mode should share the same architecture.

Replay establishes the core contract:

- the frontend does not own the full dataset
- the frontend owns only interaction state and the current cursor intent
- the backend owns time-based visibility
- the backend sends the current shaped slice

That same contract can support live mode later.

### Replay mode contract

- input: persisted capture plus replay cursor
- backend job: decide what is visible at that replay time
- output: visible message page or visible signal points

### Future live mode contract

- input: live ingest stream plus live cursor or window
- backend job: decide what is visible in the current live window
- output: visible message page or visible signal points

The difference is not the frontend model. The difference is only where the data comes from:

- replay uses stored historical timestamps
- live mode will use incoming timestamps

## Current Strengths

What is already in place:

- backend-paged Messages view
- persisted decoded sector cache
- server-side message filtering
- backend-side persisted signal evaluation
- shared replay controls in the analysis workspace
- timestamp-based replay cutoff for both pages

## Current Gaps

What still needs to become more backend-owned:

- full-capture signal catalog endpoint
- server-owned signal window and downsampling endpoints
- explicit replay metadata endpoint with start, end, and duration
- richer replay scrubbing controls in the UI
- live ingestion endpoints using the same window contract

## Practical Summary

The Messages page is already mostly a server-windowed data grid with a backend replay cutoff.

The Signals page is a hybrid signal workbench:

- cataloging is still partly frontend-derived
- persisted signal evaluation and replay cutoff are backend-side

Replay mode is important because it proves the architecture needed for live mode:

- time is controlled by the backend
- visibility is controlled by the backend
- the browser only renders the current result slice
