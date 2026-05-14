# ANDF — Application Network Definition Format

ANDF is a YAML-based protocol definition language for describing the binary layout of network packets. Each `.yml` file defines one protocol layer (e.g. Ethernet, IPv4, UDP) and hooks into other layers via expression matching, forming a chain that decodes packets from the wire format into structured fields.

**All lengths, positions, and offsets are in bits** (not bytes). To convert from bytes, multiply by 8.

## Directory Structure

```text
data/andf-files/
├── frame.yml              # Root: wraps raw frames with version/timestamp/type
├── can/
│   └── can.yml            # CAN bus frame format
└── ethernet/
    ├── ethernet.yml        # Ethernet II (includes MACAddress, EtherType)
    ├── arp.yml             # Address Resolution Protocol
    ├── dhcp.yml            # Dynamic Host Configuration Protocol
    ├── doip.yml            # Diagnostics over IP
    ├── double-vlan.yml     # Q-in-Q (double 802.1Q tagging)
    ├── ethercat.yml        # EtherCAT industrial protocol
    ├── icmp.yml            # Internet Control Message Protocol
    ├── igmp.yml            # Internet Group Management Protocol
    ├── ipv4.yml            # Internet Protocol v4
    ├── ipv6.yml            # Internet Protocol v6
    ├── mrp.yml             # Multiple Registration Protocol (base template)
    ├── msrp.yml            # Multiple Stream Registration Protocol
    ├── mvrp.yml            # Multiple VLAN Registration Protocol
    ├── ptp.yml             # Precision Time Protocol (IEEE 1588)
    ├── rtcp.yml            # RTP Control Protocol
    ├── rtp.yml             # Real-time Transport Protocol
    ├── someip.yml          # SOME/IP (automotive)
    ├── someip-sd.yml       # SOME/IP Service Discovery
    ├── tcp.yml             # Transmission Control Protocol
    ├── udp.yml             # User Datagram Protocol
    └── vlan.yml            # 802.1Q VLAN tagging
```

## Protocol Chain

Protocols form a decoding chain via hooks. Each layer declares where it attaches and what condition must be true:

```text
frame.yml
├── expression: "1" @ parser.main (always)
│
├── can.yml
│   └── expression: frame.type == 0 @ frame.payload
│
└── ethernet.yml
    └── expression: frame.type == 2 @ frame.payload
        │
        ├── arp.yml        ── eth.type == 0x0806 @ eth.payload
        ├── ipv4.yml       ── eth.type == 0x0800 @ eth.payload
        │   ├── icmp.yml   ── ip.proto == 1      @ ip.payload
        │   ├── igmp.yml   ── ip.proto == 2      @ ip.payload
        │   ├── tcp.yml    ── ip.proto == 6      @ ip.payload
        │   │   └── someip.yml ── tcp.port match  @ tcp.payload
        │   └── udp.yml    ── ip.proto == 17     @ ip.payload
        │       ├── dhcp.yml   ── port 67/68     @ udp.payload
        │       ├── someip.yml ── port match     @ udp.payload
        │       └── rtp.yml   ── port match      @ udp.payload
        ├── ipv6.yml       ── eth.type == 0x86DD @ eth.payload
        ├── vlan.yml       ── eth.type == 0x8100 @ eth.payload
        ├── ptp.yml        ── eth.type == 0x88F7 @ eth.payload
        ├── ethercat.yml   ── eth.type == 0x88A4 @ eth.payload
        └── mrp.yml        ── eth.type == 0x88E3 @ eth.payload
```

---

## File Format Reference

Every ANDF file has one of two top-level structures:

### Standard Protocol File

```yaml
version: 1.0.0

defaults:                      # Optional: default properties for all fields
  fields:
    format: decimal
  variable:
    endian: little

hooks:
  - expression: <condition>    # When to apply this protocol
    location: <tag>            # Which hook point to attach to
    decoding: <inline | ref>   # The decoding to apply (inline or reference)

decodings:                     # Optional: named/reusable type definitions
  TypeName:
    type: group
    tag: <tag>
    hidden: true               # Optional: when true on a decoding root referenced
                               # by a hook, messages produced by that hook are
                               # filtered from the messages list, signals catalog,
                               # and protocol histogram. Defaults to false.
    ...

variables:                     # Optional: same as decodings (alias)
  TypeName:
    ...
```

