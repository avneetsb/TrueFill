//! Scoped read-only API key authenticator (`tf-p5-f1-t07`).
//! Issues `tf_ak_<base64url>` tokens once (wrapped in `SecretString`), stores strictly keyed
//! `HMAC-SHA256` hashes + short prefix, and makes write/order/vault/broker-mutation scopes
//! unrepresentable in the Rust type system.

use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use crate::pg_store::{AuthPgRepository, DbApiKeyRow};
use app_core::{AppError, AppResult, SecretString};
use app_pools::DbPool;
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Duration, Utc};
use hmac::{Hmac, KeyInit, Mac};
use rand_core::{OsRng, RngCore as _};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use subtle::ConstantTimeEq;
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;

/// Mandatory token prefix for all TrueFill scoped read-only API keys.
pub const API_KEY_PREFIX: &str = "tf_ak_";

/// Strict allowlist of read-only scopes. Zero write/order/vault scopes exist.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ApiKeyScope {
    /// Read high-level health, status, and overview routes.
    #[serde(rename = "read:overview")]
    ReadOverview,
    /// Read historical and live scrubbed logs (observability).
    #[serde(rename = "read:logs")]
    ReadLogs,
    /// Read Prometheus/Tempo monitoring metrics.
    #[serde(rename = "read:metrics")]
    ReadMetrics,
    /// Read portfolio, positions, and journal summaries.
    #[serde(rename = "read:portfolio")]
    ReadPortfolio,
    /// Read Indian ITR tax summaries.
    #[serde(rename = "read:tax")]
    ReadTax,
}

impl ApiKeyScope {
    /// Parse a canonical scope string, rejecting any unknown or write scope.
    pub fn parse_strict(s: &str) -> AppResult<Self> {
        match s {
            "read:overview" => Ok(Self::ReadOverview),
            "read:logs" => Ok(Self::ReadLogs),
            "read:metrics" => Ok(Self::ReadMetrics),
            "read:portfolio" => Ok(Self::ReadPortfolio),
            "read:tax" => Ok(Self::ReadTax),
            other => Err(AppError::Validation(format!(
                "disallowed or non-read-only API key scope: {other}"
            ))),
        }
    }

    /// Canonical wire string matching the SQL CHECK constraint in `m0028`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ReadOverview => "read:overview",
            Self::ReadLogs => "read:logs",
            Self::ReadMetrics => "read:metrics",
            Self::ReadPortfolio => "read:portfolio",
            Self::ReadTax => "read:tax",
        }
    }
}

/// Persisted API key record (zero plaintext token).
#[derive(Clone)]
struct StoredApiKey {
    key_id: Uuid,
    operator_id: Uuid,
    label: String,
    key_prefix: String,
    key_hash: [u8; 32],
    scopes: Vec<ApiKeyScope>,
    expires_at: Option<DateTime<Utc>>,
    last_used_at: Option<DateTime<Utc>>,
    revoked_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

/// Redacted API key metadata returned by list/create endpoints (zero raw token).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiKeyMetadata {
    /// Unique key UUID.
    pub key_id: Uuid,
    /// Friendly key label.
    pub label: String,
    /// Short non-secret prefix (e.g. `tf_ak_ab12cd`).
    pub key_prefix: String,
    /// Granted strictly read-only scopes.
    pub scopes: Vec<ApiKeyScope>,
    /// Optional expiration timestamp.
    pub expires_at: Option<DateTime<Utc>>,
    /// Throttled last-used timestamp (`>= 60 s` granularity).
    pub last_used_at: Option<DateTime<Utc>>,
    /// Revocation timestamp if revoked.
    pub revoked_at: Option<DateTime<Utc>>,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
}

/// One-time creation response containing the plaintext token wrapped in [`SecretString`].
pub struct CreatedApiKey {
    /// Metadata stored in PostgreSQL.
    pub metadata: ApiKeyMetadata,
    /// Plaintext token shown ONCE at creation and never retrievable again.
    pub plaintext_token: SecretString,
}

