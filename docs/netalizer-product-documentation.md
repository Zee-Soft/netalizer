# Netalizer Product Documentation

## Purpose

This document describes the current implemented Netalizer product: what it does, how the major workflows operate, how the frontend and backend are structured, what data is persisted, how protocol management works, how capture analysis works, and which current constraints shape product behavior.

This is a current-state product document, not a target-state roadmap. Where the repository clearly indicates a future direction that differs from current behavior, that is called out explicitly.

## Product Summary

Netalizer is a protocol-aware data analysis application for vehicle and network captures.

At a product level it combines six major capabilities:

1. Fleet and vehicle organization.
2. Device registry (physical Netalizer agents in the field).
3. Platform and protocol management.
4. Built-in and user-managed protocol libraries.
5. Capture ingestion for both message-oriented and signal-oriented data.
6. Interactive message and signal analysis.
7. Team and direct-access administration.

The product is built from a React web application, a Rust HTTP API, PostgreSQL for metadata, S3-compatible object storage for large binary and cached data, and a set of Rust parsing crates that turn raw bytes into structured protocol messages and signals.

## Table Of Contents

1. Purpose and summary
2. Core product model
3. Product areas
4. Route map and user workflows
5. Entity model and domain concepts
6. Capture and protocol lifecycles
7. Access model
8. Frontend and backend architecture
9. API surface and parsing stack
10. Storage model and backend-owned display model
11. Constraints, current gaps, and end-to-end behavior

## Core Product Model

Netalizer organizes work around two parallel structures:

- Operational structure: fleets, vehicles, **devices**, captures, teams, and grants.
- Decode structure: platforms, platform versions, global protocols, platform protocols, and built-in protocol definitions.

In practice, a user creates a fleet and vehicle, associates the vehicle with a platform and optionally a platform version, uploads or edits protocol definitions for that platform, uploads captures for a vehicle, and then opens those captures in either the Messages or Signals analysis workspace.

## High-Level Architecture

```mermaid
flowchart LR
  User[User] --> UI[React Web UI]
  UI --> API[netalizer_server]

  API --> PG[(PostgreSQL)]
  API --> S3[(MinIO and S3-compatible storage)]
  API --> Parser[message_parser]

  Parser --> BP[binary_parser]
  Parser --> YML[yml_parser]
  Parser --> DBC[dbc_parser]
  Parser --> VSDB[vsdb_parser]
  Parser --> MF4[mf4_parser]
  Parser --> PCAP[pcap_parser]
  YML --> Hooks[protocol_to_hook]
  DBC --> Hooks
  VSDB --> Hooks
  Hooks --> BP

  Builtins[data/andf-files built-ins] --> API
  Tools[tools/rust helpers] --> Parser
```

## Product Areas

### 1. Fleets And Vehicles

The Fleets area is the operational workspace.

Users can:

- create fleets
- create vehicles within fleets
- associate vehicles to platforms
- optionally pin vehicles to a specific platform version
- upload captures against vehicles
- open captures into the analysis workspace

Primary frontend entry point:

- `apps/web/netalizer/src/pages/fleets-page.tsx`

Important behavior:

- captures attach to vehicles
- vehicles can resolve platform and platform version context for protocol selection
- vehicles can have one or more **devices** (physical Netalizer agents) assigned to them
- capture rows show capture kind (`message` or `signal`)
- opening a capture opens a per-capture WebSocket analysis session and persists session metadata in browser storage

### 2. Devices

The Devices area is the **fleet of physical capture units**. A *device* is
the Raspberry-Pi-based hardware running
[`netalizer-device-agent`](../services/rust/netalizer-device-agent/README.md):
it taps one or more CAN, Ethernet, LIN, … networks and re-publishes every
frame it sees onto the central NATS cluster.

Users can:

- register a device by its stable `agentId` (matches the
  `--device-id` flag the agent publishes under)
- give it a human-readable name and description
- assign or unassign a device to a vehicle
- see live status (online/offline, last-seen, per-interface frame counts)
  merged in from the in-memory `LiveSource` (driven by NATS heartbeats)
- delete the persistent record (live traffic continues but is
  unattributed until re-registered)

Primary frontend entry points:

- `apps/web/netalizer/src/pages/devices-page.tsx` — top-level admin view of
  every device the caller can see
- `apps/web/netalizer/src/features/devices/components/devices-list.tsx` —
  reusable list/CRUD component. The vehicle detail panel in
  `fleets-page.tsx` embeds the same component filtered to the current
  vehicle.

Important behavior:

- the persistent record is the source of truth — device records survive
  even when the agent is offline
- live status is a transient overlay populated from NATS
  `netalizer.device.<id>.heartbeat`
- assigning a device to a vehicle requires write access on that vehicle;
  the dedicated `PUT /devices/{id}/vehicle` endpoint enforces this and
  accepts an explicit `null` to unassign
- the WebSocket `GET /devices/{id}/live/ws` accepts the device's UUID and
  internally resolves it to the `agentId` used on NATS, so the client
  never has to know the agent's stable string id

### 2. Platforms And Protocols

The Platforms area is the decode-management workspace.

Users can:

- create platforms
- create and duplicate platform versions
- edit version label and notes
- view platform-specific protocols
- manage global protocols
- open the protocol editor in platform or global context

