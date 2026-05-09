# Messages And Signals Pages

## 1. Purpose

This is the canonical product + engineering document for the **Messages** and
**Signals** views inside the Analysis Workspace. It describes:

- what each page does for the user
- the shared session and routing model
- the websocket protocol the pages run on
- how filters, infinite scrolling, signals, and replay work end-to-end
- the migration path from the legacy REST endpoints to the live socket

The architectural rule across the workspace:

- **the backend owns the capture data**
- **the backend decides which slice of data is visible**
- **the frontend renders the current slice and forwards user intent**

Captures can be tens of millions of rows; replay needs a server-side cursor;
live mode (next milestone) needs the same cursor model. Centralising slice
ownership in the backend is what lets all three modes share one frontend.

For the wire-level protocol reference and lower-level engineering notes, see
[docs/analysis-websocket.md](docs/analysis-websocket.md). The two documents
overlap intentionally — this one is product-shaped, that one is API-shaped.

---

## 2. Top-level architecture

```mermaid
flowchart LR
    User((User)) --> Pages
    subgraph Pages[Messages & Signals pages]
        MsgPage[messages-page.tsx]
        SigPage[signals-page.tsx]
        Workspace[AnalysisWorkspace]
        MsgPage --> Workspace
        SigPage --> Workspace
    end

    subgraph Client[Browser]
        Workspace -->|setFilters / setViewport / subscribeSignals| Sock[AnalysisSocketClient]
        Grid[ag-grid Infinite Row Model] -->|IDatasource.getRows| Sock
        Charts[Signal charts] -->|evaluateSignalsOnce / subscribeSignals| Sock
    end

    subgraph Server[netalizer-server]
        WS[capture_analysis_socket]
        Session[AnalysisSocketSession<br/>filters + signal subs]
        Loader[load_capture_messages_page_for_query]
        SigEval[evaluate_capture_signal_definitions]
        WS --> Session --> Loader
        Session --> SigEval
    end

    Sock <-->|JSON over WebSocket| WS
    Loader --> Sectors[(Decoded sector cache)]
    SigEval --> Sectors
    Loader --> DB[(Postgres)]
```

Both pages are different lenses on the **same** workspace state and the
**same** websocket connection. Switching between them never re-opens the
socket and never re-runs the active query.

---

## 3. Shared session and entry points

### 3.1 Routes

| Route | Component |
|-------|-----------|
| `/captures/:captureId/messages` | `messages-page.tsx` → `AnalysisWorkspace` |
| `/captures/:captureId/signals`  | `signals-page.tsx`  → `AnalysisWorkspace` |

Both routes mount the same `AnalysisWorkspace` and toggle which side panel
renders. The active capture session is restored from browser storage on
mount.

### 3.2 Frontend entry points

- [apps/web/netalizer/src/features/analysis/pages/messages-page.tsx](apps/web/netalizer/src/features/analysis/pages/messages-page.tsx)
- [apps/web/netalizer/src/features/analysis/pages/signals-page.tsx](apps/web/netalizer/src/features/analysis/pages/signals-page.tsx)
- [apps/web/netalizer/src/features/analysis/components/analysis-workspace.tsx](apps/web/netalizer/src/features/analysis/components/analysis-workspace.tsx)
- [apps/web/netalizer/src/features/analysis/lib/analysis-socket.ts](apps/web/netalizer/src/features/analysis/lib/analysis-socket.ts)
- [apps/web/netalizer/src/features/analysis/components/message-grid.tsx](apps/web/netalizer/src/features/analysis/components/message-grid.tsx)
- [apps/web/netalizer/src/features/analysis/components/overview-charts.tsx](apps/web/netalizer/src/features/analysis/components/overview-charts.tsx)

### 3.3 Backend endpoints

Primary (persisted captures):

- `GET /captures/:capture_id/analysis/ws` — bidirectional websocket carrying
  `setFilters`, `setViewport`, `subscribeSignals`, `unsubscribeSignals` from the
  client and `block`, `cachePurged`, `transaction`, `signalSeries`, `error`
  from the server.