### Template File

Used by the MRP protocol family. See [Template System](#template-system).

```yaml
version: 1.0.0
type: template
parameters:
  - PARAM_NAME_1
  - PARAM_NAME_2

decodings:
  SomeType:
    fields:
      - name: Field
        states: ${{PARAM_NAME_1}}
```

### Top-Level Sections

| Section | Description |
| ------- | ----------- |
| `version` | Always `1.0.0`. |
| `defaults` | Optional. Sets default property values for all fields in this file. |
| `hooks` | Array of hook registrations that attach this protocol to parent protocols. |
| `decodings` | Named type definitions referenced by hooks or `extend`. |
| `variables` | Alias for `decodings`. Identical behavior (used in tcp.yml). |
| `type: template` | Marks file as a parameterized template (see [Template System](#template-system)). |
| `parameters` | Template parameter names (only with `type: template`). |

---

## Defaults

The `defaults` section applies default property values to all fields in the file. Two sub-keys are supported:

```yaml
defaults:
  fields:
    format: decimal          # All fields default to decimal format
  variable:
    endian: little           # All fields default to little-endian
```

| Sub-key | Applies to | Common properties |
| ------- | ---------- | ----------------- |
| `fields` | All field definitions | `format` |
| `variable` | All variable definitions | `endian` |

Fields can still override defaults individually. If no `defaults` section is present, the global defaults are: `format: decimal`, `endian: big`.

---

## Hooks

A hook registers a protocol decoder at a specific location. When the parser reaches a `type: hook` field, it evaluates all registered hooks for that location and applies the first match.

```yaml
hooks:
  - expression: eth.type == 0x0800
    location: eth.payload
    decoding: Decoding
```

| Property | Type | Description |
| -------- | ---- | ----------- |
| `expression` | expr | Boolean expression evaluated at parse time. `"1"` = always true. |
| `location` | string | The tag path of the hook field to attach to (e.g. `eth.payload`). |
| `decoding` | string \| object | Either a string reference to a named decoding in `decodings`, or an inline decoding object. |

### Hook `decoding` — Reference vs Inline

**Reference form** — a string that names a decoding defined in the `decodings` section:

```yaml
hooks:
  - expression: eth.type == 0x0800
    location: eth.payload
    decoding: Decoding          # References decodings.Decoding

decodings:
  Decoding:
    tag: ipv4
    fields: [...]
```

**Inline form** — the decoding object is written directly in the hook, no separate decodings section needed:

```yaml
hooks:
  - expression: ip.proto == 0x01
    location: ip.payload
    decoding:
      name: ICMP
      long_name: Internet Control Message Protocol
      fields:
        - name: Type
          length: 8
```

Use inline for simple, single-use protocols. Use reference when the decoding is shared across multiple hooks or referenced by `extend`.

### Multiple Hooks

A protocol can register multiple hooks for different transport layers:

```yaml
hooks:
  - expression: udp.port >= 30490 && udp.port <= 30491
    location: udp.payload
    decoding: Decoding
  - expression: tcp.port >= 30490 && tcp.port <= 30491
    location: tcp.payload
    decoding: Decoding
```

---

## Decodings

Named type definitions that can be referenced by hooks or by `extend`. This avoids duplication and keeps protocol files modular.

```yaml
decodings:
  MACAddress:
    length: 48
    type: group
    fields:
      - name: MAC Address
        length: 48
        format: mac_address
      - name: LG
        start: 6
        length: 1

  EtherType:
    tag: rawtype
    aliases:
      - eth.type
    length: 16
    format: hex
```

A decoding can have the same properties as a field (name, tag, aliases, length, type, fields, etc.). The decoding name (the YAML key) is used when referencing it via `extend` or hook `decoding`.

---

## Field Properties — Complete Reference

Every item in a `fields` array is a field definition. Fields are read sequentially and advance the bit position by their length (unless they use an explicit `start`).

### Identity

| Property | Type | Required | Description |
| -------- | ---- | -------- | ----------- |
| `name` | string | Yes* | Display name. Also used to derive `tag` if not specified. |
| `long_name` | string | No | Full descriptive name for detailed views. |
| `short_name` | string | No | Abbreviated name for compact views. |
| `tag` | string | No | Programmatic identifier. Defaults to lowercase `name` with spaces replaced by underscores. |
| `aliases` | string[] | No | Alternative absolute tag paths for cross-protocol references. |
| `description` | string | No | Free-text description (used on states, rarely on fields). |
| `summary` | bool | No | Include this field in summary/overview output. |

\* Either `name` or `extend` (or `type: switch`/`type: else_if`) is needed.

### Tag Derivation Rules

The `tag` is the programmatic identifier used in expressions to reference a field's value. If not explicitly set, it is derived from `name`:

1. Convert to lowercase
2. Replace spaces with underscores
3. Can also be manually abbreviated

Examples:

| `name` | Explicit `tag` | Derived tag (if no explicit tag) |
| ------ | -------------- | -------------------------------- |
| `Version` | — | `version` |
| `Header length` | `hdr_len` | `header_length` |
| `Fragment offset` | `frag_offset` | `fragment_offset` |
| `Don't fragment` | `df` | `don't_fragment` |
| `Protocol` | `proto` | `protocol` |
| `MAC Address` | — | `mac_address` |

**Best practice**: Always set `tag` explicitly when you want a short or non-obvious name. Auto-derived tags are fine for simple single-word names.

### Tag Path Construction

Tags form dot-separated paths based on nesting. The root tag comes from the hook's decoding:

```text
decoding.tag = "ipv4"
  └─ field tag = "flags"  (type: group)
       └─ field tag = "df"
```

Full path: `ipv4.flags.df`

Aliases provide shortcuts: a field with `aliases: [ip.proto]` can be referenced as `ip.proto` anywhere in expressions, even from other protocol files.

### Size & Position

| Property | Type | Description |
| -------- | ---- | ----------- |
| `length` | int \| expr | Size in **bits**. Can be a constant or expression (e.g. `^.data_length * 8`). |
| `start` | int \| expr | Bit offset within the current buffer. Creates an **overlay** field that does not advance the buffer position. Can be negative. |
| `end` | int | End bit offset. Used with `start` to define a range. `length` can be omitted if `start` and `end` are both present. |
| `enable` | expr | Conditional — field is only parsed when expression is truthy. Supports complex boolean expressions. |

#### Negative `start` Values

A negative `start` offsets backwards from the current buffer position. Used to read a discriminator field *before* the main decoding begins:

```yaml
# From ptp.yml — read version field 16 bits BEFORE current position
- tag: version
  length: 4
  start: -16
```

This is useful when a field earlier in the parent protocol determines which variant to decode, and you need to "peek back" at it.

#### `start` + `end` Ranges

When both `start` and `end` are specified, they define a bit range. `length` is optional (inferred as `end - start + 1`):

```yaml
- start: 4
  end: 7
  length: 4      # Optional: 7 - 4 + 1 = 4
```

This is also used in state ranges to define value ranges (see [States](#states-enumerations)).

### Display

| Property | Type | Description |
| -------- | ---- | ----------- |
| `format` | string | Display format (see table below). |
| `endian` | string | `big` (default) or `little`. Byte order for multi-byte fields. |
| `states` | array | Enumerated value→name mappings (see [States](#states-enumerations)). |
| `mask_type` | string | `all` — indicates all child fields are bitmask flags (used on groups). |

#### Format Values

| Value | Description | Example |
| ----- | ----------- | ------- |
| `decimal` | Decimal integer display (default) | `42` |
| `hex` | Hexadecimal display | `0x2A` |
| `hex_decimal` | Both hex and decimal | `0x2A (42)` |
| `mac_address` | MAC address colon notation | `00:1A:2B:3C:4D:5E` |
| `ipv4_address` | IPv4 dotted-quad notation | `192.168.1.1` |
| `ipv6_address` | IPv6 colon-hex notation | `2001:0db8::1` |
| `tf` | True/False boolean display | `True` / `False` |
| `unix_timestamp` | Seconds since 1970-01-01 UTC | `2024-03-23 12:34:56` |
| `unix_timestamp_ms` | Milliseconds since 1970-01-01 UTC | `2024-03-23 12:34:56.789` |
| `unix_timestamp_us` | Microseconds since 1970-01-01 UTC | `2024-03-23 12:34:56.789012` |
| `unix_timestamp_ns` | Nanoseconds since 1970-01-01 UTC | `2024-03-23 12:34:56.789012345` |
| `ntp_timestamp` | Seconds since 1900-01-01 (NTP epoch) | `2024-03-23 12:34:56` |

### Structure

| Property | Type | Description |
| -------- | ---- | ----------- |
| `type` | string | Field type: `group`, `hook`, `switch`, `else_if` (see [Field Types](#field-types)). |
| `fields` | array | Child fields (for `group`, `switch`, `else_if`). |
| `extend` | string | Reference a named decoding to inline its definition. |
| `perameters` | string[] | List of field references passed to hook matching context. Only valid on `type: hook` fields. |
| `do_while` | expr | Shorthand for `recursion: { type: do_while, expression: <expr> }`. |
| `recursion` | object | Loop configuration (see [Recursion](#recursion-loops)). |

---

## Expressions

Expressions are used in `expression`, `length`, `start`, `enable`, `recursion.expression`, `switch`, and other properties. They support:

### Literals

```yaml
42              # Decimal integer
3.14            # Float
0x0800          # Hex (2048)
0b1010          # Binary (10)
0o17            # Octal (15)
"1"             # String literal (also valid as truthy)
```

### Operators

| Category | Operators |
| -------- | --------- |
| Comparison | `==` `!=` `>` `>=` `<` `<=` |
| Logical | `&&` `\|\|` `!` |
| Arithmetic | `+` `-` `*` `/` `**` |
| Bitwise | `&` `\|` `^` `<<` `>>` |
| Functions | `min(a, b)` `max(a, b)` |

### Field References

```yaml
eth.type                      # Absolute path to a field's value
^.hdr_len                     # Relative: sibling field in the same group
frame.payload:length           # Access a field's length (not value)
frame.payload:start            # Access a field's start position
frame.payload:end              # Access a field's end position
.fieldname                     # Dot prefix: field in the current decoding scope
```

The `:value` suffix is default and can be omitted. Available suffixes: `:value`, `:length`, `:start`, `:end`.

### Caret Notation

The `^.` prefix references sibling fields within the same group, walking up one level per `^.`:

```yaml
^.data_length            # Sibling field "data_length"
^.^.parent_field         # One level up, then a field
```

### State Tag References (`#`)

The `#` prefix references a state's tag value rather than a field. This lets you use named constants from `states` instead of magic numbers:

```yaml
# Instead of:
enable: ^.cmd == 1

# Use the state tag:
enable: ^.cmd == #Ethercat_CMD_APRD
```

The state tag is defined in the `states` array of the referenced field:

```yaml
- name: CMD
  tag: cmd
  length: 8
  states:
    - name: APRD
      tag: Ethercat_CMD_APRD     # <-- referenced as #Ethercat_CMD_APRD
      value: 1
    - name: APWR
      tag: Ethercat_CMD_APWR
      value: 2
```

State tag references are resolved to their numeric `value` at parse time.

---

## Field Types

### Simple Field

Reads a fixed number of bits from the buffer:

```yaml
- name: Version
  length: 8
  format: decimal
```

### Group

A named container with child fields. Groups do not consume additional bits beyond their children:

```yaml
- name: Flags
  type: group
  fields:
    - name: Don't fragment
      tag: df
      length: 1
    - name: More fragments
      tag: mf
      length: 1
```

If a group has `type: group` omitted but has `fields`, it is implicitly a group. However, **always include `type: group` explicitly** — the parser's deserialization requires it to distinguish groups from simple fields.

### Hook

A protocol extension point. The parser checks registered hooks when it reaches this field:

```yaml
- name: Payload
  tag: payload
  length: "frame.payload:length - 152"
  type: hook
  perameters:
    - ^.type
```

#### `perameters`

The `perameters` property (note: historical spelling) lists field references whose values are passed to the hook matching context. These values become available to the hook's `expression` for matching. Typically used to pass a protocol type/ID field to child protocols.

### Switch (Conditional Field Selection)

Selects one of multiple child fields based on a discriminator value. Only the matching case is parsed:

```yaml
- name: payload
  type: switch
  switch: ^.Type            # Expression to evaluate
  fields:
    - case: "0x11"          # Match against hex value
      name: Message Query
      extend: MessageQuery
    - case: "0x22"
      name: Report Query
      extend: ReportMessage
    - case: "0x16"
      name: Request Query
      extend: Request
```

| Property | Type | Description |
| -------- | ---- | ----------- |
| `type` | `"switch"` | Marks this as a switch field. |
| `switch` | expr | Expression whose result is compared against each `case`. |
| `fields` | array | Child fields, each with a `case` property. |
| `fields[].case` | string | Value to match against (supports hex literals like `"0x11"`). |

Only the first matching case is parsed. If no case matches, the switch is skipped.

### Else-If (Conditional Chain)

Evaluates child fields as a chain of conditions — the first child whose `enable` evaluates to truthy is parsed, the rest are skipped:

```yaml
- type: else_if
  fields:
    - name: PTPv2
      tag: v2
      enable: ptp.version == 2
      extend: PTPv2
    - name: PTPv1
      tag: v1
      enable: ptp.version == 1
      extend: PTPv1
```

| Property | Type | Description |
| -------- | ---- | ----------- |
| `type` | `"else_if"` | Marks this as a conditional chain. |
| `start` | int \| expr | Optional bit offset (can be negative). |
| `fields` | array | Children evaluated in order; first truthy `enable` wins. |

This is different from regular `enable` — with `else_if`, fields are mutually exclusive (only one is parsed). With regular `enable`, each field is independently evaluated.

### Overlay Field

A field with an explicit `start` overlays existing data without advancing the buffer. Used for bit-level sub-fields within a larger field:

```yaml
- name: MAC Address
  length: 48
  format: mac_address
- name: LG                # Overlays bit 6 of the MAC address
  start: 6
  length: 1
- name: IG                # Overlays bit 7
  start: 7
  length: 1
```

### Conditional Field

A field that only appears when a condition is met:

```yaml
- name: Options
  enable: ^.hdr_len > 5
  length: (^.hdr_len * 4 - 20) * 8
```

### `mask_type` on Groups

When a group has `mask_type: all`, it indicates all children are single-bit flags overlaying the same field. The parser treats the group as a bitmask display:

```yaml
variables:
  Flags:
    mask_type: all
    length: 12
    fields:
      - long_name: Reserved
        tag: res
        length: 3
      - long_name: Nonce
        tag: ns
        length: 1
      - long_name: Congestion Window Reduced
        tag: cwr
        length: 1
```

---

## States (Enumerations)

Fields can define named values for human-readable display:

```yaml
- name: Protocol
  length: 8
  states:
    - value: 1
      name: ICMP
    - value: 6
      name: TCP
    - value: 17
      name: UDP
```

### State Properties

| Property | Type | Description |
| -------- | ---- | ----------- |
| `value` | int | Exact numeric value to match. |
| `name` | string | Display name for this state. |
| `tag` | string | Optional. Programmatic tag for `#` references in expressions. |
| `description` | string | Optional. Longer description of this state value. |
| `start` | int | Range start (inclusive). Used instead of `value` for ranges. |
| `end` | int | Range end (inclusive). Used with `start` for ranges. |

### State Ranges

```yaml
states:
  - start: 0
    end: 1500
    name: IEEE 802.3 Length
  - value: 2048
    name: IPv4
```

### State Tags for Expression References

States can have a `tag` that enables `#` references in expressions:

```yaml
- name: Message Type
  tag: messagetype
  length: 4
  states:
    - name: Sync
      tag: Message_Type_Sync
      value: 0
    - name: Follow_Up
      tag: Message_Type_Follow_Up
      value: 8

# Then in enable expressions:
- name: Sync Body
  enable: "ptp.v2.messagetype == #Message_Type_Sync"
```

---

## Extend (Type Reuse)

The `extend` property inlines a named decoding from the `decodings` (or `variables`) section, allowing type reuse across fields and files:

```yaml
# Definition
decodings:
  IPV4Address:
    type: group
    fields:
      - name: ipv4 address
        length: 32

# Usage
- name: Source IP
  tag: src
  extend: IPV4Address
  summary: true
```

When `extend` is used, the field inherits all properties from the referenced decoding. Local properties (like `name`, `tag`, `summary`) override the inherited ones.

### Cross-File Extend

Types defined in `decodings` of one protocol file can be referenced by `extend` in another file. For example, `arp.yml` extends `MACAddress` (defined in `ethernet.yml`) and `IPV4Address` (defined in `ipv4.yml`).

All protocol files are loaded into a shared type namespace. If two files define a decoding with the same name, the last-loaded one wins. There is no explicit import mechanism — types are globally available once their file is loaded.

### Aliases on Decodings

Decodings themselves can have aliases, providing alternative paths:

```yaml
decodings:
  EtherType:
    tag: rawtype
    aliases:
      - eth.type        # Can reference this decoding's value as eth.type
    length: 16
    format: hex
```

---

## Aliases

Aliases provide alternative absolute tag paths for fields. They are essential for cross-protocol references:

```yaml
- name: Protocol
  tag: proto
  aliases:
    - ip.proto          # Other protocols can reference this as ip.proto
  length: 8
```

### How Aliases Work

1. The field's primary path is constructed from nesting: `ipv4.proto`
2. The alias `ip.proto` is an alternative path registered globally
3. Any expression in any protocol file can use either path
4. Hook `location` values also use these aliased paths (e.g. `location: eth.payload`)

### Aliases on Hook Fields

Hook fields (type: hook) can have aliases so child protocols can attach using either the primary tag or an alias:

```yaml
- name: Payload
  tag: rawpayload
  aliases:
    - eth.payload       # Hooks use location: eth.payload
  type: hook
```

---

## Recursion (Loops)

Groups can repeat using the `recursion` property or the `do_while` shorthand:

### Full Syntax

```yaml
- name: Attributes
  type: group
  recursion:
    type: while
    expression: .attributetype != 0
  fields:
    - name: Attribute Type
      tag: attributetype
      length: 8
    - name: Attribute Length
      length: 8
```

### Shorthand (`do_while`)

The `do_while` property is a shorthand for `recursion: { type: do_while, expression: <expr> }`:

```yaml
- name: EtherCat PDU
  extend: PDU
  do_while: .next         # Equivalent to recursion: { type: do_while, expression: .next }
```

### Recursion Types

| Type | Description | Expression |
| ---- | ----------- | ---------- |
| `while` | Repeat while expression is truthy. Checked **before** each iteration. | Boolean expression |
| `do_while` | Execute once, then repeat while truthy. Checked **after** each iteration. | Boolean expression |
| `count` | Repeat a fixed number of times. Expression evaluated once. | Numeric expression |
| `for` | Loop with explicit count from expression. | Numeric expression (e.g. `^.entries_len / 16`) |

### Recursion with `for`

```yaml
- extend: Entries
  recursion:
    type: for
    expression: ^.entries_len / 16    # Number of iterations
```

### Dot Prefix in Recursion Expressions

In recursion expressions, `.fieldname` (dot prefix) references a field **within the current iteration's scope**:

```yaml
recursion:
  type: while
  expression: .attributetype != 0    # .attributetype = field parsed in this iteration
```

---

## Template System

Advanced protocols (MRP family) use a template mechanism for parameterized type definitions. A template file defines decodings with placeholder variables that are substituted when the template is instantiated.

### Template File Structure

```yaml
version: 1.0.0
type: template
parameters:
  - MRPDU_Messages_States
  - MRPDU_FourPack_Enabled
  - MRPDU_FourPack_States
  - MRPDU_FirstValue_Field
  - MRPDU_AttributeListType_Enabled

decodings:
  MRPDU:
    type: group
    fields:
      - name: Attribute Type
        tag: attributetype
        states: ${{MRPDU_Messages_States}}    # Substituted at instantiation
        length: 8
      - name: FourPack
        enable: ${{MRPDU_FourPack_Enabled}}    # Substituted at instantiation
```

### Template Variable Syntax

Template variables use `${{NAME}}` syntax. They can appear in any property value — states, enable expressions, field definitions, etc.

### Instantiation

Instantiating protocols (e.g. `msrp.yml`, `mvrp.yml`) provide concrete values for each parameter. The template file's decodings become available with all `${{...}}` placeholders replaced.

---

## Writing a New Protocol Definition

### Step-by-Step

1. Create a new `.yml` file in the appropriate directory (`ethernet/` for Ethernet-based protocols, `can/` for CAN)
2. Set `version: 1.0.0`
3. Optionally add `defaults` for common field properties
4. Define one or more hooks with the matching expression and location
5. Define the decoding with the protocol's field layout
6. Use `type: hook` on payload fields to allow deeper protocols to attach
7. Add `aliases` on key fields so other protocols can reference them

### Rules & Constraints

- All lengths are in **bits**, not bytes
- Fields are parsed sequentially; buffer advances by `length` bits per field
- Fields with `start` are overlays — they do NOT advance the buffer
- `type: group` **must** be explicitly set on container fields (parser requires it for deserialization)
- Hook expressions reference fields by their tag path or alias
- A protocol can have multiple hooks (e.g. one for UDP transport, one for TCP)
- Expression `"1"` always matches (used by frame.yml as the root)

### Complete Example — Protocol on UDP Port 9999

```yaml
version: 1.0.0

hooks:
  - expression: udp.srcport == 9999 || udp.dstport == 9999
    location: udp.payload
    decoding: Decoding

decodings:
  Decoding:
    name: MyProtocol
    tag: myproto
    type: group
    fields:
      - name: Message Type
        tag: msgtype
        length: 8
        states:
          - value: 1
            name: Request
          - value: 2
            name: Response
      - name: Sequence
        tag: seq
        length: 16
        format: decimal
        summary: true
      - name: Data Length
        tag: datalen
        length: 16
      - name: Payload
        tag: payload
        length: ^.datalen * 8
        type: hook
        perameters:
          - ^.msgtype
```

### Example — Protocol with Conditional Variants

```yaml
version: 1.0.0

hooks:
  - expression: eth.type == 0x9999
    location: eth.payload
    decoding: Decoding

decodings:
  Decoding:
    tag: myproto
    fields:
      - name: Version
        tag: version
        length: 8
      - type: else_if
        fields:
          - name: V2 Payload
            enable: myproto.version == 2
            extend: V2Fields
          - name: V1 Payload
            enable: myproto.version == 1
            extend: V1Fields

  V2Fields:
    type: group
    fields:
      - name: Flags
        length: 8
      - name: Data
        length: 16

  V1Fields:
    type: group
    fields:
      - name: Data
        length: 32
```

### Example — Protocol with Repeating Entries

```yaml
version: 1.0.0

hooks:
  - expression: udp.dstport == 5000
    location: udp.payload
    decoding: Decoding

decodings:
  Decoding:
    tag: mylist
    type: group
    fields:
      - name: Count
        tag: count
        length: 16
      - name: Entry
        extend: Entry
        recursion:
          type: for
          expression: ^.count

  Entry:
    type: group
    fields:
      - name: ID
        tag: id
        length: 32
      - name: Value
        tag: value
        length: 32
```