Primary frontend entry points:

- `apps/web/netalizer/src/pages/platforms-layout.tsx`
- `apps/web/netalizer/src/pages/platforms-page.tsx`
- `apps/web/netalizer/src/pages/protocol-editor-page.tsx`

Important behavior:

- global protocols are shared library entries
- built-in global protocols are read-only
- platform protocols are version-scoped persisted protocol records
- platform version rows can filter the visible protocol list
- protocol save now supports in-place update for existing user-managed records

### 3. Protocol Editor

The Protocol Editor is the authoring surface for ANDF, DBC, and VSDB-backed protocol content.

Users can:

- load a protocol from the platform library or global library
- import a local file into the editor
- edit raw source
- author ANDF hooks, decodings, and signal templates using higher-level editor components
- export the draft to disk
- save the draft back to its current scope

Important editor behavior:

- the editor maintains a user-facing protocol name separately from the uploaded filename
- when saving, the uploaded filename is normalized to a valid extension for the current protocol kind
- display names are sent independently of filenames
- saving an existing platform/global protocol now updates the same record instead of creating a new one

### 4. Analysis Workspace

The analysis workspace has two views over the same persisted capture session:

- Messages view
- Signals view

The intended product model for both pages is backend-owned presentation. The backend is the source of truth for the available data, the active window into that data, and the shaped results that should be rendered. The frontend's job is to render the current server-selected slice, apply user input, and request the next slice or derived result. This avoids shipping an entire capture to the browser and is the foundation needed for very large captures, live streams, and replayable sessions.

Primary frontend entry points:

- `apps/web/netalizer/src/features/analysis/pages/messages-page.tsx`
- `apps/web/netalizer/src/features/analysis/pages/signals-page.tsx`
- `apps/web/netalizer/src/features/analysis/components/analysis-workspace.tsx`

Capabilities include:

- selecting a capture from a data-select flow
- browsing server-paged decoded messages
- filtering by text, protocol, source, destination, and expression
- inspecting message metadata, signal trees, flattened signals, and payload hex
- promoting signals into filter expressions
- browsing signal-oriented visualizations backed by persisted capture evaluation

### 4.1 Messages View

The Messages view is fully aligned with the intended backend-owned model.

Current behavior:

- the UI opens a per-capture WebSocket at `/captures/:capture_id/analysis/ws` and uses it for all message and signal traffic
- the grid uses ag-grid's Infinite Row Model; on scroll it tells the server `setViewport { startRow, endRow }` to declare the visible window, and the server replies with a `block` covering that range
- the server stores the active filter set and the active viewport on the per-connection session, so the backend always knows what the user is looking at
- filtering is applied server-side for text, protocol, source, destination, and expression queries; a `setFilters` message replaces the filter set and the server emits `cachePurged` so the grid re-fetches
- decoded message sectors are cached server-side so the backend can serve windows of data efficiently
- the protocol carries `transaction { add, update, remove, totalMatching, lastRow? }` events for live mutations (Wireshark-style live tail, late corrections, retractions); the frontend applies `add` via `setRowCount`, `update` via `setData` on the affected row node, and `remove` via a cache purge
- live ingestion is wired end-to-end on the client; backend emission of `transaction` is reserved for the live-capture work

The frontend keeps only the currently visible blocks (Infinite RM cache) plus a small accumulator used by the Signals catalogue and some local UI state such as selected row, side-panel width, and persisted session selection.

Legacy REST endpoints (`GET /captures/:capture_id/messages`, `POST /captures/:capture_id/signals/evaluate`) are still served and reuse the same page loader; they remain in use only for mock/in-memory captures and one-off evaluations.

### 4.2 Signals View

The Signals view shares the analysis WebSocket with the Messages view and is mostly aligned with the intended backend-owned model.

Current behavior:

- the page shares the same capture session, the same WebSocket connection, the same filter set, and the same replay cursor as the Messages view
- saved and custom derived signals are evaluated server-side: the UI can either run a one-shot evaluation (`evaluateSignalsOnce`, an internal subscribe/unsubscribe over the WS) or open a long-lived subscription (`subscribeSignals` / `unsubscribeSignals`) that re-emits `signalSeries` whenever the underlying state changes
- the legacy `POST /captures/:capture_id/signals/evaluate` REST endpoint is still served and is used as a fallback when no WebSocket session is available (e.g. mock/in-memory captures)
- one-off expression validation (the formula editor) still uses `POST /evaluate-signal`
- the signal catalog shown in the UI is currently derived from the messages already loaded into the Messages accumulator

This means Signals is currently a hybrid model:

- catalog and some exploratory affordances are frontend-derived from the current loaded message slice
- evaluation of derived signals over the full capture is fully backend-side

Target behavior:

- the backend should own the signal catalog
- the backend should own signal windowing, aggregation, and replay position
- the frontend should receive only the chart/table payload needed for the current viewport or replay range
- live and replay streams already extend the same server-owned WebSocket model and the same `transaction` hook used by the Messages view; live signal updates will arrive as additional `signalSeries` emissions on the existing subscriptions

Detailed page-level documentation for both views lives in:

- `docs/messages-and-signals-pages.md` — product+engineering walkthrough of both pages
- `docs/analysis-websocket.md` — wire-level reference for the analysis WebSocket protocol (`setFilters`, `setViewport`, `subscribeSignals`, `block`, `cachePurged`, `transaction`, `signalSeries`, `error`)

