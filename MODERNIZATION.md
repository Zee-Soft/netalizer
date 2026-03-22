# Netalizer Modernization Guide

This document outlines everything that should be done to bring the Netalizer workspace up to modern Rust standards (as of early 2026). Items are prioritized by impact.

---

## Table of Contents

1. [Critical: Nightly Feature Removal](#1-critical-nightly-feature-removal)
2. [Critical: Replace Deprecated `serde_yaml`](#2-critical-replace-deprecated-serde_yaml)
3. [Critical: Reduce `unwrap()` Usage (134 calls)](#3-critical-reduce-unwrap-usage-134-calls)
4. [High: Upgrade Rust Edition to 2024](#4-high-upgrade-rust-edition-to-2024)
5. [High: Unify & Update Dependencies](#5-high-unify--update-dependencies)
6. [High: Workspace Dependency Inheritance](#6-high-workspace-dependency-inheritance)
7. [High: Remove Excessive `clone()` Calls (200+)](#7-high-remove-excessive-clone-calls-200)
8. [Medium: Replace `lazy_static!` with `std::sync::LazyLock`](#8-medium-replace-lazy_static-with-stdsynclazy_lock)
9. [Medium: Replace `println!` in Libraries with `log`/`tracing`](#9-medium-replace-println-in-libraries-with-logtracing)
10. [Medium: Replace `Box<dyn Error>` with Typed Errors](#10-medium-replace-boxdyn-error-with-typed-errors)
11. [Medium: Modernize Unsafe Code](#11-medium-modernize-unsafe-code)
12. [Medium: Remove Old-Style `extern crate`](#12-medium-remove-old-style-extern-crate)
13. [Medium: Pin Git Dependencies](#13-medium-pin-git-dependencies)
14. [Medium: Fix Wildcard Version Specifiers](#14-medium-fix-wildcard-version-specifiers)
15. [Low: Migrate from `mlua` Beta to Stable](#15-low-migrate-from-mlua-beta-to-stable)
16. [Low: Add CI/CD Pipeline](#16-low-add-cicd-pipeline)
17. [Low: Add Workspace-Level Lints](#17-low-add-workspace-level-lints)
18. [Low: Consider `tracing` over `log`](#18-low-consider-tracing-over-log)
19. [Low: Improve Test Infrastructure](#19-low-improve-test-infrastructure)
20. [Low: Consolidate `.gitignore` Files](#20-low-consolidate-gitignore-files)

---

## 1. Critical: Nightly Feature Removal

**File:** `libs/binary_parser/src/lib.rs`

```rust
#![feature(trait_upcasting)]
#![allow(incomplete_features)]
```

`trait_upcasting` was **stabilized in Rust 1.76** (Feb 2024). These two lines should be deleted entirely:

```diff
- #![feature(trait_upcasting)]
- #![allow(incomplete_features)]
```

This removes the nightly compiler requirement and lets the project build on stable Rust.

---

## 2. Critical: Replace Deprecated `serde_yaml`

**Affected crates:** `yml_parser`, `protocol_to_hook`

The `serde_yaml` crate is officially deprecated and unmaintained. The maintainer (David Tolnay) archived it in November 2023. It should be replaced with one of:

| Replacement | Pros | Cons |
|-------------|------|------|
| [`serde_yml`](https://crates.io/crates/serde_yml) | Drop-in replacement, same API surface | Community fork |
| [`yaml-rust2`](https://crates.io/crates/yaml-rust2) | Maintained fork of `yaml-rust` | Lower-level API |

**Recommended:** `serde_yml` — requires minimal code changes.

```diff
# In Cargo.toml
- serde_yaml = "0.9.34+deprecated"
+ serde_yml = "0.0.12"
```

```diff
// In source files
- use serde_yaml;
+ use serde_yml;
// or alias it:
+ use serde_yml as serde_yaml; // transition alias
```

---

## 3. Critical: Reduce `unwrap()` Usage (134 calls)

There are **134 `unwrap()` calls** across the workspace. The heaviest offenders:

| File | Count |
|------|-------|
| `binary_parser/src/schemas/variable_schema/state.rs` | 24 |
| `binary_parser/src/schemas/variable_schema/mod.rs` | 16 |
| `binary_parser/src/schemas/lua_schema/mod.rs` | 15 |
| `binary_parser/src/schemas/variable_schema/group_variable.rs` | 12 |
| `binary_parser/src/expression/mod.rs` | 11 |
| `binary_parser/src/schemas/statics_schema.rs` | 9 |

**Strategy:**

- In library code: replace `unwrap()` with `?`, `.context("message")?`, or `.ok_or_else(|| ...)?`
- In test code: `unwrap()` is acceptable
- For Mutex locks: use `.lock().expect("lock poisoned")` at minimum

---

## 4. High: Upgrade Rust Edition to 2024

**Current state:**

- 8 crates on Edition **2021**
- 2 crates (`vsb_io`, `vsdb_parser`) still on Edition **2018**

Rust Edition 2024 was stabilized in Rust 1.85 (Feb 2025). All crates should be upgraded.

**Steps:**

```bash
# In the workspace root:
cargo fix --edition

# Then update every Cargo.toml:
# edition = "2018" → edition = "2024"
# edition = "2021" → edition = "2024"
```

**Key Edition 2024 changes to be aware of:**

- `unsafe_op_in_unsafe_fn` is now a hard error — you must add `unsafe {}` blocks inside `unsafe fn` bodies
- Lifetime capture rules changed (`+ use<'a>` syntax)
- `gen` is now a reserved keyword
- `tail_expr_drop_order` changes — temporaries in tail expressions drop before local variables
- `never_type` fallback changes

The `vsb_io/src/time.rs` unsafe functions will need attention under the new `unsafe_op_in_unsafe_fn` rules.

---

## 5. High: Unify & Update Dependencies

Several dependencies have version inconsistencies across crates:

| Dependency | Versions Found | Action |
|------------|---------------|--------|
| `tungstenite` | 0.24.0 (raw_socket), 0.23.0 (can_socket) | Unify to latest |
| `regex` | 1.3.9 → 1.10.4 scatter | Unify to latest (1.11+) |
| `mlua` | 0.10.0-beta.2, 0.9.9 | Unify to latest stable |
| `anyhow` | Various 1.0.x | Unify to latest |
| `thiserror` | 1.x | Upgrade to 2.x (released Dec 2024) |

**Outdated dependencies to check:**

```bash
# Install cargo-edit if you don't have it:
cargo install cargo-edit

# Check for outdated deps:
cargo outdated

# Or use:
cargo update --dry-run
```

---

## 6. High: Workspace Dependency Inheritance

The workspace `Cargo.toml` doesn't use dependency inheritance. This means every crate maintains its own dependency versions, leading to the inconsistencies in section 5.

**Add to root `Cargo.toml`:**

```toml
[workspace]
members = ["./libs/*", "./apps/*"]

[workspace.package]
edition = "2024"
version = "0.2.0"

[workspace.dependencies]
# Serialization
serde = { version = "1.0", features = ["derive", "rc"] }
serde_yml = "0.0.12"

# Error handling
anyhow = "1.0"
thiserror = "2.0"

# Async
tokio = { version = "1.42", features = ["full"] }
tokio-tungstenite = "0.26"
tungstenite = "0.26"
futures = "0.3"
futures-channel = "0.3"
futures-util = "0.3"

# Parsing & data
regex = "1.11"
log = "0.4"
env_logger = "0.11"

# Internal crates
binary_parser = { path = "./libs/binary_parser" }
yml_parser = { path = "./libs/yml_parser" }
dbc_parser = { path = "./libs/dbc_parser" }
message_parser = { path = "./libs/message_parser" }
protocol_to_hook = { path = "./libs/protocol_to_hook" }
vsb_io = { path = "./libs/vsb_io" }
vsdb_parser = { path = "./libs/vsdb_parser" }
```

**Then in each crate's `Cargo.toml`:**

```toml
[package]
name = "raw_socket"
version.workspace = true
edition.workspace = true

[dependencies]
serde.workspace = true
tokio.workspace = true
anyhow.workspace = true
binary_parser.workspace = true
```

This ensures all crates use the same version of every shared dependency.

---

## 7. High: Remove Excessive `clone()` Calls (200+)

Over 200 unnecessary `.clone()` calls were found. Key anti-patterns:

**Anti-pattern 1: `&f.clone()` instead of `&f`**

```diff
- some_function(&f.clone())
+ some_function(&f)
```

**Anti-pattern 2: `.clone().as_ref()`**

```diff
- value.clone().as_ref()
+ value.as_ref()
```

**Anti-pattern 3: `.lock().unwrap().clone()` just to read**

```diff
- let val = self.data.lock().unwrap().clone();
- process(val);
+ let guard = self.data.lock().unwrap();
+ process(&*guard);
```

**Heaviest files to review:**

- `protocol_to_hook/src/segment_gen/mod.rs` (~30+ clones)
- `protocol_to_hook/src/segment_gen/segment_builder.rs` (~20+)
- `binary_parser/src/schemas/variable_schema/mod.rs` (~15+)
- `yml_parser/src/extend_processing.rs` (~15+)
- `protocol_to_hook/src/variables/*` (~40+ across all files)

**Approach:** Run `cargo clippy` with `redundant_clone` lint enabled to find the easy wins first, then manually audit hot-path code.

---

## 8. Medium: Replace `lazy_static!` with `std::sync::LazyLock`

`std::sync::LazyLock` was stabilized in Rust 1.80 (Jul 2024). It replaces the `lazy_static` crate with no external dependency.

**4 occurrences to migrate:**

| File | Line |
|------|------|
| `binary_parser/src/tags.rs` | 9 |
| `binary_parser/src/parser/mod.rs` | 19 |
| `binary_parser/src/variable/three_pack.rs` | 11 |
| `protocol_to_hook/src/variables/three_pack.rs` | 15 |

**Before:**

```rust
use lazy_static::lazy_static;

lazy_static! {
    static ref MY_REGEX: Regex = Regex::new(r"pattern").unwrap();
}
```

**After:**

```rust
use std::sync::LazyLock;

static MY_REGEX: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"pattern").unwrap());
```

Then remove `lazy_static` from all `Cargo.toml` files.

---

## 9. Medium: Replace `println!` in Libraries with `log`/`tracing`

**14 `println!` calls** found in library code (excluding build scripts and tests):

| File | Count |
|------|-------|
| `yml_parser/src/lib.rs` | 3 |
| `yml_parser/src/preprocessor.rs` | 2 |
| `yml_parser/src/extend_processing.rs` | 2 |
| `binary_parser/src/expression/shunting_yard.rs` | 4 |
| `protocol_to_hook/src/serde_decoding.rs` | 1 |
| `protocol_to_hook/src/segment_gen/mod.rs` | 1 |
| `vsdb_parser/src/reader/vsdb.rs` | 1 |

Libraries should **never** use `println!`. Replace with appropriate log levels:

```diff
- println!("Loading file: {}", path);
+ log::info!("Loading file: {}", path);

- println!("Warning: {}", msg);
+ log::warn!("{}", msg);

- println!("Expression: {:?}", expr);
+ log::debug!("Expression: {:?}", expr);
```

Some of these `println!` calls look like debug leftovers that should simply be deleted.

---

## 10. Medium: Replace `Box<dyn Error>` with Typed Errors

**7 occurrences** of `Box<dyn Error>` found:

| File | Lines |
|------|-------|
| `can_socket/src/main.rs` | 57, 62, 107, 142 |
| `yml_parser/src/lib.rs` | 25 |
| `yml_parser/src/extend_processing.rs` | 160 |
| `yml_parser/src/preprocessor.rs` | 187 |

**For application code:** Use `anyhow::Result` (you already depend on it).

```diff
- fn something() -> Result<(), Box<dyn std::error::Error>> {
+ fn something() -> anyhow::Result<()> {
```

**For library code:** Define error enums with `thiserror`:

```rust
#[derive(Debug, thiserror::Error)]
pub enum ParseError {
    #[error("failed to read file: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid YAML: {0}")]
    Yaml(#[from] serde_yml::Error),
    #[error("protocol error: {0}")]
    Protocol(String),
}
```

---

## 11. Medium: Modernize Unsafe Code

### 11a. Remove dead unsafe code in `can_socket/src/main.rs`

There's a commented-out `any_as_u8_slice` function AND an active one. The active version should be replaced with safe Rust:

```diff
- unsafe fn any_as_u8_slice<T: Sized>(p: &T) -> &[u8] {
-     ::core::slice::from_raw_parts(
-         (p as *const T) as *const u8,
-         ::core::mem::size_of::<T>(),
-     )
- }
+ // Use .to_le_bytes() / .to_be_bytes() instead
```

The `raw_socket` crate already uses `.to_le_bytes()` — replicate that pattern.

### 11b. Add `// SAFETY:` comments to FFI code in `vsb_io/src/time.rs`

Every `unsafe` block should have a `// SAFETY:` comment explaining the invariant:

```rust
// SAFETY: `message` is a valid pointer to a C-allocated ics_SpyMessageJ1850
// struct, guaranteed by the caller who obtained it from the VSBIO C library.
unsafe {
    ...
}
```

### 11c. Replace `panic!()` in `vsb_io`

The `vsb_io/src/time.rs` has a `panic!()` fallback for unknown timestamp types. Return a `Result` instead.

---

## 12. Medium: Remove Old-Style `extern crate`

**2 occurrences:**

| File | Line |
|------|------|
| `vsb_io/src/lib.rs` | `extern crate libc;` |
| `vsb_io/build.rs` | `extern crate cmake;` |

Since Edition 2018+, `extern crate` is unnecessary:

```diff
- extern crate libc;
+ use libc;
```

For `build.rs`, just use `cmake` directly — no `extern crate` needed.

---

## 13. Medium: Pin Git Dependencies

**File:** `apps/can_socket/Cargo.toml`

```toml
socketcan = { git = "https://github.com/socketcan-rs/socketcan-rs", branch = "master" }
```

This points to a moving target. Pin to a specific commit or tag:

```toml
socketcan = { git = "https://github.com/socketcan-rs/socketcan-rs", rev = "<commit-hash>" }
# Or better yet, use a published version if available:
socketcan = "3.3"
```

---

## 14. Medium: Fix Wildcard Version Specifiers

**File:** `apps/raw_socket/Cargo.toml`

```toml
tokio-tungstenite = "*"
```

Wildcard versions can pull in any version including breaking changes. Pin it:

```diff
- tokio-tungstenite = "*"
+ tokio-tungstenite = "0.26"
```

---

## 15. Low: Migrate from `mlua` Beta to Stable

`binary_parser` depends on `mlua = "0.10.0-beta.2"` and `lua_example` uses `mlua = "0.9.9"`.

`mlua` 0.10.x is now stable. Unify both to the latest stable release:

```toml
[workspace.dependencies]
mlua = { version = "0.10", features = ["lua54", "vendored"] }
```

---

## 16. Low: Add CI/CD Pipeline

There is **no CI/CD** configured. At minimum, add a `.github/workflows/ci.yml`:

```yaml
name: CI

on:
  push:
    branches: [main]
  pull_request:

env:
  CARGO_TERM_COLOR: always

jobs:
  check:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
      - uses: Swatinem/rust-cache@v2

      - name: Check
        run: cargo check --workspace

      - name: Clippy
        run: cargo clippy --workspace -- -D warnings

      - name: Test
        run: cargo test --workspace

      - name: Format check
        run: cargo fmt --all -- --check
```

---

## 17. Low: Add Workspace-Level Lints

Rust 1.74+ supports `[workspace.lints]` in the root `Cargo.toml`. This enforces consistent quality:

```toml
[workspace.lints.rust]
unsafe_code = "warn"
unused_must_use = "deny"

[workspace.lints.clippy]
redundant_clone = "warn"
unwrap_used = "warn"
expect_used = "warn"
print_stdout = "warn"
print_stderr = "warn"
needless_pass_by_value = "warn"
large_enum_variant = "warn"
```

Then in each crate's `Cargo.toml`:

```toml
[lints]
workspace = true
```

---

## 18. Low: Consider `tracing` over `log`

The project uses `log` + `env_logger`. The `tracing` ecosystem is now the standard for async Rust:

- **Structured logging** with key-value fields
- **Span-based** context (great for async — tracks context across await points)
- **Compatible** with `log` crate (has a compatibility layer)
- Better integration with `tokio`

```diff
- log = "0.4"
- env_logger = "0.11"
+ tracing = "0.1"
+ tracing-subscriber = { version = "0.3", features = ["env-filter"] }
```

This is optional and lower priority, but recommended for async networking applications like this one.

---

## 19. Low: Improve Test Infrastructure

**Current issues:**

- Tests rely on hardcoded relative file paths to `ANDF-files/`
- No async tests (`#[tokio::test]`) despite heavy async usage in apps
- No integration test directory (`tests/`) at the workspace level
- No snapshot/golden-file testing for parser output

**Recommendations:**

1. Use `CARGO_MANIFEST_DIR` or `env!("CARGO_MANIFEST_DIR")` for test fixture paths
2. Add `#[tokio::test]` for async function tests
3. Consider `insta` crate for snapshot testing of parsed protocol output
4. Add a `tests/` directory with integration tests that exercise the full pipeline

---

## 20. Low: Consolidate `.gitignore` Files

There are **10 `.gitignore` files** scattered across the repo (one per crate plus root). Since this is a Cargo workspace, a single root `.gitignore` is sufficient:

```gitignore
/target
**/*.rs.bk
*.swp
.idea/
```

The per-crate `.gitignore` files can be removed since `target/` is already at the workspace root.

---

## Suggested Execution Order

For maximum impact with minimum risk:

1. **Delete `#![feature(trait_upcasting)]`** — instant win, zero risk
2. **Add workspace dependency inheritance** — structural improvement that prevents future drift
3. **Upgrade editions to 2024** — use `cargo fix --edition` for automated migration
4. **Replace `serde_yaml`** — it's deprecated and could stop compiling at any time
5. **Unify dependency versions** — now trivial with workspace inheritance
6. **Add CI/CD** — catches issues going forward
7. **Add workspace lints** — Clippy will flag many of the `unwrap()`, `clone()`, and `println!` issues automatically
8. **Work through Clippy warnings** — guided by CI, fix `unwrap()`, `clone()`, `println!` incrementally
9. **Everything else** — tackle remaining items based on what you're actively working on

---

## Quick Wins (< 5 minutes each)

- [ ] Delete `#![feature(trait_upcasting)]` and `#![allow(incomplete_features)]`
- [ ] Remove old `extern crate` declarations
- [ ] Pin `tokio-tungstenite` version (replace `*`)
- [ ] Replace `lazy_static!` with `LazyLock` (4 spots)
- [ ] Delete commented-out unsafe code in `can_socket/src/main.rs`
