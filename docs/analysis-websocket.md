# Analysis Workspace — Product & Engineering Documentation

The **Analysis Workspace** is the centerpiece of netalizer's web app. It lets a
user open a captured network/CAN/LIN trace, scroll through millions of decoded
messages without lag, filter and search across them, and watch derived signal
series update live as filters change.

This document is the canonical reference for the workspace: product behaviour,
architecture, the websocket protocol, the frontend grid, and operational
concerns.

---

## 1. Product overview

### 1.1 What the user sees

The workspace is a single page mounted at `/captures/:captureId` that renders
two views:

- **Messages** — a virtualised tabular view of every decoded message, with
  per-protocol columns, signal columns the user can pin, source/destination
  filters, expression filters, and replay controls.
- **Signals** — derived-signal charts the user defines from the same capture.
  Each signal is an expression over message fields; charts re-evaluate
  whenever filters change.

Both views share a single websocket connection and a single backend session.
Switching tabs does not re-open the connection or re-issue queries.

### 1.2 Core capabilities

| Capability | Behaviour |
|------------|-----------|
| **Infinite scroll** | Tens of millions of rows scroll without loading the full dataset client-side. The grid asks the backend for 100-row blocks on demand. |
| **Backend-owned filters** | Filters live on the server. The browser sends `setFilters` and the server invalidates and re-emits everything affected (row totals, blocks, signal series). |
| **Live updates** | The protocol carries `transaction` events with batched `add` / `update` / `remove` operations (modelled on ag-grid's `applyTransaction`). The frontend applies them via `setRowCount` (live tail), `setData` (in-place updates), and a cache purge (removes). Backend emission is reserved for the live-capture work. |
| **Derived signals** | Users define signals as `valueExpression` + `includeExpression`. The server evaluates them against the **current filter set** and pushes a `signalSeries` event per definition. |
| **Replay** | A `replayElapsedMs` filter slices the dataset to a virtual time-cursor. Updating it re-emits all blocks and signal series. |
| **Mock captures** | In-memory sample captures bypass the socket entirely and use the existing REST endpoints with ag-grid's Client-Side Row Model. |

### 1.3 Design principles

1. **Backend is source of truth.** The browser never paginates locally and
   never re-applies filters in JavaScript. The server alone decides what each
   row range contains.
2. **Thin transport.** The websocket carries user *intent* and server
   *events*. There is no request/response pairing beyond optional `actionId`
   correlation.
3. **One session per connection.** No shared cache between users; the server
   discards session state when the socket closes.
4. **ag-grid Infinite Row Model semantics.** ag-grid Enterprise's true SSRM
   is license-gated, so we use the community Infinite Row Model plus per-row
   `setData()` updates. Functionally equivalent for this dataset shape.

---

## 2. System architecture

### 2.1 Component diagram

```mermaid
flowchart LR
    subgraph Browser
        UI[Analysis Workspace<br/>React + ag-grid Infinite RM]
        Sock[AnalysisSocketClient<br/>multi-listener]
        UI -->|subscribe / setFilters / setViewport| Sock
    end

    subgraph Server[netalizer-server axum]
        WS[capture_analysis_socket<br/>WebSocket handler]
        Session[AnalysisSocketSession<br/>filters + viewport + signal subs]
        Loader[load_capture_messages_page_for_query<br/>shared with REST]
        Eval[evaluate_capture_signal_definitions]
        WS --> Session
        Session --> Loader
        Session --> Eval
    end

    subgraph Storage
        DB[(Postgres<br/>capture metadata)]
        Decoded[(Decoded sectors<br/>S3-backed cache)]
    end

    Sock <-->|JSON over WS| WS
    Loader --> DB
    Loader --> Decoded
    Eval --> Decoded
```

### 2.2 Where state lives

| State | Location | Lifetime |
|-------|----------|----------|
| Filter set, signal subscriptions | `AnalysisSocketSession` (server, in-memory) | Per WS connection |
| Decoded messages, signal formats | Decoded sectors (S3-backed) | Persistent |
| Visible row blocks | ag-grid Infinite RM cache (client) | Until `purgeInfiniteCache()` |
| Accumulator of seen rows | React `useState` in the workspace | Until capture/route change |

The accumulator only exists so the Signals page can show a catalogue of
signal paths sourced from already-rendered rows. Memory stays bounded because
ag-grid only holds `maxBlocksInCache × cacheBlockSize` rows.

---

## 3. WebSocket protocol

### 3.1 Endpoint

```
GET /captures/:captureId/analysis/ws
Upgrade: websocket
```

Auth options:

- `Authorization: Bearer <token>` header — preferred for non-browser clients.
- `?access_token=<token>` query param — required for browsers because the
  `WebSocket` API cannot set headers.

Returns 404 if the capture is not accessible to the current user.

### 3.2 Frame format

All frames are JSON text. Both directions use:

- A `type` discriminator at the top level.
- `camelCase` for every field, including those nested inside variants.
  Backend serde derives use
  `#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]`.

### 3.3 Client → server messages

| `type` | Fields | Purpose |
|--------|--------|---------|
| `setFilters` | `actionId?`, `filters: FilterSet` | Replace the active filter set. Resets the server-side viewport. |
| `setViewport` | `actionId?`, `startRow`, `endRow` | Declare the row range `[startRow, endRow)` the client is currently viewing. Server stores the viewport on the session and replies with a `block` covering it. Mirrors ag-grid's Viewport / Server-Side Row Model semantics. |
| `subscribeSignals` | `actionId?`, `subscriptionId`, `definitions[]` | Open a derived-signal subscription. |
| `unsubscribeSignals` | `actionId?`, `subscriptionId` | Close a subscription. |

`FilterSet`:

```ts
{
  query?: string;                // free-text quick filter
  protocol?: string;
  source?: string[];             // empty array == no filter
  destination?: string[];
  expression?: string;           // boolean predicate over signals
  replayElapsedMs?: number;      // virtual time cursor
}
```

Signal definition:

```ts
{
  signalId: string;
  name: string;
  valueExpression: string;       // numeric expression over flattened signals
  includeExpression: string;     // boolean predicate; empty == include all
}
```

### 3.4 Server → client messages

| `type` | Fields | When |
|--------|--------|------|
| `block` | `actionId?`, `startRow`, `endRow`, `rows[]`, `lastRow?`, `protocols[]`, `totalMatching` | Reply to `setViewport`. `lastRow` is set when the block reaches the end of the dataset; ag-grid uses it as the definitive row count. |
| `cachePurged` | `actionId?`, `totalMatching`, `protocols[]` | Sent after `setFilters` and after live mutations. Frontend calls `gridApi.purgeInfiniteCache()` and clears its accumulator. |
| `transaction` | `add[]?`, `update[]?`, `remove[]?` (ids), `totalMatching`, `lastRow?` | Batched dataset transaction: appended rows (Wireshark-style live tail), in-place row mutations, and removed ids. Frontend applies `add` via `gridApi.setRowCount(totalMatching, lastRow !== undefined)`, `update` via `gridApi.getRowNode(id).setData(row)`, and `remove` via a full `purgeInfiniteCache()` (the Infinite RM cannot punch holes). *(Reserved — wired end-to-end on the client; emit from the server when you implement live ingestion.)* |
| `signalSeries` | `actionId?`, `subscriptionId`, `series` | One per definition in a subscription, repeated when underlying state changes. |
| `error` | `actionId?`, `scope: "session" \| "messages" \| "signals"`, `message` | Out-of-band errors. `actionId` is set when the error correlates with a specific request, so promise-based helpers can reject. |

`series` shape:

```ts
{ signalId: string; name: string; matchedCount: number; points: SignalPoint[] }
```

### 3.5 `actionId` correlation

`actionId` is optional on every client message. The frontend uses it for two
purposes:

1. **One-shot promises.** `setViewport` and `evaluateSignalsOnce` send a fresh
   UUID and resolve when an event with the matching `actionId` arrives. An
   `error` event with the same `actionId` rejects the promise.
2. **Targeted error reporting.** The server echoes `actionId` on `error`
   events so the right request fails without breaking other in-flight work.

Multi-shot subscriptions (`subscribeSignals`) use `subscriptionId` for
correlation instead, so they keep firing after the original request resolves.

### 3.6 Pings

Browser-initiated ping/pong frames are echoed by the server. There is no
application-level keepalive; the session ends when either side closes.

---

## 4. Backend implementation

### 4.1 Per-connection session

```rust
struct AnalysisSocketSession {
    filters: AnalysisSocketFiltersInput,
    /// Half-open row range `[start, end)` the client is currently viewing.
    /// Updated on every `setViewport`. Future live-update emitters consult
    /// this to decide whether a row is in the visible window.
    viewport: Option<(usize, usize)>,
    signal_subscriptions: HashMap<String, AnalysisSocketSignalSubscription>,
}
```

Constructed fresh on every connection. There is no shared cache between
connections — each WS owns its own filter and subscription set.

### 4.2 Dispatch flow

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

Errors from the page loader are converted to `error` messages with `scope`
`Messages` for `setFilters`/`setViewport` and `Signals` for the signal actions.

### 4.3 Page loader

`load_capture_messages_page_for_query` is **shared** with the legacy REST
endpoint `GET /captures/:id/messages`. It applies the entire filter set
(quick filter, protocol, source/destination, expression, replay elapsed) and
returns:

```rust
struct CaptureMessagesPage {
    messages: Vec<ParsedMessageDto>,
    total_matching_messages: usize,
    next_offset: Option<usize>,
    protocols: Vec<ProtocolSummaryDto>,
    signal_formats: BTreeMap<String, String>,
    // ...
}
```

Block-size limits:

| Constant | Value |
|----------|-------|
| `DEFAULT_MESSAGE_PAGE_SIZE` | 100 |
| `MAX_MESSAGE_PAGE_SIZE` | 500 |

The grid asks in 100-row chunks (`cacheBlockSize = 100`).

### 4.4 Serde caveat

Both `AnalysisSocketClientMessage` and `AnalysisSocketServerMessage` use:

```rust
#[serde(tag = "type",
        rename_all = "camelCase",
        rename_all_fields = "camelCase")]
```

`rename_all` alone only renames variant tags. **`rename_all_fields` is
required** to camelCase fields inside variants (e.g. `start_row` →
`startRow`). Forgetting it produces the exact error
`Invalid analysis socket payload: missing field \`start_row\``.

---

## 5. Frontend implementation

### 5.1 Socket client

[apps/web/netalizer/src/features/analysis/lib/analysis-socket.ts](apps/web/netalizer/src/features/analysis/lib/analysis-socket.ts)

```ts
export class AnalysisSocketClient {
  subscribe(handlers): () => void;
  setFilters(filters): string;                            // returns actionId
  setViewport(startRow, endRow): Promise<BlockEvent>;     // viewport-driven
  subscribeSignals(subscriptionId, definitions): string;
  unsubscribeSignals(subscriptionId): string;
  evaluateSignalsOnce(definitions): Promise<Series[]>;
  dispose(): void;
}
```

Highlights:

- **Multi-listener.** `subscribe(handlers)` returns an unsubscribe function.
  The workspace and the signals view subscribe independently.
- **One-shot bridging.** `setViewport` and `evaluateSignalsOnce` register a
  short-lived subscriber, send the request with a fresh `actionId`, resolve
  on the matching reply, and reject on a matching `error`.
- **Outgoing queue.** Calls made before `open` are buffered and replayed
  once the socket opens.
- **Hydration.** Incoming `ApiParsedMessage[]` from `block`/`transaction` is
  immediately converted to `ParsedMessage[]` via `hydrateParsedMessages`.

### 5.2 Grid wrapper

[apps/web/netalizer/src/features/analysis/components/message-grid.tsx](apps/web/netalizer/src/features/analysis/components/message-grid.tsx)

Dual mode:

| Prop          | Used for                        | Row model      |
|---------------|---------------------------------|----------------|
| `messages`    | mock/in-memory captures         | `clientSide`   |
| `datasource`  | persisted captures over the WS  | `infinite`     |

ag-grid does **not** support changing `rowModelType` after mount, so we set:

```tsx
<AgGridReact key={useInfinite ? "infinite" : "clientSide"} … />
```

so React remounts when the source switches. Without it, a workspace that
mounts before the socket has produced a datasource gets stuck on the loading
overlay forever.

Other knobs:

```ts
cacheBlockSize:          100   // matches DEFAULT_MESSAGE_PAGE_SIZE
maxBlocksInCache:         20
cacheOverflowSize:         2
infiniteInitialRowCount: 100
getRowId: p => p.data.id       // required for setData() row updates
```

The grid exposes its `GridApi` via `onGridReady(api)`.

### 5.3 Workspace wiring

[apps/web/netalizer/src/features/analysis/components/analysis-workspace.tsx](apps/web/netalizer/src/features/analysis/components/analysis-workspace.tsx)

```tsx
const gridApiRef = useRef<GridApi<ParsedMessage> | null>(null);

const messageDatasource = useMemo<IDatasource | undefined>(() => {
  if (!analysisSocket) return undefined;
  return {
    getRows: (params) => {
      analysisSocket
        .setViewport(params.startRow, params.endRow)
        .then((b) => params.successCallback(b.rows, b.lastRow))
        .catch(() => params.failCallback());
    },
  };
}, [analysisSocket]);
```

Lifecycle:

```mermaid
sequenceDiagram
    autonumber
    participant U as User
    participant W as Workspace
    participant G as ag-grid
    participant C as AnalysisSocketClient
    participant S as Server

    U->>W: open /captures/:id
    W->>C: createAnalysisSocketClient(captureId)
    C->>S: WS open
    W->>C: setFilters(initialFilters)
    C->>S: setFilters {…}
    S-->>C: cachePurged {totalMatching, protocols}
    C-->>W: onCachePurged
    W->>G: gridApi.purgeInfiniteCache()
    G->>C: IDatasource.getRows(0, 100)
    C->>S: setViewport {start:0, end:100, actionId}
    S-->>C: block {actionId, rows, lastRow?}
    C-->>G: successCallback(rows, lastRow)

    U->>W: scroll
    G->>C: getRows(100, 200)
    C->>S: setViewport {start:100, end:200, actionId}
    S-->>C: block
    C-->>G: rows

    U->>W: change filter
    W->>C: setFilters(new)
    C->>S: setFilters
    S-->>C: cachePurged
    C-->>W: onCachePurged
    W->>G: purgeInfiniteCache()

    Note over W,S: Live ingestion (future)
    S-->>C: transaction {add, update, remove, totalMatching, lastRow?}
    C-->>W: onTransaction
    W->>G: api.setRowCount(totalMatching, lastRow!==undefined)
    W->>G: getRowNode(id).setData(row)  per update
    W->>G: purgeInfiniteCache()  if remove non-empty

    U->>W: navigate away
    W->>C: dispose()
    C->>S: WS close
    Note over S: AnalysisSocketSession dropped
```

Filter-change detail:

1. Workspace recomputes `analysisSocketFilters` from local UI state.
2. Effect fires `analysisSocket.setFilters(filters)`.
3. Server replies `cachePurged` → handler clears the local accumulator and
   calls `gridApi.purgeInfiniteCache()`.
4. ag-grid refetches each visible block via the datasource.
5. Server re-emits `signalSeries` for every active subscription (the signals
   view sees them via its own `subscribe`).

Jump-to-offset uses `gridApi.ensureIndexVisible(index, "top")`.

### 5.4 Signals view

[apps/web/netalizer/src/features/analysis/components/overview-charts.tsx](apps/web/netalizer/src/features/analysis/components/overview-charts.tsx)

Accepts an `evaluatePersistedSignals` prop. The workspace passes
`(definitions) => analysisSocket.evaluateSignalsOnce(definitions)` for
persisted captures. Mock captures fall back to
`POST /captures/:id/signals/evaluate`. One-off expression validation still
uses `POST /evaluate-signal`.

For long-lived live charts, call `subscribeSignals(id, defs)` once and listen
for `onSignalSeries` — the server re-emits whenever filters change.

---

## 6. Live transactions (Wireshark-style live tail)

Live captures keep ingesting after the WebSocket is open. The `transaction`
server message is the live-update vehicle, modelled on ag-grid's
`applyTransaction` API.

### 6.1 Shape

```ts
{
  type: "transaction",
  add?: ParsedMessage[],     // appended at the end of the dataset
  update?: ParsedMessage[],  // in-place mutations of existing rows
  remove?: string[],         // ids that no longer exist
  totalMatching: number,     // post-transaction count, always present
  lastRow?: number           // set once the dataset is sealed
}
```

### 6.2 Application rules (client side)

| Operation | Grid action | Why |
|-----------|-------------|-----|
| `add[]` non-empty | `gridApi.setRowCount(totalMatching, lastRow !== undefined)` | Infinite RM grows its known row count without invalidating already-cached blocks. The viewport block that contained the previous tail will re-fetch automatically when scrolled into view. |
| `update[]` non-empty | For each row: `gridApi.getRowNode(row.id)?.setData(row)` | Targeted in-place repaint. No-ops cheaply when the row isn't currently in cache (i.e. not in the viewport). |
| `remove[]` non-empty | `gridApi.purgeInfiniteCache()` then re-fetch | The Infinite RM can't punch holes in cached blocks, so a removal forces a full re-page. Removes are expected to be rare. |

`totalMatching` is **always** trusted on the client — it's the canonical row
count after the transaction is applied.

### 6.3 Emission rules (server side)

The server should:

1. **Coalesce.** Buffer ingested messages for a short tick (e.g. 50 ms) and
   emit a single `transaction` per tick. This bounds frame rate and keeps
   the UI smooth.
2. **Use the viewport.** Push `update` rows only when the affected row is
   inside `session.viewport` (see §4.1). Out-of-viewport rows are picked up
   the next time the client scrolls them in via `setViewport`.
3. **Always set `totalMatching`.** Even if the transaction only contains
   `update` rows, include the current total so the client never drifts.
4. **Set `lastRow`** when (and only when) the dataset is known to be sealed.

### 6.4 Wireshark-style scrolling tail

When `transaction.add` arrives:

- The grid's row count grows (`setRowCount`).
- If the user is scrolled to the bottom, the new tail comes into view
  naturally on the next render — the viewport's `getRows(start, end)` will
  cover the freshly-added rows and trigger a `setViewport` that returns the
  new rows.
- A future "auto-scroll-to-bottom" toggle (Wireshark's *Go to Last Packet*
  - *Auto Scroll in Live Capture*) is a UI-only feature on top of this
  protocol — call `gridApi.ensureIndexVisible(totalMatching - 1, "bottom")`
  inside `onTransaction` whenever the toggle is on.

### 6.5 Sequence diagram

```mermaid
sequenceDiagram
    autonumber
    participant Source as Live capture source
    participant S as Server
    participant C as AnalysisSocketClient
    participant W as Workspace
    participant G as ag-grid

    Source-->>S: new packet(s) ingested
    Note over S: buffer for ~50 ms tick
    S-->>C: transaction {add:[…], totalMatching:N+k}
    C-->>W: onTransaction
    W->>G: api.setRowCount(N+k, false)
    W->>W: accumulator.upsert(add)

    Source-->>S: late-arriving correction (e.g. signal re-decode)
    S-->>C: transaction {update:[row], totalMatching:N+k}
    C-->>W: onTransaction
    W->>G: getRowNode(id).setData(row)

    Source-->>S: capture sealed
    S-->>C: transaction {totalMatching:M, lastRow:M}
    C-->>W: onTransaction
    W->>G: api.setRowCount(M, true)
```

### 6.6 Filter changes during a live tail

While ingestion is running, a `setFilters` from the client still wins:

1. Server clears the session viewport.
2. Server emits `cachePurged` with the new total.
3. Client purges grid cache + accumulator.
4. Server keeps emitting `transaction` events — but they're now relative to
   the new filtered dataset.

The frontend doesn't need to special-case this: `onCachePurged` already
purges the grid, and the next `transaction` arrives with a `totalMatching`
that's already filter-aware.

---

## 7. Mock vs persisted captures

| Trait | Persisted (real upload) | Mock (in-memory sample) |
|-------|-------------------------|--------------------------|
| Transport | WebSocket | REST (`/captures/:id/messages`) |
| Row model | Infinite | Client-Side |
| Filters | Server-side | Client-side via ag-grid quickFilter |
| Signals | `evaluateSignalsOnce` over WS | `POST /captures/:id/signals/evaluate` |
| Workspace passes | `datasource` | `messages` |

The two modes are toggled by `session.mockCapture`. The `MessageGrid`
component handles both via its dual-mode props plus the `key` swap.

---

## 8. Failure modes & gotchas

| Symptom | Root cause | Fix |
|---------|-----------|-----|
| `Invalid analysis socket payload: missing field \`start_row\`` | Variant fields not camelCased | Add `rename_all_fields = "camelCase"` on the enum. |
| Grid stuck on the ag-grid loading overlay | Component mounted with `clientSide` row model and switched to `infinite` later | Force remount with `key={useInfinite ? "infinite" : "clientSide"}`. |
| `WebSocket` rejected by browser with 401 | Browser cannot set `Authorization` header | Use `?access_token=…` query param. |
| Block too large → server rejects | `endRow - startRow > MAX_MESSAGE_PAGE_SIZE` | Keep `cacheBlockSize ≤ 500`. Default 100 is fine. |
| `setData()` no-op | Missing `getRowId` on `AgGridReact` | Already configured to `p => p.data.id`. Don't remove it. |
| `setData()` no-op despite correct `getRowId` | Row isn't currently in the Infinite RM cache (out of viewport) | Expected — out-of-viewport updates are picked up on the next `setViewport`. Server should prefer to emit `update` rows only for rows inside `session.viewport`. |
| Live tail row count never grows | Transaction handler didn't call `setRowCount` | Always call `gridApi.setRowCount(totalMatching, lastRow !== undefined)` inside `onTransaction`. |
| Holes in the grid after a removal | Tried to apply `remove` without purging | The Infinite RM can't punch holes. Call `purgeInfiniteCache()` whenever `transaction.remove` is non-empty. |
| Mock capture stuck loading | Datasource passed instead of `messages` | Toggle on `session.mockCapture` in the workspace JSX. |
| One-shot promise never resolves | `actionId` not echoed by the server | Server *must* echo `actionId` on the matching `block`/`error`. |

---

## 9. Operational notes

### 8.1 Migrations

Postgres migrations live under
`services/rust/netalizer-server/database/migrations/`. They are applied at
server start by `sqlx`, which records each file's checksum in
`_sqlx_migrations`.

If you edit a previously-applied migration, sqlx refuses to start with
`migration N was previously applied but has been modified`. In dev, reset
the DB via `make service-erase s=db && make service-up s=netalizer`.

Use `$$ … $$` (no spaces) for PL/pgSQL `DO` blocks — most SQL formatters
mangle them into `$ $`, which Postgres parses as `syntax error at or near "$"`.

### 8.2 Local dev loops

| Layer | Command | Notes |
|-------|---------|-------|
| Backend typecheck | `cargo check -p netalizer_server` | Fast feedback on protocol changes. |
| Frontend typecheck | `cd apps/web/netalizer && npx tsc -b --noEmit` | Catches DTO drift. |
| Full stack | `make service-up s=netalizer` | Hot-reloads Rust and Vite. |

### 8.3 Auth on the socket

The handler accepts both an `Authorization` header and `?access_token=…`, so
non-browser clients can use the header and browsers can use the query param.
The query param is the same JWT used for REST, just URL-passed.

---

## 10. Files

Backend:

- [services/rust/netalizer-server/src/main.rs](services/rust/netalizer-server/src/main.rs) —
  `AnalysisSocket*` types, `capture_analysis_socket`,
  `handle_capture_analysis_socket_message`, page loader.

Frontend:

- [apps/web/netalizer/src/features/analysis/lib/analysis-socket.ts](apps/web/netalizer/src/features/analysis/lib/analysis-socket.ts) — `AnalysisSocketClient`.
- [apps/web/netalizer/src/features/analysis/components/message-grid.tsx](apps/web/netalizer/src/features/analysis/components/message-grid.tsx) — ag-grid wrapper (Infinite RM + Client-Side dual mode).
- [apps/web/netalizer/src/features/analysis/components/analysis-workspace.tsx](apps/web/netalizer/src/features/analysis/components/analysis-workspace.tsx) — datasource memo, socket subscription, filter wiring.
- [apps/web/netalizer/src/features/analysis/components/overview-charts.tsx](apps/web/netalizer/src/features/analysis/components/overview-charts.tsx) — Signals view, uses `evaluateSignalsOnce`.

Related docs:

- [docs/messages-and-signals-pages.md](docs/messages-and-signals-pages.md)
- [docs/netalizer-product-documentation.md](docs/netalizer-product-documentation.md)