### 5. Settings And Administration

The Settings area is for cross-cutting administration.

Current visible sections:

- Users
- Teams
- Access

Primary frontend entry points:

- `apps/web/netalizer/src/pages/settings-page.tsx`
- `apps/web/netalizer/src/pages/settings-users-page.tsx`
- `apps/web/netalizer/src/pages/settings-teams-page.tsx`
- `apps/web/netalizer/src/pages/settings-team-detail-page.tsx`
- `apps/web/netalizer/src/pages/settings-access-page.tsx`

Important behavior:

- the Users page is an aggregated directory, not a first-class users API-backed catalog
- users are inferred from team membership and direct grants
- access can be granted to fleets and vehicles
- permissions are action-based: view, create, edit, delete

## Frontend Route Map

The web app route tree is defined in `apps/web/netalizer/src/App.tsx`.

```mermaid
flowchart TD
  Root[Root route slash] --> Fleets[Fleets route slash fleets]
  Root --> Devices[Devices route slash devices]
  Root --> Platforms[Platforms route slash platforms]
  Platforms --> PlatformsIndex[Platforms index route]
  Platforms --> ProtocolEditor[Platforms editor route]
  Root --> Messages[Messages route slash messages]
  Messages --> MessagesSelect[Messages data-select route]
  Root --> Signals[Signals route slash signals]
  Signals --> SignalsSelect[Signals data-select route]
  Root --> Settings[Settings route slash settings]
  Settings --> SettingsUsers[Settings users route]
  Settings --> SettingsTeams[Settings teams route]
  Settings --> SettingsTeamDetail[Settings team detail route]
  Settings --> SettingsAccess[Settings access route]
```

Resolved route paths:

- `/`
- `/fleets`
- `/devices`
- `/platforms`
- `/platforms/editor`
- `/messages`
- `/messages/data-select`
- `/signals`
- `/signals/data-select`
- `/settings`
- `/settings/users`
- `/settings/teams`
- `/settings/teams/:teamId`
- `/settings/access`

## Primary User Workflows

### Workflow A: Create Operational Context

1. Create a platform.
2. Create a version for that platform.
3. Create a fleet.
4. Create a vehicle in that fleet.
5. Associate the vehicle with a platform and optionally a platform version.

### Workflow A.1: Provision And Register A Device

1. Image the Raspberry Pi headlessly with the scripts in
   `services/rust/netalizer-device-agent/scripts/` (`flash-pi-headless.sh`
   on the host; `setup-waveshare-2ch-canfd.sh` + `setup-pi-ap.sh` run
   automatically on first boot).
2. Boot the Pi. It comes up with `can0`/`can1` configured, a Wi-Fi AP for
   in-vehicle technicians (`uap0`), and the device agent connected to the
   local NATS leaf.
3. In the web UI, open `/devices` and click **Register**.
4. Enter the device's `agentId` (the `--device-id` the agent published —
   defaults to the Pi's hostname), a display name, and optionally pick a
   vehicle to assign it to.
5. The device appears in the list with a live status badge as soon as its
   first heartbeat reaches the server.

### Workflow B: Add Protocol Logic

1. Open the Platforms workspace.
2. Upload a global protocol or open the protocol editor.
3. Create or edit a platform-specific protocol for the active platform/version.
4. Save the protocol.
5. The protocol becomes available when decoding captures in matching platform context.

### Workflow C: Upload A Capture

1. Open the Fleets workspace.
2. Select a vehicle.
3. Upload a capture file.
4. The backend determines whether the capture is `message` or `signal`.
5. The capture record is persisted and becomes visible in the vehicle capture list.
6. Open the capture to enter the analysis workspace.

### Workflow D: Analyze Messages Or Signals

1. Open a persisted capture from Fleets or the data-select flow.
2. The frontend loads a server-provided working slice rather than the full capture.
3. Use Messages view for protocol/message browsing over paged server data.
4. Use Signals view for signal-centric exploration and backend-derived signal evaluation.
5. Apply query, protocol, endpoint, and expression filters.
6. Inspect message detail, signal trees, flattened signal values, and signal plots.

### Workflow E: Manage Access

1. Open Settings > Teams to create teams and manage members.
2. Open Settings > Access.
3. Choose a fleet or vehicle.
4. Grant direct user access and/or team access.
5. Permissions flow into visibility and allowed write/update/delete operations.

## Entity Model

The following diagram shows the current implemented product entity relationships.

