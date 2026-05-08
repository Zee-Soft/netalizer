use anyhow::{Context, Result, bail};
use jsonwebtoken::{Algorithm, DecodingKey, Validation, decode, decode_header, jwk::JwkSet};
use reqwest::Client;
use serde::Deserialize;

use crate::config::KeycloakConfig;

#[derive(Debug, Clone)]
pub struct AuthenticatedToken {
    pub subject: String,
    pub email: Option<String>,
    pub preferred_username: Option<String>,
    pub display_name: Option<String>,
}

#[derive(Clone)]
pub struct AuthService {
    client: Client,
    config: KeycloakConfig,
}

impl AuthService {
    pub fn new(config: KeycloakConfig) -> Self {
        Self {
            client: Client::new(),
            config,
        }
    }

    pub async fn authenticate_bearer(&self, token: &str) -> Result<AuthenticatedToken> {
        let header = decode_header(token).context("Failed to decode JWT header")?;
        let kid = header.kid.context("JWT header is missing a kid")?;

        match header.alg {
            Algorithm::RS256 | Algorithm::RS384 | Algorithm::RS512 => {}
            _ => bail!("Unsupported JWT signing algorithm"),
        }

        let jwk_set = self
            .client
            .get(&self.config.jwks_url)
            .send()
            .await
            .with_context(|| format!("Failed to fetch JWKS from {}", self.config.jwks_url))?
            .error_for_status()
            .context("Keycloak JWKS request failed")?
            .json::<JwkSet>()
            .await
            .context("Failed to parse JWKS response")?;

        let jwk = jwk_set
            .keys
            .iter()
            .find(|key| key.common.key_id.as_deref() == Some(kid.as_str()))
            .with_context(|| format!("No matching JWK found for kid {kid}"))?;

        let decoding_key = DecodingKey::from_jwk(jwk).context("Failed to build decoding key")?;

        let mut validation = Validation::new(header.alg);
        validation.set_issuer(&[self.config.issuer_url.as_str()]);
        validation.validate_aud = false;

        let token_data = decode::<KeycloakClaims>(token, &decoding_key, &validation)
            .context("Failed to validate JWT")?;

        if let Some(expected_audience) = self.config.audience.as_deref()
            && !token_data.claims.has_audience(expected_audience)
        {
            bail!("JWT audience mismatch");
        }

        Ok(AuthenticatedToken {
            subject: token_data.claims.sub,
            email: token_data.claims.email,
            preferred_username: token_data.claims.preferred_username.clone(),
            display_name: token_data
                .claims
                .name
                .or(token_data.claims.preferred_username),
        })
    }
}

#[derive(Debug, Deserialize)]
struct KeycloakClaims {
    sub: String,
    aud: Option<AudienceClaim>,
    email: Option<String>,
    preferred_username: Option<String>,
    name: Option<String>,
}

impl KeycloakClaims {
    fn has_audience(&self, audience: &str) -> bool {
        self.aud
            .as_ref()
            .is_some_and(|claim| claim.contains(audience))
    }
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum AudienceClaim {
    One(String),
    Many(Vec<String>),
}

impl AudienceClaim {
    fn contains(&self, audience: &str) -> bool {
        match self {
            Self::One(value) => value == audience,
            Self::Many(values) => values.iter().any(|value| value == audience),
        }
    }
}
