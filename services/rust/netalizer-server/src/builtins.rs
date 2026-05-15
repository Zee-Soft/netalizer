//! Read-only "built-in" platforms surfaced from the on-disk DBC root.
//!
//! Layout convention (under `NETALIZER_DBC_ROOT`):
//!
//! ```text
//! dbc-files/
//!   hyundai-kia-generic/
//!     hyundai_kia_generic.dbc
//!   toyota-tss2-adas/
//!     toyota_tss2_adas.dbc
//!   ...
//! ```
//!
//! Every direct sub-directory that contains at least one `.dbc` file
//! becomes one Netalizer "platform" with a single version (`v1`). The
//! directory name is the slug. UUIDs are deterministic (v5 over the slug),
//! so restarting the server preserves the same `platform_id` /
//! `version_id` / `database_id` triplet for a given platform.
//!
//! For platforms with multiple DBCs the first one (sorted) is exposed
//! today; the rest are still loaded into the runtime parser via
//! `load_protocol_dir`. We can extend this to one-database-per-DBC later
//! without breaking the existing identifier scheme.
//!
//! The frontend can therefore treat these like any other platform — it sees
//! them in `/platforms`, can list their versions, and fetch their protocol
//! database file via `/databases/{id}/content` (which transcodes the DBC to
//! ANDF YAML on the fly).
//!
//! This module owns the synthetic identifier scheme and a small in-memory
//! catalog populated at startup. It is intentionally read-only — built-ins
//! cannot be edited, deleted, or duplicated through the API.

use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use uuid::Uuid;

/// Stable v5 namespace for built-in identifier derivation. Picked once and
/// never changed; rotating this value would invalidate every persisted
/// reference to a built-in platform/version/database.
const NAMESPACE_BUILTIN: Uuid = Uuid::from_bytes([
    0xb1, 0x5e, 0x7a, 0x11, 0x00, 0x00, 0x4e, 0x74, 0xa1, 0x12, 0xbe, 0xef, 0xc0, 0xff, 0xee, 0x00,
]);

const BUILTIN_PREFIX: &str = "platform";

/// In-memory record describing one DBC-backed built-in platform.
#[derive(Debug, Clone)]
pub struct BuiltinPlatform {
    /// Deterministic UUID derived from `slug`. Used everywhere the rest of
    /// the API expects a `platform_id`.
    pub platform_id: Uuid,
    /// Deterministic UUID derived from `slug` + `:v1`. Used everywhere the
    /// rest of the API expects a `platform_version_id`.
    pub version_id: Uuid,
    /// Deterministic UUID derived from `slug` + `:db`. Used everywhere the
    /// rest of the API expects a `protocol_database_id`.
    pub database_id: Uuid,
    /// `<slug>` taken from the DBC's filename stem, lowercased.
    pub slug: String,
    /// Human-readable platform name (slug, prettified).
    pub name: String,
    /// Display name used for the underlying protocol database (the DBC's
    /// original filename).
    pub file_name: String,
    /// Absolute on-disk path to the DBC source file.
    pub file_path: PathBuf,
    /// File size in bytes at boot time. Used in `file_size` listings.
    pub file_size: i64,
    /// Mtime at boot, exposed as `uploaded_at` / `created_at` in listings.
    pub modified_at: DateTime<Utc>,
}