```mermaid
erDiagram
  FLEET ||--o{ VEHICLE : contains
  VEHICLE }o--|| PLATFORM : uses
  PLATFORM ||--o{ PLATFORM_VERSION : has
  PLATFORM ||--o{ PROTOCOL_DATABASE : owns
  PLATFORM_VERSION ||--o{ PROTOCOL_DATABASE : snapshots
  VEHICLE ||--o{ CAPTURE : receives
  VEHICLE ||--o{ DEVICE : assigned_to
  TEAM ||--o{ TEAM_MEMBER : has
  FLEET ||--o{ FLEET_USER_GRANT : grants
  FLEET ||--o{ FLEET_TEAM_GRANT : grants
  VEHICLE ||--o{ VEHICLE_USER_GRANT : grants
  VEHICLE ||--o{ VEHICLE_TEAM_GRANT : grants

  FLEET {
    string id
    string name
    string slug
    string description
  }
  VEHICLE {
    string id
    string fleet_id
    string platform_id
    string platform_version_id
    string name
    string slug
    string description
  }
  PLATFORM {
    string id
    string name
    string slug
    string description
  }
  PLATFORM_VERSION {
    string id
    string platform_id
    int version_number
    string label
    string notes
  }
  PROTOCOL_DATABASE {
    string id
    string name
    string file_name
    string file_kind
    string platform_id
    string platform_version_id
  }
  GLOBAL_PROTOCOL {
    string id
    string name
    string slug
    string file_kind
  }
  CAPTURE {
    string id
    string file_name
    string capture_kind
    string vehicle_id
  }
  DEVICE {
    string id
    string owner_user_id
    string agent_id
    string name
    string description
    string vehicle_id
  }
  TEAM {
    string id
    string name
    string slug
  }
  TEAM_MEMBER {
    string team_id
    string subject
    string role
  }
  FLEET_USER_GRANT {
    string fleet_id
    string subject
    string permissions
  }
  FLEET_TEAM_GRANT {
    string fleet_id
    string team_id
    string permissions
  }
  VEHICLE_USER_GRANT {
    string vehicle_id
    string subject
    string permissions
  }
  VEHICLE_TEAM_GRANT {
    string vehicle_id
    string team_id
    string permissions
  }
```

The ER diagram is intentionally product-oriented rather than migration-exact. It highlights ownership and operational relationships, not every SQL join table or audit column.

## Current Important Domain Concepts

### Platform

A platform is the top-level decode grouping. It represents a protocol family or product line that can own multiple versions and platform-specific protocol definitions.

### Platform Version

A platform version is a snapshotable decode context. Protocol databases attach to a platform version. The UI lets users filter by version and duplicate versions.

### Global Protocol

A global protocol is a library-level protocol available outside a specific platform. These include:

- built-in protocols from `data/andf-files`
- user-uploaded global protocols

Built-in protocols are read-only.

### Protocol Database

A protocol database is a user-managed protocol artifact bound to a platform and platform version.

Supported kinds:

- ANDF (`.yml`, `.yaml`)
- DBC (`.dbc`)
- VSDB (`.vsdb`)

Each protocol database stores:

- user-facing `name`
- original uploaded `file_name`
- `file_kind`
- file metadata
- checksum
- object storage key
- platform and platform-version scope

### Capture

A capture is a persisted uploaded dataset associated to a vehicle.

Current capture kinds:

- `message`: message/frame-oriented capture requiring decode
- `signal`: signal-oriented capture that bypasses message decode

Each capture stores:

- original filename
- content type
- file size
- checksum
- storage key
- decoded message counts
- cached sector counts
- resolved fleet/vehicle/platform context
- effective permission for the current user

## Capture Kind Model

Capture ingestion now distinguishes between message data and signal data.

### Message captures

Examples:

- `.pcap`
- `.pcapng`
- `.blf`
- `.asc`
- some `.mf4`

Behavior:

- raw file stored in object storage
- capture row inserted in PostgreSQL
- protocol parser built from scope
- capture decoded into parsed messages
- decoded sectors cached
- capture record returned immediately so the UI can open the analysis WebSocket and request the initial viewport

### Signal captures

Examples:

- `.csv`
- `.parquet`
- signal-oriented `.mf4`

Behavior:

- raw file stored in object storage
- capture row inserted in PostgreSQL with `capture_kind = signal`
- message decoder skipped
- analysis WebSocket returns an empty viewport
- future signal-specific pipeline can consume the stored artifact

### Kind detection

Current detection priority:

1. explicit multipart `kind` field, when supplied
2. extension-based inference
3. special `.mf4` sniffing for signal blocks (`##AT`, `##CG`, `##SI`)

## Capture Lifecycle

Two distinct backend flows exist during capture ingest:

- a decode-and-cache path for message captures
- a persist-only path for signal-native captures

```mermaid
sequenceDiagram
  participant User
  participant UI
  participant API
  participant DB
  participant S3
  participant Parser

  User->>UI: Upload capture for vehicle
  UI->>API: POST /captures (file, vehicleId, optional kind)
  API->>API: Resolve capture kind
  API->>API: Resolve vehicle/platform scope
  API->>S3: Store raw object
  API->>DB: Insert capture metadata

  alt message capture
    API->>Parser: Build parser from built-ins + scoped protocols
    Parser-->>API: Parsed messages and signal maps
    API->>S3: Store decoded sectors
    API->>DB: Store sector metadata
  else signal capture
    API->>API: Skip message decode
  end

  API-->>UI: Capture record
  UI->>API: WS /captures/:id/analysis/ws
  UI->>API: setFilters / setViewport {startRow, endRow}
  API-->>UI: cachePurged + block (rows for the requested viewport)
  Note over UI,API: future live ingestion: API-->>UI: transaction {add, update, remove}
```

Operational notes:

- upload returns enough data for the UI to open the analysis WebSocket immediately without waiting for a second full decode pass
- message captures are chunked into decoded sectors so later viewport reads can avoid reparsing the original raw capture on every request
- signal captures are stored durably first, leaving room for a future dedicated signal-native indexing and query pipeline

