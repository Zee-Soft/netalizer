# Netalizer — Product Documentation

## Overview

**Netalizer** is a real-time network protocol dissector and parser framework built in Rust. It captures, parses, and decodes network traffic from multiple sources — Ethernet and CAN bus — using declarative YAML-based protocol definitions. Parsed data is streamed to connected clients over WebSocket for visualization and analysis.

## Purpose

Netalizer replaces proprietary protocol analysis tools with an open, declarative, and extensible framework. Engineers can define protocol structures in YAML (ANDF files) and immediately parse live or recorded network traffic without writing code.

## System Architecture

```mermaid
flowchart TB
    subgraph Capture["Capture Layer"]
        PCAP[Ethernet<br>pcap library]
        SOCKETCAN[CAN Bus<br>SocketCAN]
    end

    subgraph Processing["Processing Layer"]
        MP[MessageParser]
        BP[BinaryParser]
        HOOKS[Hook Engine]
        EXPR[Expression Engine]
    end

    subgraph Definitions["Protocol Definitions"]
        FRAME[frame.yml]
        ETH_DEF[ethernet/*.yml]
        CAN_DEF[can/*.yml]
        DBC[*.dbc files]
    end

    subgraph Output["Output Layer"]
        WS[WebSocket Server]
        CLIENT[Connected Clients]
    end

    PCAP --> MP
    SOCKETCAN --> MP
    Definitions --> MP
    MP --> BP
    BP --> HOOKS
    HOOKS --> EXPR
    EXPR --> WS
    WS --> CLIENT
```

## Core Data Flow

```mermaid
sequenceDiagram
    participant NIC as Network Interface
    participant Socket as Socket Layer
    participant MP as MessageParser
    participant YML as YML Parser
    participant P2H as Protocol-to-Hook
    participant BP as BinaryParser
    participant WS as WebSocket

    Note over YML, P2H: Startup: Load Definitions
    YML->>P2H: Protocol structs from YAML
    P2H->>BP: Register parsing hooks

    Note over NIC, WS: Runtime: Parse Traffic
    NIC->>Socket: Raw packet
    Socket->>MP: Byte vector + metadata
    MP->>BP: Buffer (framed packet)
    BP->>BP: Match hooks by expression
    BP->>BP: Extract fields per schema
    BP->>WS: Parsed VariableInstances
    WS->>WS: Broadcast to clients
```

## Project Structure

```mermaid
flowchart TD
    subgraph Apps["Applications"]
        RS[raw_socket<br>Ethernet + CAN capture<br>Port 9090]
        CS[can_socket<br>CAN-only capture<br>Port 9000]
        LUA[lua_example<br>Scripting PoC]
    end

    subgraph Libs["Libraries"]
        MSG[message_parser<br>Orchestrator]
        YML[yml_parser<br>YAML → Protocol]
        DBC_P[dbc_parser<br>DBC → Protocol]
        P2H[protocol_to_hook<br>Protocol → Hook]
        BIN[binary_parser<br>Core engine]
        VSB[vsb_io<br>VSB file I/O]
        VSDB[vsdb_parser<br>VSDB XML parser]
    end

    subgraph Data["ANDF Files"]
        FRAME[frame.yml]
        ETH[ethernet/]
        CAN[can/]
    end

    RS --> MSG
    CS --> MSG
    MSG --> YML
    MSG --> DBC_P
    YML --> P2H
    DBC_P --> P2H
    P2H --> BIN
    MSG --> Data
```

## Libraries

### binary_parser — Core Parsing Engine

The foundational library that converts raw bytes into structured data using hooks, schemas, and expressions.

| Component | Purpose |
|-----------|---------|
| `Buffer` | Wraps byte arrays with bit-level extraction (big/little endian) |
| `Parser` | Applies hooks to buffers, produces `VariableInstance` results |
| `Expression` | RPN evaluator for conditionals and dynamic field lengths |
| `Hook` | Parsing rule: location + expression + schema |
| `Schema` | Field layout definitions (static and variable-length) |

```mermaid
flowchart LR
    RAW[Raw Bytes] --> BUF[Buffer]
    BUF --> PARSER[Parser]
    PARSER --> HOOK{Hook Match?}
    HOOK -->|Expression = true| SCHEMA[Apply Schema]
    HOOK -->|Expression = false| NEXT[Next Hook]
    SCHEMA --> VAR[VariableInstances]
    NEXT --> HOOK
```

### yml_parser — YAML Protocol Definitions

Transforms declarative YAML files into internal `Protocol` structures.

**Features:**

- Template inheritance and parameter substitution
- Version validation
- Hook expression parsing
- Supports `message` and `template` document types

### protocol_to_hook — Protocol Compiler

Bridges protocol definitions and the binary parser engine.

