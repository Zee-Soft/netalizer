# Netalizer — Rust Engine

Netalizer is a multi-protocol binary parsing framework with real-time network capture and WebSocket streaming. It parses raw binary data from CAN buses and Ethernet interfaces using declarative YAML protocol definitions and a hook-based expression engine backed by Lua.

---

## Architecture

```mermaid
graph TD
  subgraph Applications
    can_socket["can_socket<br/><i>CAN → WS</i>"]
    raw_socket["raw_socket<br/><i>ETH → WS</i>"]
    lua_example["lua_example<br/><i>mlua demo</i>"]
  end

  subgraph Protocol Loaders
    yml_parser
    dbc_parser
  end

  subgraph Standalone
    pcap_parser["pcap_parser<br/><i>PCAP / PCAP-NG</i>"]
    vsb_io["vsb_io<br/><i>VSB · C FFI</i>"]
    vsdb_parser["vsdb_parser<br/><i>VSDB XML</i>"]
  end

  raw_socket --> message_parser
  message_parser --> yml_parser
  message_parser --> dbc_parser
  yml_parser --> protocol_to_hook
  dbc_parser --> protocol_to_hook
  protocol_to_hook --> binary_parser["binary_parser<br/><i>Core bit-level engine · Lua</i>"]
  can_socket --> binary_parser
```

---

## Libraries

### binary_parser — Core Parsing Engine

The foundational crate. Parses arbitrary binary data at the bit level using a schema-driven approach with Lua expression evaluation.

| Concept | Description |
| ------- | ----------- |
| **Buffer** | Wraps a byte vector with bit-granular read access and endianness support. |
| **Hook** | A conditional entry point: an expression that, when true, triggers decoding at a given location in the parse tree. |
| **Parser** | Holds a collection of hooks and drives the decode loop over a buffer. |
| **Tag** | Globally deduplicated field name reference (thread-safe registry). |
| **Expression** | Lua-backed expression engine for conditional logic, field lengths, and state matching. |
| **Schema** | Describes the layout of a segment — field name, bit length, endianness, format, child fields, loops, and conditional visibility. |

Key types: `Parser`, `Buffer`, `Hook`, `Hooks`, `Tag`, `Expression`, `StaticSchema`, `VariableSchema`.

### protocol_to_hook — Schema Conversion

Converts high-level `Protocol` descriptions (from YAML or DBC) into the `Hook` objects consumed by `binary_parser`.

**Data model:**

- **Protocol** — top-level container holding a list of `HookLister` entries.
- **HookLister** — an expression + location + decoding schema.
- **DecodingSchema** — a union of `Variable` (leaf field) or `Field` (group, if/else, hook reference, switch).
- **Variable** — a single decoded value with name, bit length, endianness, format, and optional state enumeration.
- **Group** — an ordered list of child schemas with optional loop control (`While`, `DoWhile`, `For`, `Count`).
- **ExpressionValue** — a string expression, integer literal, or float literal.

### yml_parser — YAML Protocol Loader

Reads `.yml` protocol definition files (ANDF format) and produces a `Protocol`.

Pipeline: YAML text → serde deserialization → preprocessor → extend/inheritance resolution → `Protocol`.

### dbc_parser — CAN DBC Loader

Reads CAN `.dbc` database files (via the `can-dbc` crate) and produces a `Protocol`.

Extracts messages, signals (start bit, length, byte order, factor, offset, min/max, unit), value descriptions, and transmitters.

### message_parser — Unified Parse Interface

Orchestrates the full pipeline: file discovery → protocol loading → hook generation → binary parsing.

```rust
let mut mp = MessageParser::new()?;   // auto-loads from NETALIZER_FILE_ARCHIVE_LOCATION
mp.load_file(path)?;                  // or load individual .yml / .dbc files
let result = mp.parse_buffer(buffer); // parse raw bytes
```

Routes files by extension: `.yml` → `yml_parser`, `.dbc` → `dbc_parser`.

### pcap_parser — PCAP / PCAP-NG Reader

Parses packet capture files in both classic PCAP and PCAP-NG formats.

| Feature | Details |
| ------- | ------- |
| Format detection | Auto-detects PCAP vs PCAP-NG via magic bytes |
| Endianness | Handles both little-endian and big-endian captures |
| Timestamp precision | Microsecond and nanosecond resolution |
| PCAP-NG blocks | Section Header, Interface Description, Enhanced Packet, Simple Packet |
| Iterator API | `PcapReader` yields packets lazily without loading everything into memory |
| Link types | Ethernet, Raw, Linux SLL, IEEE 802.11, and many more |

```rust
let packets = pcap_parser::parse_file("capture.pcap")?;
for pkt in &packets {
    println!("{}: {} bytes ({:?})", pkt.timestamp_f64(), pkt.data.len(), pkt.link_type);
}
```

### vsb_io — VSB File I/O (C FFI)

Rust bindings around a C/C++ library (`ICS_VSBIO`) for reading and writing Intrepid VSB capture files. Built via CMake at compile time.

Provides: `ReadVSB`, `ReadNextMessage`, `WriteVSB`, `WriteMessage`, and the `IcsSpyMessageVSB` struct.

### vsdb_parser — VSDB XML Parser

Reads Intrepid `.vsdb` vehicle spy database files (XML format) to extract message and signal definitions.

---

## Applications

### raw_socket — Ethernet Capture & Parse Service

Real-time Ethernet packet capture with full protocol decoding and WebSocket output.