## Protocol Lifecycle

Protocol persistence separates display identity from file identity.

That matters because:

- the product name shown in the UI should be stable and human-friendly
- the uploaded filename must still preserve the right extension for parser and export behavior
- updating an existing protocol should overwrite the same stored artifact and metadata record rather than creating a new logical protocol by mistake

```mermaid
sequenceDiagram
  participant User
  participant Editor
  participant API
  participant S3
  participant DB

  User->>Editor: Create or open protocol
  Editor->>Editor: Normalize filename and display name

  alt new global protocol
    Editor->>API: POST /global-protocols
    API->>S3: Store protocol object
    API->>DB: Insert global_protocol row
  else update global protocol
    Editor->>API: PUT /global-protocols/:id
    API->>S3: Overwrite existing object
    API->>DB: Update same row
  else new platform protocol
    Editor->>API: POST /databases
    API->>S3: Store protocol object
    API->>DB: Insert protocol_database row
  else update platform protocol
    Editor->>API: PUT /databases/:id
    API->>S3: Overwrite existing object
    API->>DB: Update same row
  end

  API-->>Editor: Updated record
```

Protocol name resolution order today is:

1. explicit multipart `name` field from the client
2. embedded ANDF top-level `name:` when the file kind is ANDF
3. filename stem fallback

## Access Control Model

Netalizer uses explicit action permissions rather than only coarse read/write/admin buckets.

Current access targets visible in the UI:

- fleets
- vehicles

Current access dimensions:

- direct user grant
- team grant

Current actions:

- `canView`
- `canCreate`
- `canEdit`
- `canDelete`

The UI normalizes access so any create/edit/delete permission implies view.

```mermaid
flowchart TD
  User[User] --> DirectGrant[Direct User Grant]
  User --> TeamMembership[Team Membership]
  TeamMembership --> TeamGrant[Team Grant]

  DirectGrant --> Fleet[Fleet]
  DirectGrant --> Vehicle[Vehicle]
  TeamGrant --> Fleet
  TeamGrant --> Vehicle

  Fleet --> Permissions[View / Create / Edit / Delete]
  Vehicle --> Permissions
```

## Frontend Architecture

### Routing and shell

- `apps/web/netalizer/src/App.tsx` defines the route tree.
- `AnalysisShell` is the shared analysis navigation shell used across major workspaces.
- `SettingsLayout` provides a dedicated administrative shell.

### Data access layer

All web-to-backend communication is centralized in:

- `apps/web/netalizer/src/features/analysis/lib/parser-client.ts`

Responsibilities include:

- auth token header management
- fetch wrappers for REST endpoints
- multipart protocol/capture upload helpers
- capture session persistence in browser storage
- response normalization into frontend types

### State model

The frontend is largely route-local and component-local state.

Key patterns:

- query-string-driven selection in the Platforms area
- browser storage persisted capture session for analysis workspace handoff
- browser storage draft persistence in protocol editor
- explicit `refresh` callbacks rather than global state containers

This is deliberate for the current implementation, but it should not be confused with ownership of analysis data. Local browser state mostly holds:

- the selected capture/session pointer
- the currently loaded page window
- local panel layout state
- expression draft state
- local editor draft state

### Analysis workspace structure

The Messages and Signals pages are thin route wrappers around `AnalysisWorkspace`.

`AnalysisWorkspace` owns:

- selected capture session
- filter state
- expression dialog state
- selected message state
- side pane sizing
- analysis WebSocket session and viewport-driven datasource
- signal tree and signal filter interactions

This shared shell should be understood as UI orchestration, not the source of truth for analysis data. Product intent is that the backend owns the analysis state that matters at scale:

- current message window
- current signal window
- filter application results
- replay position
- live stream cursor
- summarized chart/table payloads

The frontend should remain a renderer and interaction surface over those server results.

### Detailed message viewport model

The Messages view is a server-windowed virtual data grid driven by ag-grid's Infinite Row Model and a single per-capture WebSocket. The browser never owns the full decoded corpus.

1. The user selects a persisted capture.
2. The frontend restores or creates a capture session and opens `WS /captures/:capture_id/analysis/ws`.
3. The frontend sends `setFilters` with the active filter set.
4. The server replies with `cachePurged { totalMatching, protocols }` so the grid drops any stale cache.
5. As the grid scrolls, ag-grid's `IDatasource.getRows(start, end)` fires; the frontend translates each call into `setViewport { startRow, endRow }`.
6. The server stores the viewport on the per-connection session, loads only the sectors needed for that slice, and replies with `block { rows, lastRow?, totalMatching, protocols }`.
7. Filter changes resend `setFilters`; the server resets the viewport and emits `cachePurged`, the grid invalidates its cache, and ag-grid re-asks for visible viewports.
8. Live ingestion (reserved on the backend, wired on the client) arrives as `transaction { add, update, remove, totalMatching, lastRow? }`. The client applies `add` via `setRowCount`, `update` via per-row `setData`, and `remove` via a cache purge.