/// Verified API key principal attached to authenticated GET requests.
#[derive(Debug, Clone)]
pub struct VerifiedApiKey {
    /// Key UUID.
    pub key_id: Uuid,
    /// Owner operator UUID.
    pub operator_id: Uuid,
    /// Granted read-only scopes.
    pub scopes: Vec<ApiKeyScope>,
}

/// Scoped read-only API key registry and authenticator.
#[derive(Clone)]
pub struct ScopedApiKeyStore {
    pepper: [u8; 32],
    db: Option<AuthPgRepository>,
    keys: Arc<RwLock<HashMap<Uuid, StoredApiKey>>>,
}

impl ScopedApiKeyStore {
    /// Construct a new store deriving a domain-separated HMAC pepper from `master_key`.
    #[must_use]
    pub fn new(master_key: &SecretString) -> Self {
        let pepper = blake3::derive_key(
            "truefill-auth-api-key-pepper-v1",
            master_key.expose().as_bytes(),
        );
        Self {
            pepper,
            db: None,
            keys: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Attach durable PostgreSQL persistence (`operator_api_keys`).
    #[must_use]
    pub fn with_db(mut self, db: DbPool) -> Self {
        self.db = Some(AuthPgRepository::new(db));
        self
    }

    /// Hydrate API keys from PostgreSQL on startup.
    pub async fn hydrate_from_db(&self) -> AppResult<usize> {
        let Some(db) = &self.db else {
            return Ok(0);
        };
        let rows = db.load_all_api_keys().await?;
        let count = rows.len();
        let mut guard = self
            .keys
            .write()
            .map_err(|_| AppError::Internal("api key lock poisoned".to_string()))?;
        guard.clear();
        for r in rows {
            guard.insert(
                r.key_id,
                StoredApiKey {
                    key_id: r.key_id,
                    operator_id: r.operator_id,
                    label: r.label,
                    key_prefix: r.key_prefix,
                    key_hash: r.key_hash,
                    scopes: r.scopes,
                    expires_at: r.expires_at,
                    last_used_at: r.last_used_at,
                    revoked_at: r.revoked_at,
                    created_at: r.created_at,
                },
            );
        }
        Ok(count)
    }

    /// Create and durably persist a new read-only `tf_ak_*` API key. Returns plaintext token ONCE.
    pub async fn create_api_key_persisted(
        &self,
        operator_id: Uuid,
        label: &str,
        scopes: Vec<ApiKeyScope>,
        expires_at: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> AppResult<CreatedApiKey> {
        let created = self.create_api_key(operator_id, label, scopes.clone(), expires_at, now)?;
        if let Some(db) = &self.db {
            let key_hash = self.hash_key(created.plaintext_token.expose())?;
            db.insert_api_key(&DbApiKeyRow {
                key_id: created.metadata.key_id,
                operator_id,
                label: created.metadata.label.clone(),
                key_prefix: created.metadata.key_prefix.clone(),
                key_hash,
                scopes,
                expires_at,
                last_used_at: None,
                revoked_at: None,
                created_at: now,
            })
            .await?;
        }
        Ok(created)
    }

    /// Revoke an API key in memory and PostgreSQL.
    pub async fn revoke_api_key_persisted(
        &self,
        key_id: Uuid,
        now: DateTime<Utc>,
    ) -> AppResult<()> {
        self.revoke_api_key(key_id, now)?;
        if let Some(db) = &self.db {
            db.revoke_api_key(key_id, now).await?;
        }
        Ok(())
    }

    /// Create a new read-only `tf_ak_*` API key. Returns plaintext token ONCE.
    pub fn create_api_key(
        &self,
        operator_id: Uuid,
        label: &str,
        scopes: Vec<ApiKeyScope>,
        expires_at: Option<DateTime<Utc>>,
        now: DateTime<Utc>,
    ) -> AppResult<CreatedApiKey> {
        if label.trim().is_empty() {
            return Err(AppError::Validation("API key label required".to_string()));
        }
        if scopes.is_empty() {
            return Err(AppError::Validation(
                "at least one read-only scope is required".to_string(),
            ));
        }
        let mut raw = [0_u8; 32];
        OsRng.fill_bytes(&mut raw);
        let token = format!("{API_KEY_PREFIX}{}", URL_SAFE_NO_PAD.encode(raw));
        let key_prefix = token.chars().take(12).collect::<String>();
        let key_hash = self.hash_key(&token)?;
        let key_id = Uuid::now_v7();

        let rec = StoredApiKey {
            key_id,
            operator_id,
            label: label.trim().to_string(),
            key_prefix: key_prefix.clone(),
            key_hash,
            scopes: scopes.clone(),
            expires_at,
            last_used_at: None,
            revoked_at: None,
            created_at: now,
        };
        let mut guard = self
            .keys
            .write()
            .map_err(|_| AppError::Internal("api key lock poisoned".to_string()))?;
        guard.insert(key_id, rec);

        Ok(CreatedApiKey {
            metadata: ApiKeyMetadata {
                key_id,
                label: label.trim().to_string(),
                key_prefix,
                scopes,
                expires_at,
                last_used_at: None,
                revoked_at: None,
                created_at: now,
            },
            plaintext_token: SecretString::new(token),
        })
    }

    /// Verify a `tf_ak_*` bearer token against `required_scope`.
    /// Throttles `last_used_at` updates to once every `60 s` to prevent DB write amplification.
    pub fn verify_bearer_key(
        &self,
        token: &str,
        required_scope: ApiKeyScope,
        now: DateTime<Utc>,
    ) -> AppResult<VerifiedApiKey> {
        if !token.starts_with(API_KEY_PREFIX) {
            return Err(AppError::Unauthorized("invalid API key format".to_string()));
        }
        let hash = self.hash_key(token)?;
        let mut guard = self
            .keys
            .write()
            .map_err(|_| AppError::Internal("api key lock poisoned".to_string()))?;
        let matched = guard
            .values_mut()
            .find(|k| bool::from(k.key_hash.ct_eq(&hash)));
        let Some(rec) = matched else {
            return Err(AppError::Unauthorized("unknown API key".to_string()));
        };
        if rec.revoked_at.is_some() {
            return Err(AppError::Unauthorized(
                "API key has been revoked".to_string(),
            ));
        }
        if rec.expires_at.is_some_and(|exp| now >= exp) {
            return Err(AppError::Unauthorized("API key has expired".to_string()));
        }
        if !rec.scopes.contains(&required_scope) {
            return Err(AppError::Forbidden(format!(
                "API key missing required read scope {}",
                required_scope.as_str()
            )));
        }
        let should_touch = rec
            .last_used_at
            .is_none_or(|prev| now - prev >= Duration::seconds(60));
        if should_touch {
            rec.last_used_at = Some(now);
            if let Some(db) = self.db.clone() {
                let key_id = rec.key_id;
                if let Ok(handle) = tokio::runtime::Handle::try_current() {
                    handle.spawn(async move {
                        let _ = db.touch_api_key_last_used(key_id, now).await;
                    });
                }
            }
        }
        Ok(VerifiedApiKey {
            key_id: rec.key_id,
            operator_id: rec.operator_id,
            scopes: rec.scopes.clone(),
        })
    }

    /// List API key metadata (zero plaintext keys or hashes).
    pub fn list_api_keys(&self) -> AppResult<Vec<ApiKeyMetadata>> {
        let guard = self
            .keys
            .read()
            .map_err(|_| AppError::Internal("api key lock poisoned".to_string()))?;
        let mut list: Vec<ApiKeyMetadata> = guard
            .values()
            .map(|r| ApiKeyMetadata {
                key_id: r.key_id,
                label: r.label.clone(),
                key_prefix: r.key_prefix.clone(),
                scopes: r.scopes.clone(),
                expires_at: r.expires_at,
                last_used_at: r.last_used_at,
                revoked_at: r.revoked_at,
                created_at: r.created_at,
            })
            .collect();
        list.sort_by_key(|a| std::cmp::Reverse(a.created_at));
        Ok(list)
    }

    /// Revoke an API key by `key_id`.
    pub fn revoke_api_key(&self, key_id: Uuid, now: DateTime<Utc>) -> AppResult<()> {
        let mut guard = self
            .keys
            .write()
            .map_err(|_| AppError::Internal("api key lock poisoned".to_string()))?;
        let rec = guard
            .get_mut(&key_id)
            .ok_or_else(|| AppError::NotFound("API key not found".to_string()))?;
        rec.revoked_at = Some(now);
        Ok(())
    }

    fn hash_key(&self, token: &str) -> AppResult<[u8; 32]> {
        let mut mac = HmacSha256::new_from_slice(&self.pepper)
            .map_err(|e| AppError::Internal(format!("hmac init failed: {e}")))?;
        mac.update(token.as_bytes());
        let out_bytes = mac.finalize().into_bytes();
        let mut out = [0_u8; 32];
        out.copy_from_slice(&out_bytes);
        Ok(out)
    }
}

/// Unit tests.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod tests {
    use super::*;

    #[test]
    fn one_time_issuance_scope_enforcement_expiry_revocation_and_zero_leak() {
        let store = ScopedApiKeyStore::new(&SecretString::new("test-api-key-master"));
        let now = Utc::now();
        let op_id = Uuid::now_v7();

        // Any write/order/vault scope is rejected
        assert!(ApiKeyScope::parse_strict("write:orders").is_err());
        assert!(ApiKeyScope::parse_strict("vault:admin").is_err());
        assert_eq!(
            ApiKeyScope::parse_strict("read:metrics").unwrap(),
            ApiKeyScope::ReadMetrics
        );

        let created = store
            .create_api_key(
                op_id,
                "Headless Monitor Script",
                vec![ApiKeyScope::ReadMetrics, ApiKeyScope::ReadLogs],
                Some(now + Duration::hours(24)),
                now,
            )
            .unwrap();
        let raw_tok = created.plaintext_token.expose().to_string();
        assert!(raw_tok.starts_with(API_KEY_PREFIX));

        // Debug / metadata output never leaks plaintext token
        let debug_secret = format!("{:?}", created.plaintext_token);
        assert!(!debug_secret.contains(&raw_tok));
        let listed = serde_json::to_string(&store.list_api_keys().unwrap()).unwrap();
        assert!(!listed.contains(&raw_tok));

        // Valid scope passes; out-of-scope returns Forbidden (403)
        let verified = store
            .verify_bearer_key(&raw_tok, ApiKeyScope::ReadMetrics, now)
            .unwrap();
        assert_eq!(verified.operator_id, op_id);

        let err = store
            .verify_bearer_key(&raw_tok, ApiKeyScope::ReadTax, now)
            .unwrap_err();
        assert!(matches!(err, AppError::Forbidden(_)));

        // Expired returns Unauthorized (401)
        let exp_err = store
            .verify_bearer_key(
                &raw_tok,
                ApiKeyScope::ReadMetrics,
                now + Duration::hours(25),
            )
            .unwrap_err();
        assert!(matches!(exp_err, AppError::Unauthorized(_)));

        // Revoked returns Unauthorized (401)
        store.revoke_api_key(created.metadata.key_id, now).unwrap();
        let rev_err = store
            .verify_bearer_key(&raw_tok, ApiKeyScope::ReadMetrics, now)
            .unwrap_err();
        assert!(matches!(rev_err, AppError::Unauthorized(_)));
    }
}