/// Walk the configured DBC root and produce one [`BuiltinPlatform`] per
/// sub-directory that contains at least one `.dbc`. The sub-directory name
/// is taken verbatim as the slug; the platform's primary DBC is the
/// alphabetically-first `.dbc` inside it.
pub fn enumerate(dbc_root: &Path) -> Vec<BuiltinPlatform> {
    let mut out = Vec::new();
    let entries = match std::fs::read_dir(dbc_root) {
        Ok(entries) => entries,
        Err(error) => {
            log::warn!(
                "builtins: cannot read DBC root {}: {error:#}",
                dbc_root.display()
            );
            return out;
        }
    };

    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let Some(slug) = dir
            .file_name()
            .and_then(|n| n.to_str())
            .map(str::to_string)
        else {
            continue;
        };

        let Some((dbc_path, dbc_metadata)) = pick_primary_dbc(&dir) else {
            continue;
        };
        let stem = dbc_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(&slug)
            .to_string();
        let file_name = dbc_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(&stem)
            .to_string();
        let modified_at: DateTime<Utc> = dbc_metadata
            .modified()
            .ok()
            .map(DateTime::<Utc>::from)
            .unwrap_or_else(Utc::now);

        let platform_id = derive_uuid(format!("{BUILTIN_PREFIX}:{slug}"));
        let version_id = derive_uuid(format!("{BUILTIN_PREFIX}:{slug}:v1"));
        let database_id = derive_uuid(format!("{BUILTIN_PREFIX}:{slug}:db"));

        out.push(BuiltinPlatform {
            platform_id,
            version_id,
            database_id,
            name: prettify(&slug),
            slug,
            file_name,
            file_size: dbc_metadata.len() as i64,
            file_path: dbc_path,
            modified_at,
        });
    }

    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Pick the alphabetically-first `.dbc` inside `dir`. Returns its path and
/// metadata, or `None` when the directory has no DBCs (in which case it is
/// not treated as a platform).
fn pick_primary_dbc(dir: &Path) -> Option<(std::path::PathBuf, std::fs::Metadata)> {
    let mut candidates: Vec<std::path::PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .map(|ext| ext.eq_ignore_ascii_case("dbc"))
                    .unwrap_or(false)
        })
        .collect();
    candidates.sort();
    let chosen = candidates.into_iter().next()?;
    let metadata = std::fs::metadata(&chosen).ok()?;
    Some((chosen, metadata))
}

/// Map the slug (e.g. `hyundai-kia-generic`) into a friendlier display
/// label (`Hyundai Kia Generic`). Cosmetic; the slug remains canonical.
fn prettify(stem: &str) -> String {
    stem.split(|c: char| c == '_' || c == '-')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => {
                    let mut s = first.to_ascii_uppercase().to_string();
                    s.extend(chars);
                    s
                }
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn derive_uuid(key: impl AsRef<[u8]>) -> Uuid {
    Uuid::new_v5(&NAMESPACE_BUILTIN, key.as_ref())
}

/// Wrapper around `Vec<BuiltinPlatform>` with O(1) lookups by platform id.
#[derive(Debug, Default, Clone)]
pub struct BuiltinCatalog {
    by_platform: std::collections::HashMap<Uuid, BuiltinPlatform>,
}

impl BuiltinCatalog {
    pub fn from_root(dbc_root: Option<&Path>) -> Self {
        let mut by_platform = std::collections::HashMap::new();
        if let Some(root) = dbc_root {
            for entry in enumerate(root) {
                by_platform.insert(entry.platform_id, entry);
            }
        }
        Self { by_platform }
    }

    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.by_platform.is_empty()
    }

    pub fn len(&self) -> usize {
        self.by_platform.len()
    }

    /// All built-in platforms, sorted by display name.
    pub fn platforms(&self) -> Vec<BuiltinPlatform> {
        let mut platforms: Vec<BuiltinPlatform> = self.by_platform.values().cloned().collect();
        platforms.sort_by(|a, b| a.name.cmp(&b.name));
        platforms
    }

    pub fn get_platform(&self, platform_id: Uuid) -> Option<&BuiltinPlatform> {
        self.by_platform.get(&platform_id)
    }

    pub fn find_by_database(&self, database_id: Uuid) -> Option<&BuiltinPlatform> {
        self.by_platform
            .values()
            .find(|p| p.database_id == database_id)
    }

    #[allow(dead_code)]
    pub fn find_by_version(&self, version_id: Uuid) -> Option<&BuiltinPlatform> {
        self.by_platform
            .values()
            .find(|p| p.version_id == version_id)
    }
}