```mermaid
sequenceDiagram
  participant User
  participant UI as ag-grid Infinite RM
  participant WS as Analysis WebSocket
  participant API
  participant Cache as Decoded sector cache

  User->>UI: Open capture in Messages
  UI->>WS: open
  UI->>WS: setFilters
  WS->>API: setFilters
  API-->>WS: cachePurged {totalMatching, protocols}
  WS-->>UI: onCachePurged
  UI->>WS: setViewport {0, 100}
  WS->>API: setViewport
  API->>Cache: read matching cached sectors
  Cache-->>API: sector payloads and metadata
  API-->>WS: block {rows, lastRow?, totalMatching}
  WS-->>UI: onBlock

  User->>UI: Scroll
  UI->>WS: setViewport {100, 200}
  WS-->>UI: block

  Note over API,UI: Future live ingestion
  API-->>WS: transaction {add, update, remove, totalMatching}
  WS-->>UI: onTransaction
```

### Detailed signal evaluation model

Current Signals view behavior is split across three modes, all sharing the same WebSocket session.

Persisted-capture one-shot:

- the frontend sends `subscribeSignals` with value and include expressions and unsubscribes after the matching `signalSeries` events arrive (`evaluateSignalsOnce`)
- the backend evaluates those expressions against decoded messages across the accessible capture
- the backend returns timestamped points for each derived series

Persisted-capture long-lived subscription:

- the frontend opens a long-lived `subscribeSignals` and listens for repeated `signalSeries` emissions whenever filters or underlying state change
- this is the basis for live signal updates without rebinding

Fallback (REST / in-memory):

- when there is no WebSocket session (mock/in-memory captures), the frontend uses `POST /captures/:capture_id/signals/evaluate` for persisted captures and falls back to client-side evaluation against in-memory messages otherwise
- one-off expression validation in the formula editor still uses `POST /evaluate-signal`

```mermaid
sequenceDiagram
  participant User
  participant UI
  participant WS as Analysis WebSocket
  participant API
  participant Cache as Decoded sector cache

  User->>UI: Define derived signal
  UI->>WS: subscribeSignals {definitions}
  WS->>API: subscribeSignals
  API->>Cache: iterate decoded sectors
  Cache-->>API: decoded messages
  API->>API: apply include and value expressions
  API-->>WS: signalSeries (one per definition)
  WS-->>UI: onSignalSeries

  User->>UI: Change filters
  UI->>WS: setFilters
  WS->>API: setFilters
  API-->>WS: signalSeries (re-emitted for active subscriptions)
```

## Backend Architecture

### Service

The backend is `netalizer_server`, built with Axum.

Primary service responsibilities:

- authentication
- REST routing
- multipart upload handling
- object-storage persistence
- SQL persistence via sqlx
- parser orchestration
- response shaping and OpenAPI generation

Key files:

- `services/rust/netalizer-server/src/main.rs`
- `services/rust/netalizer-server/src/repository.rs`
- `services/rust/netalizer-server/src/storage.rs`
- `services/rust/netalizer-server/src/response.rs`
- `services/rust/netalizer-server/src/auth.rs`
- `services/rust/netalizer-server/src/config.rs`

### Repository layer

`repository.rs` maps application operations onto SQL and returns typed records such as:

- `DbCapture`
- `DbProtocolDatabase`
- `DbGlobalProtocol`
- `DbFleet`
- `DbVehicle`
- `DbVehiclePlatform`
- `DbVehiclePlatformVersion`

### Storage layer

`storage.rs` persists large payloads to S3-compatible storage.

Important object categories:

- raw captures
- protocol databases
- global protocols
- decoded message sector JSON

### API Surface

The API is documented through OpenAPI and exposed by:

- `GET /openapi.json`
- `GET /docs`

## Current HTTP Surface By Domain

### Utility

- `GET /health`
- `GET /docs`
- `GET /openapi.json`

### Capture and analysis

- `GET /captures`
- `POST /captures`
- `DELETE /captures/:capture_id`
- `GET /captures/:capture_id/parsed`
- `GET /captures/:capture_id/messages`
- `WS /captures/:capture_id/analysis/ws`
- `POST /captures/:capture_id/shares/groups`
- `POST /captures/:capture_id/signals/evaluate`
- `POST /evaluate-expression`
- `POST /evaluate-signal`

Notes on these endpoints:

- `WS /captures/:capture_id/analysis/ws` is the primary analysis transport. It carries `setFilters`, `setViewport`, `subscribeSignals`, `unsubscribeSignals` from the client and `block`, `cachePurged`, `transaction`, `signalSeries`, `error` from the server. See `docs/analysis-websocket.md` for the wire-level reference.
- `GET /captures/:capture_id/messages` is the legacy server-paged message delivery path. It reuses the same page loader as the WebSocket and is kept for mock/in-memory flows.
- `POST /captures/:capture_id/signals/evaluate` is the legacy backend-wide derived-signal evaluation path for persisted captures. The WebSocket's `subscribeSignals` / `evaluateSignalsOnce` is the preferred entry point.
- `POST /evaluate-expression` and `POST /evaluate-signal` are utility evaluation endpoints and are not the long-term shape of a full backend-owned live/replay analysis protocol.

For the analysis UI, the important distinction is:

- transport endpoints return shaped result windows
- evaluation endpoints return derived results computed from decoded data
- the browser should not become the long-term holder of the full decoded corpus

### Protocols