```mermaid
flowchart LR
    PROTO[Protocol struct] --> STATE[Extract States]
    PROTO --> SCHEMA[Generate Schemas]
    STATE --> HOOK[Build Hooks]
    SCHEMA --> HOOK
    HOOK --> BP[Register in Parser]
```

### dbc_parser — CAN Database Parser

Parses industry-standard Vector DBC files for CAN signal definitions.

- Extracts messages, signals, byte order, scaling factors
- Maps CAN arbitration IDs to conditional hook expressions
- Produces `DecodingSchema::Variable` for each signal

### message_parser — High-Level Orchestrator

Coordinates file loading and message parsing across all protocol formats.

- Auto-loads all ANDF files from `NETALIZER_FILE_ARCHIVE_LOCATION`
- Routes `.yml` files to `yml_parser`, `.dbc` files to `dbc_parser`
- Single entry point: `MessageParser::parse_buffer()`

### vsb_io — Vehicle Spy Binary I/O

FFI bindings to C++ VSB library for reading/writing vehicle data logs.

### vsdb_parser — Vehicle Spy Database Parser

Parses VSDB XML files containing CAN/LIN signal definitions.

## Applications

### raw_socket — Primary Capture Application

Real-time multi-protocol packet capture and dissection.

| Setting | Value |
|---------|-------|
| Default Port | 9090 |
| Bind Address | 0.0.0.0 |
| Transport | WebSocket |
| Capture | pcap (Ethernet) + SocketCAN (optional) |

```mermaid
flowchart LR
    ETH[Ethernet NIC] -->|pcap| CAPTURE[Capture Thread]
    CAN[CAN Interface] -->|socketcan| CAPTURE
    CAPTURE -->|tokio channel| PROC[Process Message]
    PROC -->|parse_buffer| PARSER[Parser]
    PARSER --> WS[WebSocket Broadcast]
    WS --> C1[Client 1]
    WS --> C2[Client 2]
    WS --> CN[Client N]
```

**Packet Format:**

```
[version: 1B] [timestamp: 8B] [type: 1B] [network_id: 1B] [payload: NB]
  type: 0=CAN, 1=LIN, 2=Ethernet, 255=Unknown
```

### can_socket — CAN Bus Bridge

Dedicated CAN bus capture and streaming application.

| Setting | Value |
|---------|-------|
| Default Port | 9000 |
| Interfaces | can0, can1 |
| Transport | WebSocket |

Listens on Linux SocketCAN interfaces and broadcasts CAN/CAN-FD frames to WebSocket clients with timestamps and metadata.

### lua_example — Scripting Proof of Concept

Demonstrates Lua 5.4 scripting integration via the `mlua` crate. Not yet integrated into the main applications.

## ANDF Protocol Definition Format

Protocols are defined in YAML using the **Aria Network Definition Format (ANDF)**:

```mermaid
flowchart TD
    FRAME["frame.yml<br>Root: version, timestamp, type, payload"] --> ETH_HOOK{"type == 2?"}
    FRAME --> CAN_HOOK{"type == 0?"}

    ETH_HOOK -->|Yes| ETHERNET["ethernet.yml<br>MAC src/dst, EtherType, payload"]
    ETHERNET --> IPV4_HOOK{"EtherType == 0x0800?"}
    IPV4_HOOK -->|Yes| IPV4["ipv4.yml<br>IP header fields"]
    IPV4 --> TCP_HOOK{"protocol == 6?"}
    IPV4 --> UDP_HOOK{"protocol == 17?"}
    TCP_HOOK -->|Yes| TCP["tcp.yml"]
    UDP_HOOK -->|Yes| UDP["udp.yml"]

    CAN_HOOK -->|Yes| CAN["can.yml<br>ArbID, flags, data"]
    CAN --> DBC{"DBC hooks<br>by ArbID"}
```

### Supported Protocols

| Category | Protocols |
|----------|-----------|
| **Layer 2** | Ethernet, VLAN, Double-VLAN, EtherCAT, MRP, MSRP, MVRP |
| **Layer 3** | IPv4, IPv6, ARP, ICMP, IGMP |
| **Layer 4** | TCP, UDP |
| **Application** | SOME/IP, SOME/IP-SD, DoIP, RTP, RTCP, PTP |
| **Automotive** | CAN 2.0, CAN-FD, LIN (via DBC) |

## Technology Stack

| Layer | Technology |
|-------|-----------|
| Language | Rust (2021 edition) |
| Async Runtime | Tokio (multi-threaded) |
| Packet Capture | pcap, SocketCAN |
| Transport | tokio-tungstenite (WebSocket) |
| Serialization | serde, yaml-rust, bincode |
| CAN Database | can-dbc |
| Scripting | mlua (Lua 5.4) |
| Build | Cargo workspace |

## Environment Variables

| Variable | Purpose | Default |
|----------|---------|---------|
| `NETALIZER_FILE_ARCHIVE_LOCATION` | Path to ANDF protocol definition files | — |