```mermaid
flowchart LR
  NIC["Ethernet NIC"] -- pcap --> FW["Frame wrapper<br/><i>timestamp, type, net</i>"]
  FW -- mpsc --> BP["binary_parser<br/><i>frame.yml + protocol hooks</i>"]
  BP -- broadcast --> WS["WebSocket clients"]
```

- Captures packets via `libpcap` in immediate mode.
- Wraps each frame with a header: version byte, 64-bit timestamp (seconds + nanoseconds), frame type (Ethernet = 2), network ID.
- Parses through the hook chain defined in `frame.yml` and the loaded protocol files.
- Streams decoded results to connected WebSocket clients on port **9090**.
- Optional CAN bus capture with the `can` feature flag.
- Cross-compiles for ARM (`arm-unknown-linux-gnueabihf`).

### can_socket — CAN Bus → WebSocket Bridge

Bridges SocketCAN interfaces directly to WebSocket clients without protocol decoding.

- Opens `can0` and `can1` via `socketcan-rs` (async/tokio).
- Supports both standard CAN and CAN FD frames (BRS, ESI flags).
- Broadcasts raw CAN frames to all connected WebSocket clients on port **9000**.
- Cross-compiles for ARM.

### lua_example — Lua Integration Demo

Minimal example demonstrating the `mlua` Lua 5.4 embedding used by `binary_parser` for expression evaluation.

---

## Protocol Definition Files (ANDF)

Protocol definitions live in `data/andf-files/` and use a YAML schema consumed by `yml_parser`. Shipped protocols:

| Layer | Protocols |
| ----- | --------- |
| **Frame** | `frame.yml` — top-level dispatcher (CAN / LIN / Ethernet / Unknown) |
| **Data Link** | `ethernet.yml`, `vlan.yml`, `double-vlan.yml` |
| **Network** | `ipv4.yml`, `ipv6.yml`, `arp.yml`, `icmp.yml`, `igmp.yml` |
| **Transport** | `tcp.yml`, `udp.yml` |
| **Application** | `someip.yml`, `someip-sd.yml`, `doip.yml`, `rtp.yml`, `rtcp.yml` |
| **Industrial** | `ethercat.yml`, `mrp.yml`, `msrp.yml`, `mvrp.yml`, `ptp.yml` |
| **Automotive** | CAN messages via `.dbc` files |

### Hook System

Each protocol file declares **hooks** — conditional entry points that bind an expression to a location in the parse tree:

```yaml
hooks:
  - expression: "eth.type == 0x0800"
    location: eth.payload
    decoding:
      name: IPv4
      fields:
        - name: Version
          length: 4
        # ...
```

When the parser encounters a `hook`-type field, it evaluates all registered hooks whose `location` matches. The first hook whose `expression` evaluates to true supplies the decoding schema for that payload.

---

## Building

```bash
# Build all Rust crates
cargo build --workspace

# Run tests
cargo test --workspace

# Use the repo Makefile shortcuts
make build
make test
make web-build

# Render the local compose stack
make service-config s=netalizer-server

# Start the local stack with the service-manager tool
make service-up s=netalizer-server

# Build a specific app for ARM
cargo build -p raw_socket --target arm-unknown-linux-gnueabihf

# Build raw_socket with CAN support
cargo build -p raw_socket --features can
```

### Environment Variables

| Variable | Default | Description |
| -------- | ------- | ----------- |
| `NETALIZER_FILE_ARCHIVE_LOCATION` | `./files` | Directory searched recursively for `.yml` and `.dbc` protocol files at startup. |
| `NETALIZER_PROTOCOL_ROOT` | `data/andf-files` | Protocol definition root used by the local server and Docker compose setup. |

---

## Database Layout

For service-owned databases, Netalizer uses the lowest-complexity mixed-language setup:

- shared migrations per service
- separate query/code layers per language

For the Rust API service this lives under [services/rust/netalizer-server/database](services/rust/netalizer-server/database):

- [services/rust/netalizer-server/database/migrations](services/rust/netalizer-server/database/migrations) for shared schema changes
- [services/rust/netalizer-server/database/go/queries](services/rust/netalizer-server/database/go/queries) for any future Go query definitions
- [services/rust/netalizer-server/database/rust/queries](services/rust/netalizer-server/database/rust/queries) for Rust-owned query definitions

Recommended rule:

- migrations define the schema for both languages
- Go and Rust keep separate generated/query layers
- do not try to share generated DB client code across languages

Local migration commands:

```bash
make migration-add s=netalizer-server a=initial_schema
make migration-up s=netalizer-server
make migration-down s=netalizer-server
```

---

## Dependency Graph

```mermaid
graph BT
  binary_parser["binary_parser<br/><i>mlua</i>"]
  protocol_to_hook["protocol_to_hook<br/><i>serde, serde_yaml, regex</i>"]
  yml_parser["yml_parser<br/><i>yaml-rust</i>"]
  dbc_parser["dbc_parser<br/><i>can-dbc</i>"]
  message_parser["message_parser<br/><i>unified entry point</i>"]
  raw_socket["raw_socket<br/><i>pcap, tokio, tungstenite, socketcan</i>"]
  can_socket["can_socket<br/><i>tokio, tungstenite, socketcan</i>"]
  pcap_parser["pcap_parser<br/><i>thiserror, anyhow, log</i>"]
  vsb_io["vsb_io<br/><i>libc, cmake</i>"]
  vsdb_parser["vsdb_parser<br/><i>xml-rs, regex</i>"]

  protocol_to_hook --> binary_parser
  yml_parser --> protocol_to_hook
  dbc_parser --> protocol_to_hook
  message_parser --> yml_parser
  message_parser --> dbc_parser
  raw_socket --> binary_parser
  can_socket --> binary_parser
```
