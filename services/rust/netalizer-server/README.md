# Netalizer Server

`netalizer_server` is the Rust HTTP API for Netalizer.

It turns packet captures into queryable decoded message data and provides a persisted capture workflow backed by PostgreSQL and S3-compatible object storage.

## Product Summary

The service is responsible for four core jobs:

1. Accept packet capture uploads.
2. Decode frames into protocol-aware messages using Netalizer's parsing engine.
3. Persist captures, metadata, and decoded sector indexes for large-capture browsing.
4. Enforce access control for user-owned captures and group sharing.

In practice, this gives the web client a persisted capture workflow for paging, searching, filtering, and sharing large files.

```mermaid
flowchart LR
  Upload[Capture Upload] --> Persisted[Persisted Capture]
  Persisted --> FirstPage[UploadCaptureResponseDto]
  Persisted --> Browse[Message Paging and Search]
  Persisted --> Share[Group Sharing]
```

## What The Service Does

### Persisted capture flow

The persisted API stores the raw upload, creates a database record, decodes the capture into cached sectors, and serves message pages from those cached results.

This is appropriate when:

- the capture is too large to load into one response
- the UI needs infinite scroll or jump-to-offset behavior
- the caller needs search and protocol filtering
- captures must be shared across users or groups

### Collaboration flow

The service supports:

- user-owned captures
- groups with roles: `owner`, `admin`, `member`
- capture grants with permissions: `read`, `write`, `admin`

That lets teams keep a capture in one place while controlling who can view or manage it.

## Architecture

The service combines four runtime layers:

1. HTTP API via `axum`
2. Decode engine via `message_parser` and `binary_parser`
3. Metadata persistence in PostgreSQL
4. Raw object and decoded sector storage in S3-compatible storage such as MinIO

High-level request flow for persisted uploads:

1. Authenticate caller.
2. Accept multipart capture file.
3. Store raw bytes in object storage.
4. Insert capture metadata into PostgreSQL.
5. Decode the capture into `ParsedMessageDto` values.
6. Split decoded messages into sectors/pages.
7. Persist sector metadata in PostgreSQL.
8. Persist sector JSON payloads in object storage.
9. Return the capture record so the client can open the analysis WebSocket.

```mermaid
sequenceDiagram
  participant Client
  participant API as netalizer_server
  participant Parser as message_parser / binary_parser
  participant DB as PostgreSQL
  participant S3 as MinIO / S3

  Client->>API: POST /captures (multipart file)
  API->>API: Authenticate caller
  API->>S3: Store raw capture
  API->>DB: Insert capture record
  API->>Parser: Decode PCAP frames
  Parser-->>API: Parsed messages
  API->>DB: Insert decoded sector metadata
  API->>S3: Store decoded sector JSON
  API-->>Client: Capture record
  Client->>API: WS /captures/:id/analysis/ws
  Client->>API: setFilters / setViewport
  API-->>Client: cachePurged + block
```

## Data Model

The service stores data in two places.

### PostgreSQL

PostgreSQL stores:

- users
- captures and ownership metadata
- group memberships
- capture-to-group grants
- decoded sector metadata used for filtering, search, and pagination

The database schema and migration workflow live under [services/rust/netalizer-server/database](services/rust/netalizer-server/database).

### Object storage

S3-compatible storage stores:

- raw uploaded capture files
- decoded sector JSON blobs

Current key layout:

- raw captures: `captures/{owner_subject}/{capture_id}/{file_name}`
- decoded sectors: `decoded/{capture_id}/sectors/{sector_index}.json`

```mermaid
flowchart TB
  subgraph PostgreSQL
    Users[users]
    Captures[captures]
    Memberships[group memberships]
    Grants[capture group grants]
    Sectors[decoded sector metadata]
  end

  subgraph ObjectStorage[MinIO / S3]
    Raw[raw capture objects]
    Decoded[decoded sector JSON]
  end

  Users --> Captures
  Users --> Memberships
  Memberships --> Grants
  Captures --> Grants
  Captures --> Sectors
  Captures --> Raw
  Sectors --> Decoded
```