- `GET /databases`
- `POST /databases`
- `PUT /databases/:database_id`
- `DELETE /databases/:database_id`
- `GET /databases/:database_id/content`
- `GET /global-protocols`
- `POST /global-protocols`
- `PUT /global-protocols/:protocol_id`
- `DELETE /global-protocols/:protocol_id`
- `GET /global-protocols/:protocol_id/content`

### Fleet, vehicle, platform context

- `GET /vehicle-context`
- `POST /fleets`
- `POST /vehicles`
- `GET /platforms`
- `POST /platforms`
- `GET /platforms/:platform_id/versions`
- `POST /platforms/:platform_id/versions`
- `POST /platforms/:platform_id/versions/:version_id/duplicate`
- `PATCH /platforms/:platform_id/versions/:version_id`
- `GET /platforms/:platform_id/versions/latest`

### Teams and grants

- `GET /groups`
- `POST /groups`
- `POST /groups/:group_id/members`
- `GET /teams`
- `POST /teams`
- `POST /teams/:team_id/members`
- `GET /fleets/:fleet_id/users`
- `POST /fleets/:fleet_id/users`
- `GET /fleets/:fleet_id/teams`
- `POST /fleets/:fleet_id/teams`
- `GET /vehicles/:vehicle_id/users`
- `POST /vehicles/:vehicle_id/users`
- `GET /vehicles/:vehicle_id/teams`
- `POST /vehicles/:vehicle_id/teams`
- `GET /platforms/:platform_id/users`
- `POST /platforms/:platform_id/users`
- `GET /platforms/:platform_id/teams`
- `POST /platforms/:platform_id/teams`

## Parsing Stack

The parser/runtime is provided by the Rust workspace crates.

### Core parser crates

- `binary_parser`: bit-level parsing engine and runtime
- `protocol_to_hook`: protocol compilation into hooks and expressions
- `message_parser`: composition layer that loads protocol definitions and parses buffers

### Format-specific crates

- `yml_parser`: ANDF YAML
- `dbc_parser`: CAN DBC
- `vsdb_parser`: VSDB
- `pcap_parser`: PCAP/PCAPNG
- `mf4_parser`: MF4

### Built-in ANDF library

Built-in protocol definitions live under:

- `data/andf-files/frame.yml`
- `data/andf-files/can/*`
- `data/andf-files/ethernet/*`

These include named built-ins such as:

- CAN
- ISO-TP
- Ethernet
- VLAN / Double VLAN
- ARP
- IPv4 / IPv6
- TCP / UDP
- ICMP / IGMP
- SOME/IP / SOME/IP-SD
- DoIP
- EtherCAT
- PTP / RTP / RTCP
- MRP / MSRP / MVRP

### Protocol resolution at decode time

At decode time the backend composes protocol knowledge from multiple sources:

1. built-in protocol assets under `data/andf-files`
2. global protocols visible to the current user
3. platform-scoped protocol databases associated with the resolved vehicle context

That decode scope is why vehicle-to-platform assignment matters operationally. A capture uploaded for a vehicle is not just a file attachment; it is also a request to decode using the protocol universe implied by that vehicle's current platform context.

## Storage Model

### PostgreSQL stores

- fleets
- vehicles
- platforms
- platform versions
- protocol databases
- global protocols
- captures
- decoded sector metadata
- teams/groups and memberships
- direct and team access grants

### Object storage stores

- raw capture files
- raw protocol/global protocol files
- decoded sector payloads

### Key patterns

```mermaid
flowchart TB
  subgraph S3[Object Storage Key Patterns]
    C1[Capture object by owner capture id and file name]
    P1[Protocol database object by owner database id and file name]
    G1[Global protocol object by protocol id and file name]
    D1[Decoded sector JSON by capture id and sector index]
  end
```

Representative examples:

- `captures/<owner_subject>/<capture_id>/<file_name>`
- `protocol-databases/<owner_subject>/<database_id>/<file_name>`
- `global-protocols/<protocol_id>/<file_name>`
- `decoded/<capture_id>/sectors/<sector_index>.json`

## Backend-Owned Display Model

The intended presentation architecture for analysis is:

1. The backend persists and indexes the full dataset.
2. The backend decides which window, page, or derived projection to send next.
3. The frontend renders only that shaped result.
4. User actions request another slice, aggregation, cursor movement, or replay step.

This design is important for four reasons:

- very large captures should not be shipped wholesale to the browser
- live-streamed data should extend an existing cursor/window model
- replay should be driven by backend cursors and time windows
- backend-side filtering and aggregation should keep frontend memory and CPU predictable

```mermaid
flowchart LR
  User[User interaction] --> UI[Frontend renderer]
  UI --> Query[Window / filter / replay request]
  Query --> API[Backend analysis service]
  API --> Store[Persisted capture and indexes]
  Store --> API
  API --> Projection[Page / chart / summary / replay slice]
  Projection --> UI
```

Current implementation status relative to that model:

- Messages: fully aligned. The view runs against ag-grid's Infinite Row Model with `setViewport` driving a per-connection WebSocket. The backend stores the active filter set and the active viewport on the session and replies with `block` events. A `transaction` channel is wired end-to-end on the client for live ingestion (Wireshark-style live tail, in-place updates, removals); backend emission is reserved for the live-capture work.
- Signals: mostly aligned. Derived-signal evaluation runs server-side over the same WebSocket via `subscribeSignals` / `evaluateSignalsOnce`, sharing the active filter set and replay cursor with Messages. The signal catalogue is the remaining client-derived piece.
- Live streaming: protocol-ready. The `transaction` server message and the per-session viewport cover live tail, in-place updates, and removals. The remaining work is the backend ingest stream that emits these events.
- Replayability: shares the protocol. `replayElapsedMs` already lives in the filter set, so the same WebSocket flow drives the replay cursor; an explicit replay metadata endpoint (`start`, `end`, `duration`) is still pending.

What is still missing for the target model:

- server-owned signal catalog endpoints (catalog still derived from the loaded message slice on the client)
- server-owned chart window endpoints with explicit range and downsampling controls (long signal series are currently sent in full)
- explicit replay metadata endpoint (`start`, `end`, `duration`) so the scrubber can show absolute timeline bounds
- backend ingest stream that drives `transaction` emissions on the existing WebSocket protocol
- durable server-side state for named analysis sessions when multi-user collaboration or resumable replay becomes important

## Local Development Topology

```mermaid
flowchart LR
  Browser[Browser on port 5173] --> Web[Vite React App]
  Web --> API[netalizer_server :9002]
  API --> DB[(PostgreSQL)]
  API --> MinIO[(MinIO)]
  API --> Builtins[data andf files]
```

Common local command:

```bash
make service-up s=netalizer
```

## Current Product Constraints And Known Behavior

### 1. Built-in protocols are read-only

Users can load built-in global protocols into the editor, but cannot modify them in place. To customize one, they must create a new user-managed global or platform protocol.

### 2. Users page is an aggregate view

There is no standalone first-class users catalog endpoint yet. The Users page is assembled from:

- team membership
- direct fleet grants
- direct vehicle grants

### 3. Cross-file ANDF references are limited

`yml_parser` resolves a file largely in isolation. Cross-file `extend:` or `decoding: <name>` references do not resolve across separate files.

Current mitigation:

- the backend skips broken protocol files during parser build rather than failing the entire capture upload

### 4. Current implementation differs from desired long-term protocol model

Repository notes indicate a target direction where protocols and revisions become more explicit domain objects. The current implemented model still uses:

- `platform`
- `platform version`
- `protocol_database`

as the persisted protocol scope model.

### 5. Signal capture pipeline is currently storage-first

Signal captures are classified and stored correctly, but the message decode path is intentionally skipped. The message-based analysis workspace therefore remains centered on message captures, while signal capture support is laying groundwork for broader signal-native processing.

This is related to the broader product direction for Signals: the backend already owns persisted storage and can evaluate derived signals over a persisted decoded capture, but it does not yet expose a complete backend-owned signal catalog, signal paging/windowing, or replay protocol.

## How The Product Works End To End

From a product perspective, Netalizer works as follows:

1. Administrators or engineers create organizational context using fleets, vehicles, platforms, and versions.
2. Protocol engineers supply decode logic through built-in ANDF, global protocols, or platform-specific protocol databases.
3. An operator uploads a capture and associates it with a vehicle.
4. The backend resolves the vehicle's decode context, stores the raw file, and either decodes it immediately or classifies it as signal-native data.
5. The user opens the capture in the analysis workspace.
6. The UI requests backend-owned pages or derived signal results instead of receiving the whole dataset.
7. The Messages view loads paged message data and associated metadata from the backend.
8. The Signals view can evaluate derived signals against a persisted capture on the backend, though full signal catalog/window ownership is not yet fully server-side.
9. Teams and direct grants determine who can see or manage those operational resources.

That combination makes Netalizer both:

- a protocol management product
- a capture analysis product

with the protocol library and the operational fleet model meeting at capture decode time.

## File Index For Further Reading

### Frontend

- `apps/web/netalizer/src/App.tsx`
- `apps/web/netalizer/src/pages/fleets-page.tsx`
- `apps/web/netalizer/src/pages/platforms-layout.tsx`
- `apps/web/netalizer/src/pages/platforms-page.tsx`
- `apps/web/netalizer/src/pages/protocol-editor-page.tsx`
- `apps/web/netalizer/src/features/analysis/components/analysis-workspace.tsx`
- `apps/web/netalizer/src/pages/settings-page.tsx`
- `apps/web/netalizer/src/pages/settings-users-page.tsx`
- `apps/web/netalizer/src/pages/settings-access-page.tsx`
- `apps/web/netalizer/src/features/analysis/lib/parser-client.ts`
- `apps/web/netalizer/src/features/analysis/types/analysis.ts`

### Backend

- `services/rust/netalizer-server/src/main.rs`
- `services/rust/netalizer-server/src/repository.rs`
- `services/rust/netalizer-server/src/storage.rs`
- `services/rust/netalizer-server/src/response.rs`
- `services/rust/netalizer-server/database/migrations/*`

### Parser and protocol crates

- `crates/binary_parser/*`
- `crates/message_parser/*`
- `crates/protocol_to_hook/*`
- `crates/yml_parser/*`
- `crates/dbc_parser/*`
- `crates/mf4_parser/*`
- `crates/pcap_parser/*`

### Built-in protocol assets

- `data/andf-files/frame.yml`
- `data/andf-files/can/*`
- `data/andf-files/ethernet/*`