Legacy / mock-only:

- `GET /captures/:capture_id/messages` — REST paging, used by mock
  in-memory captures and ad-hoc tooling.
- `POST /captures/:capture_id/signals/evaluate` — used by mock captures and
  for one-shot signal evaluation when no socket is available.
- `POST /evaluate-signal`, `POST /evaluate-expression` — expression
  validation only.

### 3.4 Workspace state

`AnalysisWorkspace` holds **only UI state**. Decoded data lives on the
server. Important fields:

| State | Purpose |
|-------|---------|
| `session` | Restored capture metadata + `mockCapture` flag |
| `analysisSocket` | The current `AnalysisSocketClient`, or `null` for mock captures |
| `gridApiRef` | ag-grid `GridApi` ref used to purge cache and set rows |
| `messages` | Accumulator of rows seen so far — feeds the signal catalog only |
| `selectedMessageId` | Anchor for the inspector and chart highlighting |
| `filters` | Local UI filter state (debounced into `analysisSocketFilters`) |
| `signalColumns` | Pinned signal paths shown as grid columns |
| `replayEnabled / replayPlaying / replayElapsedMs / replaySpeed` | Replay cursor controls |
| `pagingError`, `pagingPending`, `expressionError`, `expressionPending` | Status flags surfaced in the toolbar |

### 3.5 Mock vs persisted captures

| Trait | Persisted (real upload) | Mock (in-memory sample) |
|-------|-------------------------|--------------------------|
| Transport | WebSocket | REST |
| Row model | ag-grid Infinite | ag-grid Client-Side |
| Filters applied | Server | Client (`quickFilter`) |
| Signal evaluation | `evaluateSignalsOnce` over WS | `POST /captures/:id/signals/evaluate` |
| Workspace passes to `MessageGrid` | `datasource` | `messages` |

The two modes are toggled by `session.mockCapture`. See section 9 for grid
internals.

---

## 4. Messages page

### 4.1 What it's for

The protocol/frame-oriented view. Users:

- browse decoded messages in capture order
- filter the dataset (quick filter, protocol, source/destination, expression)
- jump to a specific row index
- inspect one message in detail
- promote a signal field into an expression filter
- pin extra signal columns into the grid
- replay the visible message set by timestamp

### 4.2 Layout

- top toolbar with replay controls and filter inputs
- expression and jump-to-offset controls
- the `MessageGrid` (ag-grid Infinite Row Model)
- a right-side message inspector

The grid columns: index, timestamp, protocol, source, destination, summary,
size, plus dynamic signal columns the user has pinned.

The inspector: signal tree, protocol/time/summary/size metadata, raw payload
hex dump, flattened decoded signal list.

### 4.3 End-to-end flow (cold open)

```mermaid
sequenceDiagram
    autonumber
    participant U as User
    participant W as Workspace
    participant G as ag-grid (Infinite RM)
    participant C as AnalysisSocketClient
    participant S as Server
    participant Sec as Decoded sectors

    U->>W: open /captures/:id/messages
    W->>C: createAnalysisSocketClient(captureId)
    C->>S: WebSocket open
    W->>C: setFilters(initialFilters)
    C->>S: setFilters {...}
    S->>Sec: load_messages_summary
    Sec-->>S: totals + protocols
    S-->>C: cachePurged {totalMatching, protocols}
    C-->>W: onCachePurged
    W->>G: gridApi.purgeInfiniteCache()

    G->>C: IDatasource.getRows(0, 100)
    C->>S: setViewport {start:0, end:100, actionId}
    S->>Sec: load_capture_messages_page_for_query
    Sec-->>S: page rows
    S-->>C: block {actionId, rows, lastRow?}
    C-->>G: successCallback(rows, lastRow)

    U->>W: scroll
    G->>C: getRows(100, 200)
    C->>S: setViewport {...}
    S-->>C: block
    C-->>G: rows

    U->>W: change filter
    W->>C: setFilters(new)
    C->>S: setFilters
    S-->>C: cachePurged
    C-->>W: onCachePurged
    W->>G: purgeInfiniteCache()
```