## Decoding Model

The server uses Netalizer's existing protocol parsing stack rather than implementing protocol decoding itself.

Relevant crates:

- `message_parser` to load protocol definitions and parse buffers
- `binary_parser` for bit-level decoding and expression-driven hook execution
- `source` module to read packets from PCAP / PCAP-NG captures

Each decoded message returned by the API includes:

- message id and index
- timestamp
- inferred top-level protocol
- raw hex payload
- flattened signal map for filtering and expressions
- hierarchical signal tree for detail views

## API Surface

The OpenAPI document is served from `GET /openapi.json` and Scalar docs are available at `GET /docs`.

### Utility endpoints

- `GET /health`
  Returns a lightweight health payload.

- `POST /evaluate-expression`
  Evaluates an expression against caller-supplied flattened messages and returns matching ids.

### Persisted captures

- `POST /captures`
  Uploads and persists a capture, returning `UploadCaptureResponseDto` with the capture record. The browser then opens the analysis WebSocket to load rows.

- `GET /captures`
  Lists all captures visible to the current caller.

- `GET /captures/{capture_id}/parsed`
  Returns a full parsed capture for smaller persisted captures.

- `WS /captures/{capture_id}/analysis/ws`
  Primary analysis transport. Carries `setFilters`, `setViewport`, `subscribeSignals`, `unsubscribeSignals` from the client and `block`, `cachePurged`, `transaction`, `signalSeries`, `error` from the server. Implements ag-grid Server-Side / Viewport semantics: the client declares the visible row range; the server stores it on the per-connection session and replies with the matching rows. The `transaction` server message is the live-update channel (Wireshark-style live tail, in-place updates, removals). See [docs/analysis-websocket.md](../../../docs/analysis-websocket.md).

- `GET /captures/{capture_id}/messages`
  Legacy server-paged messages endpoint. Reuses the same page loader as the WebSocket. Kept in use for mock/in-memory flows. Supports:
  - `offset`
  - `limit`
  - `query`
  - `protocol`

### Groups and sharing

- `POST /groups`
  Creates a collaboration group.

- `GET /groups`
  Lists groups for the current caller.

- `POST /groups/{group_id}/members`
  Adds or updates a group member.

- `POST /captures/{capture_id}/shares/groups`
  Shares a capture with a group at a given permission level.

```mermaid
flowchart LR
    Web[Web Client] --> List[GET /captures]
    Web --> Upload[POST /captures]
    Web <-->|setFilters / setViewport / subscribeSignals<br/>block / cachePurged / transaction / signalSeries| WS[WS /captures/:id/analysis/ws]
    Web --> Messages[GET /captures/:id/messages<br/>legacy / mock fallback]
    Web --> Groups[GET /groups]
    Web --> Share[POST /captures/:id/shares/groups]
    Share --> Access[Group-based access to capture]
```

## Authentication

The service supports two authentication modes.

### Standard mode

Bearer tokens are validated against Keycloak/JWKS configuration.

Relevant settings:

- `KEYCLOAK_ISSUER_URL`
- `KEYCLOAK_JWKS_URL`
- `KEYCLOAK_AUDIENCE`

### Local development mode

For local development, the service can bypass normal bearer token validation when `NETALIZER_DEV_AUTH_SUBJECT` is set.

This is useful when running the stack locally without a complete Keycloak login flow.

## Local Development

### Start the service stack

From the repo root:

```bash
make service-up s=netalizer
```

This brings up:

- PostgreSQL
- MinIO
- `netalizer_server`
- the web app

The local service compose file is [services/rust/netalizer-server/infra/docker-compose-local.yml](services/rust/netalizer-server/infra/docker-compose-local.yml).

### Local ports

- API: `9002`
- MinIO API: `9000`
- MinIO console: `9001`
- Web app: `5173`
- PostgreSQL: `5432`

### Build and check

```bash
cargo build -p netalizer_server
cargo check -p netalizer_server
```

### Database migrations

```bash
make migration-add s=netalizer-server a=change_name
make migration-up s=netalizer-server
make migration-down s=netalizer-server
```

