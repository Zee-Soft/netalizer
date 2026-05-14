use std::{env, path::PathBuf};

use anyhow::{Context, Result};

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub bind: String,
    pub protocol_root: PathBuf,
    /// Optional secondary protocol root containing DBC files (e.g. opendbc).
    /// Loaded recursively after `protocol_root` on startup. When `None`, only
    /// `protocol_root` is loaded.
    pub dbc_root: Option<PathBuf>,
    pub database_url: String,
    pub decode_sector_size: usize,
    pub dev_auth_subject: Option<String>,
    pub s3: S3Config,
    pub keycloak: KeycloakConfig,
    /// NATS server URL used by the live-source bridge. When `None`, the
    /// server starts without live capture support and `/probes` will be
    /// empty.
    pub nats_url: Option<String>,
    /// Subject prefix that probes publish to. Must match the agent's
    /// `--subject-prefix` (defaults to `netalizer.device`).
    pub nats_subject_prefix: String,
}

#[derive(Debug, Clone)]
pub struct S3Config {
    pub endpoint: String,
    pub region: String,
    pub bucket: String,
    pub access_key_id: String,
    pub secret_access_key: String,
    pub allow_http: bool,
}

#[derive(Debug, Clone)]
pub struct KeycloakConfig {
    pub issuer_url: String,
    pub jwks_url: String,
    pub audience: Option<String>,
}

impl AppConfig {
    pub fn from_env() -> Result<Self> {
        let protocol_root = if let Ok(root) = env::var("NETALIZER_PROTOCOL_ROOT") {
            PathBuf::from(root)
        } else {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../..")
                .join("data")
                .join("andf-files")
        };

        let dbc_root = if let Ok(root) = env::var("NETALIZER_DBC_ROOT") {
            let trimmed = root.trim().to_string();
            if trimmed.is_empty() {
                None
            } else {
                Some(PathBuf::from(trimmed))
            }
        } else {
            let default = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../..")
                .join("data")
                .join("dbc-files");
            if default.exists() {
                Some(default)
            } else {
                None
            }
        };

        let issuer_url = env::var("KEYCLOAK_ISSUER_URL")
            .unwrap_or_else(|_| "http://keycloak:8080/realms/netalizer".to_string());
        let jwks_url = env::var("KEYCLOAK_JWKS_URL").unwrap_or_else(|_| {
            format!(
                "{}/protocol/openid-connect/certs",
                issuer_url.trim_end_matches('/')
            )
        });

        Ok(Self {
            bind: env::var("NETALIZER_SERVER_BIND").unwrap_or_else(|_| "0.0.0.0:9002".to_string()),
            protocol_root,
            dbc_root,
            database_url: env::var("DATABASE_URL").context("DATABASE_URL is required")?,
            decode_sector_size: env_usize("NETALIZER_DECODE_SECTOR_SIZE", 250),
            dev_auth_subject: env::var("NETALIZER_DEV_AUTH_SUBJECT")
                .ok()
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty()),
            s3: S3Config {
                endpoint: env::var("NETALIZER_S3_ENDPOINT")
                    .unwrap_or_else(|_| "http://minio:9000".to_string()),
                region: env::var("NETALIZER_S3_REGION").unwrap_or_else(|_| "us-east-1".to_string()),
                bucket: env::var("NETALIZER_S3_BUCKET")
                    .unwrap_or_else(|_| "netalizer-captures".to_string()),
                access_key_id: env::var("NETALIZER_S3_ACCESS_KEY")
                    .unwrap_or_else(|_| "minioadmin".to_string()),
                secret_access_key: env::var("NETALIZER_S3_SECRET_KEY")
                    .unwrap_or_else(|_| "minioadmin".to_string()),
                allow_http: env_bool("NETALIZER_S3_ALLOW_HTTP", true),
            },
            keycloak: KeycloakConfig {
                issuer_url,
                jwks_url,
                audience: env::var("KEYCLOAK_AUDIENCE")
                    .ok()
                    .filter(|value| !value.is_empty()),
            },
            nats_url: env::var("NATS_URL")
                .ok()
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty()),
            nats_subject_prefix: env::var("NATS_SUBJECT_PREFIX")
                .ok()
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| "netalizer.device".to_string()),
        })
    }
}

fn env_bool(name: &str, default: bool) -> bool {
    env::var(name)
        .ok()
        .map(|value| {
            matches!(
                value.to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            )
        })
        .unwrap_or(default)
}

fn env_usize(name: &str, default: usize) -> usize {
    env::var(name)
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|value| *value > 0)
        .unwrap_or(default)
}