### 4.4 Filter model

Filters live on the server. The frontend builds a `FilterSet`:

```ts
{
  query?: string;          // free-text quick filter
  protocol?: string;
  source?: string[];
  destination?: string[];
  expression?: string;     // boolean predicate over flattened signals
  replayElapsedMs?: number;
}
```

The free-text query checks message id, protocol name, raw hex, and flattened
signal keys/values. Expression filters are evaluated against each message's
flattened signal map.

A change in any field triggers `analysisSocket.setFilters(...)`. The server
normalises the input, recomputes totals, and emits `cachePurged`. The grid
purges its cache and re-asks for visible blocks.

### 4.5 Block size and quotas

| Constant | Value | Notes |
|----------|-------|-------|
| `cacheBlockSize` (client) | 100 | Matches the server default |
| `maxBlocksInCache` (client) | 20 | Caps grid memory at ~2000 retained rows |
| `cacheOverflowSize` (client) | 2 | Headroom for ag-grid prefetch |
| `infiniteInitialRowCount` (client) | 100 | First-paint estimate |
| `DEFAULT_MESSAGE_PAGE_SIZE` (server) | 100 | |
| `MAX_MESSAGE_PAGE_SIZE` (server) | 500 | Hard cap on `endRow - startRow` |

The grid never holds the full dataset. As the user scrolls, far-off blocks
are evicted; ag-grid will re-request them on revisit.

### 4.6 Jump-to-offset

The toolbar's "Jump to" control calls
`gridApi.ensureIndexVisible(parsed, "top")`. ag-grid then issues `getRows`
for the unloaded surrounding block(s), which fan out to `setViewport`.

### 4.7 Replay

Replay is timestamp-driven and shared with the Signals page. The frontend
ticks `replayElapsedMs` locally and folds it into the filter set via
`analysisSocketFilters`. The server interprets `replayElapsedMs` as
"milliseconds since the first valid message timestamp" and excludes
messages past the cutoff. Updating the cursor is therefore just another
`setFilters` round-trip — no special endpoints, no separate client model.

---

## 5. Signals page

### 5.1 What it's for

The signal-oriented view. Users:

- explore decoded signal fields via the catalog
- define derived signals (`valueExpression` + `includeExpression`)
- plot one or more saved signals
- inspect chart statistics and the selected point
- replay plotted signal points by timestamp

### 5.2 Layout

- the same replay controls as Messages
- a main chart card for the active signal definitions
- a right-side panel for saved/draft signal definitions and the catalog

### 5.3 Signal evaluation flow

```mermaid
sequenceDiagram
    autonumber
    participant User
    participant W as Workspace
    participant Charts as Signal charts
    participant C as AnalysisSocketClient
    participant S as Server
    participant Sec as Decoded sectors

    User->>Charts: create / select derived signal
    Charts->>C: evaluateSignalsOnce(definitions)
    C->>S: subscribeSignals {subscriptionId, definitions, actionId}
    S->>Sec: evaluate_capture_signal_definitions(filters, defs)
    Sec-->>S: timestamped points per signal
    S-->>C: signalSeries {actionId, subscriptionId, series}<br/>(one per definition)
    C->>S: unsubscribeSignals {subscriptionId}
    C-->>Charts: resolve Promise< Series[] >
    Charts->>Charts: render chart rows + stats
```

For a long-lived live chart, callers use `subscribeSignals` directly and
listen for repeated `signalSeries` events instead of using
`evaluateSignalsOnce`. The server re-emits whenever filters change (e.g. the
replay cursor advances).

### 5.4 Signal catalog (current behaviour)

The catalog of available signal paths is **derived in the frontend** from
the `messages` accumulator (rows that have already been streamed to the
grid). For wide captures this is sufficient for browsing because the user
sees the most-used paths first; rare paths surface as more rows scroll past.