## Configuration

Important environment variables:

| Variable | Default | Purpose |
| --- | --- | --- |
| `NETALIZER_SERVER_BIND` | `0.0.0.0:9002` | HTTP bind address |
| `NETALIZER_PROTOCOL_ROOT` | derived from repo layout | Root directory for ANDF protocol files |
| `DATABASE_URL` | none | PostgreSQL connection string |
| `NETALIZER_DECODE_SECTOR_SIZE` | `250` | Number of messages to cache per decoded sector |
| `NETALIZER_DEV_AUTH_SUBJECT` | unset | Local auth bypass subject |
| `NETALIZER_S3_ENDPOINT` | `http://minio:9000` | S3-compatible endpoint |
| `NETALIZER_S3_REGION` | `us-east-1` | S3 region |
| `NETALIZER_S3_BUCKET` | `netalizer-captures` | Bucket used for raw captures and decoded sectors |
| `NETALIZER_S3_ACCESS_KEY` | `minioadmin` | S3 access key |
| `NETALIZER_S3_SECRET_KEY` | `minioadmin` | S3 secret key |
| `NETALIZER_S3_ALLOW_HTTP` | `true` | Allow non-TLS S3 access for local dev |
| `KEYCLOAK_ISSUER_URL` | `http://keycloak:8080/realms/netalizer` | Token issuer URL |
| `KEYCLOAK_JWKS_URL` | derived from issuer | JWKS discovery URL |
| `KEYCLOAK_AUDIENCE` | unset | Optional expected JWT audience |

## Response Shapes

The most important API response types are:

- `ParsedCaptureDto`
  Used for fully materialized capture responses.

- `UploadCaptureResponseDto`
  Used after persisted uploads. Contains:
  - `capture`
  - `firstPage`

- `ParsedCaptureMessagesPageDto`
  Used for large-capture paging. Contains:
  - overall message counts
  - matching counts
  - active filters
  - protocol summaries
  - `nextOffset`
  - current page of messages

- `GroupDto`
  Used for collaboration group reads.

- `CaptureGroupGrantDto`
  Used after capture-sharing operations.

## Operational Notes

### Search behavior

Capture browsing supports:

- free-text query search
- protocol filtering
- source / destination filtering
- expression filtering over flattened signals
- replay-elapsed cursor
- viewport-driven row windowing over the analysis WebSocket; the legacy REST endpoint also supports `offset`/`limit` paging for mock flows

Sector metadata is indexed in PostgreSQL to keep large-capture browsing responsive.

### Full capture guardrail

The `GET /captures/{capture_id}/parsed` endpoint intentionally refuses very large captures and directs callers to the analysis WebSocket (or the legacy paged endpoint) instead.

### Generated API client

The web client can regenerate TypeScript types from the live OpenAPI document:

```bash
cd apps/web/netalizer
npm run generate:api
```

If the local server on port `9002` is stale, point generation at a fresh instance instead.

## Intended Consumers

This service is primarily intended for:

- the Netalizer web frontend
- internal tooling that needs capture decoding or persisted capture browsing
- future automation that needs controlled access to decoded signal data

## Current Limitations

- large captures are browsed through cached sectors rather than a streaming decode API
- local development commonly relies on `NETALIZER_DEV_AUTH_SUBJECT` instead of a full identity flow
- the full parsed persisted-capture endpoint is deliberately capped for safety

## Where To Look Next

- API implementation: [services/rust/netalizer-server/src/main.rs](services/rust/netalizer-server/src/main.rs)
- DTOs and OpenAPI schemas: [services/rust/netalizer-server/src/response.rs](services/rust/netalizer-server/src/response.rs)
- configuration: [services/rust/netalizer-server/src/config.rs](services/rust/netalizer-server/src/config.rs)
- storage integration: [services/rust/netalizer-server/src/storage.rs](services/rust/netalizer-server/src/storage.rs)
- database docs: [services/rust/netalizer-server/database/README.md](services/rust/netalizer-server/database/README.md)