This is the main remaining frontend-side concession. The intended endgame
is a backend-owned catalog endpoint (see section 11).

### 5.5 Replay on Signals

Same shared cursor as Messages. The frontend folds `replayElapsedMs` into
the filter set; the server returns only signal points at or before the
cutoff. The chart visibly grows as replay advances. No special protocol —
filter changes drive everything.

### 5.6 Mock-capture fallback

When `session.mockCapture` is true, the workspace uses
`POST /captures/:id/signals/evaluate` over REST and ag-grid Client-Side Row
Model. The Signals view receives the same `Series[]` shape regardless of
transport.

Expression validation always uses `POST /evaluate-signal` /
`POST /evaluate-expression` — those are stateless and don't need the socket.

---

## 6. WebSocket protocol (summary)

The full reference is [docs/analysis-websocket.md](docs/analysis-websocket.md).
Quick reference:

### 6.1 Client → server

| `type` | Fields | Purpose |
|--------|--------|---------|
| `setFilters` | `actionId?`, `filters` | Replace active filter set |
| `setViewport` | `actionId?`, `startRow`, `endRow` | Fetch rows in `[start, end)` |
| `subscribeSignals` | `actionId?`, `subscriptionId`, `definitions[]` | Open a derived-signal subscription |
| `unsubscribeSignals` | `actionId?`, `subscriptionId` | Close a subscription |

### 6.2 Server → client

| `type` | Fields | When |
|--------|--------|------|
| `block` | `actionId?`, `startRow`, `endRow`, `rows[]`, `lastRow?`, `protocols[]`, `totalMatching` | Reply to `setViewport` |
| `cachePurged` | `actionId?`, `totalMatching`, `protocols[]` | After `setFilters` and live mutations |
| `transaction` | `add[]?`, `update[]?`, `remove[]?` (ids), `totalMatching`, `lastRow?` | Live dataset transaction. `add` = appended rows (Wireshark-style live tail), `update` = in-place mutations, `remove` = deleted ids. Reserved for live ingestion. |
| `signalSeries` | `actionId?`, `subscriptionId`, `series` | Per definition; repeats when state changes |
| `error` | `actionId?`, `scope`, `message` | Out-of-band errors with optional correlation |

All fields are `camelCase` on the wire. Backend serde uses
`#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]`.

### 6.3 `actionId` correlation

Fresh UUID per request. Lets `setViewport` and `evaluateSignalsOnce` resolve a
Promise on the matching reply and reject on a matching `error`. Multi-shot
subscriptions correlate via `subscriptionId` instead.

---

## 7. Backend implementation

### 7.1 Per-connection session

```rust
struct AnalysisSocketSession {
    filters: AnalysisSocketFiltersInput,
    /// Half-open `[start, end)` row range the client is currently viewing.
    /// Server consults this to decide which `update` rows to push.
    viewport: Option<(usize, usize)>,
    signal_subscriptions: HashMap<String, AnalysisSocketSignalSubscription>,
}
```

Created fresh on every connection. No cache shared between connections.

### 7.2 Dispatch

```mermaid
flowchart TD
    A[client message] --> B{type?}
    B -->|setFilters| C[overwrite session.filters<br/>clear viewport]
    C --> C1[load_messages_summary]
    C1 --> C2[emit cachePurged]
    C2 --> C3[refresh_signal_subscriptions]
    C3 --> C4[emit signalSeries x N]

    B -->|setViewport| D{end &gt; start?}
    D -->|no| D0[store viewport<br/>emit empty block, lastRow=0]
    D -->|yes| D1[store viewport<br/>normalize_analysis_socket_query]
    D1 --> D2[load_capture_messages_page_for_query]
    D2 --> D3{nextOffset?}
    D3 -->|None| D4[emit block, lastRow=totalMatching]
    D3 -->|Some| D5[emit block, lastRow=null]

    B -->|subscribeSignals| E[store definitions]
    E --> E1[evaluate_subscription_series]
    E1 --> E2[emit signalSeries x N]

    B -->|unsubscribeSignals| F[drop from map]
```

### 7.3 Page loader

`load_capture_messages_page_for_query` is **shared** with the legacy REST
endpoint. Steps:

1. Verify the user can access the capture.
2. Ensure decoded sectors exist (re-decode if missing).
3. Normalise the query.
4. Use sector metadata to narrow the search space.
5. Load the needed sector payloads.
6. Apply message filters (quick filter, protocol, source/destination, expression).
7. Apply replay cutoff if `replayElapsedMs` is set.
8. Return the page window plus totals, protocols, and signal formats.

### 7.4 Signal evaluation

`evaluate_capture_signal_definitions` walks decoded sectors with the active
filter set, evaluates each definition's `includeExpression` and
`valueExpression`, and returns timestamped points.

---

## 8. Frontend implementation

### 8.1 Socket client

Provides the small surface used by the workspace, the grid, and the charts:

```ts
class AnalysisSocketClient {
  subscribe(handlers): () => void
  setFilters(filters): string
  setViewport(start, end): Promise<BlockEvent>
  subscribeSignals(id, defs): string
  unsubscribeSignals(id): string
  evaluateSignalsOnce(defs): Promise<Series[]>
  dispose(): void
}
```

Key properties: multi-listener `subscribe`, outgoing-message queue while the
WS is connecting, automatic hydration of `ApiParsedMessage[]` to
`ParsedMessage[]`.

### 8.2 Grid wrapper — dual mode

`MessageGrid` accepts either `messages` (for mock captures, Client-Side RM)
or `datasource` (for persisted captures, Infinite RM). The component sets
`key={useInfinite ? "infinite" : "clientSide"}` on `<AgGridReact>` so React
remounts when the source changes — ag-grid does not support changing
`rowModelType` after mount.

`getRowId={(p) => p.data.id}` is required so live `setData()` updates can
locate the right row node.

### 8.3 Workspace wiring

```tsx
const gridApiRef = useRef<GridApi<ParsedMessage> | null>(null);

const messageDatasource = useMemo<IDatasource | undefined>(() => {
  if (!analysisSocket) return undefined;
  return {
    getRows: (params) =>
      analysisSocket
        .setViewport(params.startRow, params.endRow)
        .then((b) => params.successCallback(b.rows, b.lastRow))
        .catch(() => params.failCallback()),
  };
}, [analysisSocket]);
```

Filter-change effect fires `setFilters` on every change; the server-driven
`cachePurged` event clears local accumulator state and purges the grid
cache. Live `transaction` events apply via:

- `add[]` → `gridApi.setRowCount(totalMatching, lastRow !== undefined)` so
  the Wireshark-style tail extends without invalidating cached blocks.
- `update[]` → `gridApi.getRowNode(id)?.setData(row)` per row.
- `remove[]` → `gridApi.purgeInfiniteCache()` (Infinite RM cannot punch holes).

---

## 9. Replay as the stepping stone to live mode

Replay is the production rehearsal for live ingestion. Both share the same
contract:

| Aspect | Replay (today) | Live (next) |
|--------|----------------|--------------|
| Source | Persisted decoded sectors | Live ingest stream |
| Time semantics | `replayElapsedMs` over capture timeline | Wall clock or sliding window |
| Filter model | Same `FilterSet` | Same `FilterSet` |
| Visibility decision | Server | Server |
| Frontend model | Infinite RM + `cachePurged` invalidation | Infinite RM + `cachePurged` + `transaction` (add/update/remove) |

The only meaningful change for live mode is **what feeds the page loader**.
The wire protocol, the grid, the workspace state, and the signals view do
not change.

`transaction` is the one piece that's wired end-to-end on the client today
but not yet emitted by the server — that's the explicit hook for live
ingestion (Wireshark-style live tail, late corrections, retractions).

---

## 10. Failure modes

| Symptom | Cause | Resolution |
|---------|-------|------------|
| Grid stuck on loading overlay | Component initialised with `clientSide` and tried to switch to `infinite` later | The `key` swap on `<AgGridReact>` forces a remount |
| `Invalid analysis socket payload: missing field \`start_row\`` | Variant fields not camelCased on the server | Add `rename_all_fields = "camelCase"` to the enum |
| WS rejected with 401 in browser | Cannot set `Authorization` header on `WebSocket` | Use `?access_token=…` query param |
| Block too large | `endRow - startRow > MAX_MESSAGE_PAGE_SIZE` | Cap `cacheBlockSize` ≤ 500 (default 100) |
| `setData` no-op for live updates | Missing or wrong `getRowId` | Keep `(p) => p.data.id` |
| Mock capture stuck loading | `datasource` passed instead of `messages` | Branch on `session.mockCapture` |
| Promise never resolves | Server didn't echo `actionId` on the matching reply | Always echo `actionId` |

---

## 11. Current strengths and gaps

### 11.1 Strengths

- backend-owned dataset for both pages
- websocket-driven Infinite Row Model with bounded client memory
- shared filter model across grid, signals, and replay
- one connection, one server session per capture session
- `cachePurged` + `transaction` already wired on the client for live mode
- replay cursor reuses the standard filter set

### 11.2 Gaps

- backend-owned signal catalog endpoint (catalog still derived from the
  loaded message slice on the client)
- server-side downsampling for very long signal series
- explicit replay metadata endpoint (`start`, `end`, `duration`) so the
  scrubber can show absolute timeline bounds without scrolling rows first
- richer scrub UI in the toolbar
- live ingestion: server emission of `transaction` (add/update/remove) and
  live `cachePurged` events backed by an ingest stream

---

## 12. Practical summary

The Messages page is a fully server-windowed virtual data grid driven by an
ag-grid Infinite Row Model whose `IDatasource` is bridged onto a single
websocket session. Filters and the replay cursor live on the server.

The Signals page reuses the same connection, the same filter set, and the
same replay cursor. Saved signals are evaluated server-side and pushed back
as `signalSeries` events. The signal catalog is the only meaningful piece
still derived on the client today.

Replay is the rehearsal for live mode: same `FilterSet`, same `cachePurged`
invalidation, same `transaction` hook. The migration from "replay" to "live"
is a backend ingestion change, not a frontend rewrite.

---

## 13. File map

Backend:

- [services/rust/netalizer-server/src/main.rs](services/rust/netalizer-server/src/main.rs)
  — `AnalysisSocket*` types, `capture_analysis_socket`,
  `handle_capture_analysis_socket_message`,
  `load_capture_messages_page_for_query`,
  `evaluate_capture_signal_definitions`.

Frontend:

- [apps/web/netalizer/src/features/analysis/lib/analysis-socket.ts](apps/web/netalizer/src/features/analysis/lib/analysis-socket.ts) — `AnalysisSocketClient`
- [apps/web/netalizer/src/features/analysis/components/analysis-workspace.tsx](apps/web/netalizer/src/features/analysis/components/analysis-workspace.tsx) — datasource memo, socket subscription, filter wiring
- [apps/web/netalizer/src/features/analysis/components/message-grid.tsx](apps/web/netalizer/src/features/analysis/components/message-grid.tsx) — ag-grid wrapper (Infinite RM + Client-Side dual mode)
- [apps/web/netalizer/src/features/analysis/components/overview-charts.tsx](apps/web/netalizer/src/features/analysis/components/overview-charts.tsx) — Signals view
- [apps/web/netalizer/src/features/analysis/pages/messages-page.tsx](apps/web/netalizer/src/features/analysis/pages/messages-page.tsx)
- [apps/web/netalizer/src/features/analysis/pages/signals-page.tsx](apps/web/netalizer/src/features/analysis/pages/signals-page.tsx)

Related docs:

- [docs/analysis-websocket.md](docs/analysis-websocket.md) — wire-level protocol reference
- [docs/netalizer-product-documentation.md](docs/netalizer-product-documentation.md)
