//! OpenBao HTTP v1 lifecycle & write-only KV v2 administration client (`tf-p5-f2-t03`).
//! Strictly uses [`app_pools::HttpClientPool`] (`ARCH-05`) and never persists Shamir shares or
//! root tokens.

use std::collections::BTreeMap;

use app_core::{AppError, AppResult, SecretString};
use app_pools::HttpClientPool;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use zeroize::Zeroize;

/// Backing storage mode reported by OpenBao health/seal metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StorageMode {
    /// Persistent encrypted Raft storage (production-safe for `LIVE_ARMED`).
    PersistentRaft,
    /// Ephemeral local dev-memory storage (`412 VAULT_DEV_MEMORY_ONLY` blocks `LIVE_ARMED`).
    LocalDevMemoryOnly,
}

/// Live OpenBao health & seal state parsed from `GET /v1/sys/health` and `/v1/sys/seal-status`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultHealthState {
    /// Whether OpenBao has been initialized.
    pub initialized: bool,
    /// Whether OpenBao is currently sealed.
    pub sealed: bool,
    /// Current unseal progress `(submitted, threshold)`.
    pub seal_progress: (u32, u32),
    /// Total Shamir share count configured at init (`3` default).
    #[serde(default = "default_total_shares")]
    pub total_shares: u32,
    /// Backing storage mode (`PersistentRaft` vs `LocalDevMemoryOnly`).
    pub storage_mode: StorageMode,
    /// OpenBao server version string.
    pub version: String,
    /// Optional OpenBao cluster name reported by health/seal-status.
    #[serde(default)]
    pub cluster_name: Option<String>,
    /// Whether OpenBao is reachable over HTTP.
    pub reachable: bool,
}

fn default_total_shares() -> u32 {
    3
}

/// Non-secret metadata for an OpenBao Transit Ed25519 signing key (`GET /v1/transit/keys/{name}`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransitKeyMetadata {
    /// Transit key name (e.g., `truefill-cert-signer`).
    pub key_name: String,
    /// Key algorithm type (expected `ed25519`).
    pub key_type: String,
    /// Latest active key version.
    pub latest_version: u32,
    /// Whether private key material is exportable (MUST be `false`).
    pub exportable: bool,
    /// Short non-secret public key fingerprint (`pub:ed25519:<prefix>`).
    pub public_key_fingerprint: String,
}

/// One-time Shamir Recovery Kit returned by `POST /v1/sys/init` and zeroized on drop.
pub struct RecoveryKit {
    /// Three one-time Shamir unseal shares (threshold 2).
    pub shares: Vec<SecretString>,
    /// One-time initial root token (operator saves offline; never persisted).
    pub root_token: SecretString,
    /// Shamir threshold (`2`).
    pub threshold: u32,
}

impl Drop for RecoveryKit {
    fn drop(&mut self) {
        self.shares.clear();
        self.threshold.zeroize();
    }
}

/// Unseal share submission progress returned by `POST /v1/sys/unseal`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnsealProgress {
    /// Whether Vault remains sealed.
    pub sealed: bool,
    /// Required share threshold (`2`).
    pub threshold: u32,
    /// Number of valid shares submitted so far.
    pub progress: u32,
}

/// Non-secret KV v2 version metadata entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KvVersionInfo {
    /// Monotonic KV v2 version number.
    pub version: u32,
    /// Creation timestamp (UTC).
    pub created_time: Option<DateTime<Utc>>,
    /// Whether this version was soft-deleted.
    pub deleted: bool,
    /// Whether this version was permanently destroyed.
    pub destroyed: bool,
}

/// Non-secret KV v2 path metadata (`GET /v1/{mount}/metadata/{path}`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KvPathMetadata {
    /// Current active KV v2 version.
    pub current_version: u32,
    /// Configured `max_versions` retention cap (`5`).
    pub max_versions: u32,
    /// Version history entries (zero secret values).
    pub versions: Vec<KvVersionInfo>,
}

/// OpenBao HTTP v1 administrative client built exclusively over [`HttpClientPool`].
#[derive(Clone)]
pub struct OpenBaoAdminClient {
    http: HttpClientPool,
    addr: String,
    token: SecretString,
    mount: String,
    require_tls: bool,
}

impl OpenBaoAdminClient {
    /// Construct a new OpenBao admin client bound to the shared [`HttpClientPool`].
    #[must_use]
    pub fn new(http: HttpClientPool, addr: String, token: SecretString, mount: String) -> Self {
        Self {
            http,
            addr: addr.trim_end_matches('/').to_string(),
            token,
            mount: mount.trim_matches('/').to_string(),
            require_tls: false,
        }
    }

    /// Require HTTPS transport (enabled in `APP_ENV=production`).
    #[must_use]
    pub fn with_require_tls(mut self, require_tls: bool) -> Self {
        self.require_tls = require_tls;
        self
    }

    /// Return the configured OpenBao base address.
    #[must_use]
    pub fn addr(&self) -> &str {
        &self.addr
    }

    fn ensure_transport_allowed(&self) -> AppResult<()> {
        if self.require_tls && !self.addr.to_ascii_lowercase().starts_with("https://") {
            return Err(AppError::Config(
                "OpenBao admin client requires HTTPS transport in production".to_string(),
            ));
        }
        Ok(())
    }

    /// Query `GET /v1/sys/health` (plus `/v1/sys/seal-status` when available) handling OpenBao's
    /// `200` (unsealed), `429` (standby), `501` (uninitialized), and `503` (sealed) codes cleanly.
    pub async fn health(&self) -> AppResult<VaultHealthState> {
        self.ensure_transport_allowed()?;
        let url = format!("{}/v1/sys/health", self.addr);
        let resp = match self.http.client().get(&url).send().await {
            Ok(r) => r,
            Err(err) => {
                tracing::warn!(error = %err, "openbao health endpoint unreachable");
                return Ok(VaultHealthState {
                    initialized: false,
                    sealed: true,
                    seal_progress: (0, 2),
                    total_shares: 3,
                    storage_mode: StorageMode::PersistentRaft,
                    version: "unreachable".to_string(),
                    cluster_name: None,
                    reachable: false,
                });
            }
        };
        let status = resp.status().as_u16();
        let body: serde_json::Value = resp.json().await.unwrap_or(serde_json::Value::Null);

        // Best-effort probe of unauthenticated /v1/sys/seal-status for exact (progress, t, n, storage_type).
        let seal_body: serde_json::Value = match self
            .http
            .client()
            .get(format!("{}/v1/sys/seal-status", self.addr))
            .send()
            .await
        {
            Ok(sr) if sr.status().is_success() => {
                sr.json().await.unwrap_or(serde_json::Value::Null)
            }
            _ => serde_json::Value::Null,
        };

        let initialized = seal_body
            .get("initialized")
            .or_else(|| body.get("initialized"))
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(status != 501);
        let sealed = seal_body
            .get("sealed")
            .or_else(|| body.get("sealed"))
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(status == 503 || status == 501);
        let version = seal_body
            .get("version")
            .or_else(|| body.get("version"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or("2.7.4")
            .to_string();
        let cluster_name = seal_body
            .get("cluster_name")
            .or_else(|| body.get("cluster_name"))
            .and_then(serde_json::Value::as_str)
            .map(ToString::to_string);
        let storage_hint = seal_body
            .get("storage_type")
            .or_else(|| body.get("storage_type"))
            .or_else(|| body.get("cluster_name"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or("raft");
        let is_dev_mem = storage_hint.eq_ignore_ascii_case("inmem")
            || storage_hint.to_ascii_lowercase().contains("dev-mem")
            || body
                .get("dev_mode")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false)
            || seal_body
                .get("type")
                .and_then(serde_json::Value::as_str)
                .is_some_and(|t| t.eq_ignore_ascii_case("inmem"));
        let threshold = seal_body
            .get("t")
            .or_else(|| body.get("t"))
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(2) as u32;
        let total_shares = seal_body
            .get("n")
            .or_else(|| body.get("n"))
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(3) as u32;
        let progress = seal_body
            .get("progress")
            .or_else(|| body.get("progress"))
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(if sealed { 0 } else { u64::from(threshold) }) as u32;

        Ok(VaultHealthState {
            initialized,
            sealed,
            seal_progress: (progress, threshold),
            total_shares,
            storage_mode: if is_dev_mem {
                StorageMode::LocalDevMemoryOnly
            } else {
                StorageMode::PersistentRaft
            },
            version,
            cluster_name,
            reachable: true,
        })
    }

    /// Initialize an uninitialized OpenBao cluster (`POST /v1/sys/init`, 3 shares / threshold 2).
    pub async fn initialize(
        &self,
        secret_shares: u32,
        secret_threshold: u32,
    ) -> AppResult<RecoveryKit> {
        self.ensure_transport_allowed()?;
        let url = format!("{}/v1/sys/init", self.addr);
        let payload = serde_json::json!({
            "secret_shares": secret_shares,
            "secret_threshold": secret_threshold,
        });
        let resp = self
            .http
            .client()
            .post(&url)
            .json(&payload)
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("openbao init request failed: {e}")))?;
        if !resp.status().is_success() {
            return Err(AppError::Internal(format!(
                "openbao init failed with status {}",
                resp.status().as_u16()
            )));
        }
        let body: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| AppError::Internal(format!("openbao init decode failed: {e}")))?;
        let shares = body
            .get("keys_base64")
            .or_else(|| body.get("keys"))
            .and_then(serde_json::Value::as_array)
            .ok_or_else(|| AppError::Internal("openbao init missing keys array".to_string()))?
            .iter()
            .filter_map(serde_json::Value::as_str)
            .map(SecretString::new)
            .collect::<Vec<_>>();
        let root_token = body
            .get("root_token")
            .and_then(serde_json::Value::as_str)
            .map(SecretString::new)
            .ok_or_else(|| AppError::Internal("openbao init missing root_token".to_string()))?;
        Ok(RecoveryKit {
            shares,
            root_token,
            threshold: secret_threshold,
        })
    }

    /// Submit one Shamir unseal share (`POST /v1/sys/unseal`) and immediately drop it from memory.
    pub async fn submit_unseal_share(&self, share: SecretString) -> AppResult<UnsealProgress> {
        self.ensure_transport_allowed()?;
        let url = format!("{}/v1/sys/unseal", self.addr);
        let payload = serde_json::json!({ "key": share.expose() });
        let resp = self
            .http
            .client()
            .post(&url)
            .json(&payload)
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("openbao unseal failed: {e}")))?;
        drop(share);
        if !resp.status().is_success() {
            return Err(AppError::Internal(format!(
                "openbao unseal rejected with status {}",
                resp.status().as_u16()
            )));
        }
        let body: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| AppError::Internal(format!("openbao unseal decode failed: {e}")))?;
        Ok(UnsealProgress {
            sealed: body
                .get("sealed")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(true),
            threshold: body
                .get("t")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(2) as u32,
            progress: body
                .get("progress")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0) as u32,
        })
    }

    /// Reset partial unseal progress (`POST /v1/sys/unseal` with `{"reset": true}`).
    pub async fn reset_unseal_progress(&self) -> AppResult<UnsealProgress> {
        self.ensure_transport_allowed()?;
        let url = format!("{}/v1/sys/unseal", self.addr);
        let resp = self
            .http
            .client()
            .post(&url)
            .json(&serde_json::json!({ "reset": true }))
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("openbao unseal reset failed: {e}")))?;
        if !resp.status().is_success() {
            return Err(AppError::Internal(format!(
                "openbao unseal reset rejected with status {}",
                resp.status().as_u16()
            )));
        }
        let body: serde_json::Value = resp.json().await.unwrap_or(serde_json::Value::Null);
        Ok(UnsealProgress {
            sealed: body
                .get("sealed")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(true),
            threshold: body
                .get("t")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(2) as u32,
            progress: body
                .get("progress")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0) as u32,
        })
    }

    /// Seal OpenBao immediately (`POST /v1/sys/seal`).
    pub async fn seal(&self) -> AppResult<()> {
        self.ensure_transport_allowed()?;
        let url = format!("{}/v1/sys/seal", self.addr);
        let resp = self
            .http
            .client()
            .post(&url)
            .header("X-Vault-Token", self.token.expose())
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("openbao seal failed: {e}")))?;
        if !resp.status().is_success() {
            return Err(AppError::Internal(format!(
                "openbao seal rejected with status {}",
                resp.status().as_u16()
            )));
        }
        Ok(())
    }

    /// Write or partially patch a KV v2 secret (`PATCH` for partial rotation without readback,
    /// falling back to `POST` on `404` first write; enforces CAS conflict reporting on `400`/`409`).
    pub async fn kv2_write_or_patch(
        &self,
        rel_path: &str,
        fields: BTreeMap<String, SecretString>,
        cas: Option<u32>,
    ) -> AppResult<u32> {
        self.ensure_transport_allowed()?;
        let clean = sanitize_path(rel_path)?;
        let url = format!("{}/v1/{}/data/{clean}", self.addr, self.mount);
        let mut data_obj = serde_json::Map::new();
        for (k, v) in &fields {
            data_obj.insert(k.clone(), serde_json::Value::String(v.expose().to_string()));
        }
        let mut body = serde_json::Map::new();
        body.insert("data".to_string(), serde_json::Value::Object(data_obj));
        if let Some(cas_ver) = cas {
            body.insert("options".to_string(), serde_json::json!({ "cas": cas_ver }));
        }
        let payload = serde_json::Value::Object(body);

        // Try RFC 7396 merge-patch first so untouched fields are preserved without KV read permission
        let patch_resp = self
            .http
            .client()
            .patch(&url)
            .header("X-Vault-Token", self.token.expose())
            .header("Content-Type", "application/merge-patch+json")
            .json(&payload)
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("openbao kv2 patch failed: {e}")))?;

        let final_resp = if patch_resp.status().as_u16() == 404 {
            self.http
                .client()
                .post(&url)
                .header("X-Vault-Token", self.token.expose())
                .json(&payload)
                .send()
                .await
                .map_err(|e| AppError::Internal(format!("openbao kv2 write failed: {e}")))?
        } else {
            patch_resp
        };

        let code = final_resp.status().as_u16();
        if code == 400 || code == 409 {
            return Err(AppError::Conflict(format!(
                "openbao kv2 CAS conflict at {clean} (HTTP {code})"
            )));
        }
        if !final_resp.status().is_success() {
            return Err(AppError::Internal(format!(
                "openbao kv2 write rejected with status {code}"
            )));
        }
        let resp_json: serde_json::Value =
            final_resp.json().await.unwrap_or(serde_json::Value::Null);
        let ver = resp_json
            .pointer("/data/version")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(1) as u32;
        Ok(ver)
    }

    /// Read non-secret KV v2 version metadata (`GET /v1/{mount}/metadata/{path}`).
    pub async fn kv2_metadata(&self, rel_path: &str) -> AppResult<KvPathMetadata> {
        self.ensure_transport_allowed()?;
        let clean = sanitize_path(rel_path)?;
        let url = format!("{}/v1/{}/metadata/{clean}", self.addr, self.mount);
        let resp = self
            .http
            .client()
            .get(&url)
            .header("X-Vault-Token", self.token.expose())
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("openbao metadata fetch failed: {e}")))?;
        if resp.status().as_u16() == 404 {
            return Ok(KvPathMetadata {
                current_version: 0,
                max_versions: 5,
                versions: Vec::new(),
            });
        }
        if !resp.status().is_success() {
            return Err(AppError::Internal(format!(
                "openbao metadata rejected with status {}",
                resp.status().as_u16()
            )));
        }
        let body: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| AppError::Internal(format!("openbao metadata decode failed: {e}")))?;
        let current_version = body
            .pointer("/data/current_version")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0) as u32;
        let max_versions = body
            .pointer("/data/max_versions")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(5) as u32;
        let mut versions = Vec::new();
        if let Some(map) = body
            .pointer("/data/versions")
            .and_then(serde_json::Value::as_object)
        {
            for (k, v) in map {
                if let Ok(ver_num) = k.parse::<u32>() {
                    let created_time = v
                        .get("created_time")
                        .and_then(serde_json::Value::as_str)
                        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
                        .map(|d| d.with_timezone(&Utc));
                    let deleted = v
                        .get("deletion_time")
                        .and_then(serde_json::Value::as_str)
                        .is_some_and(|s| !s.is_empty());
                    let destroyed = v
                        .get("destroyed")
                        .and_then(serde_json::Value::as_bool)
                        .unwrap_or(false);
                    versions.push(KvVersionInfo {
                        version: ver_num,
                        created_time,
                        deleted,
                        destroyed,
                    });
                }
            }
        }
        versions.sort_by_key(|v| v.version);
        Ok(KvPathMetadata {
            current_version,
            max_versions,
            versions,
        })
    }

    /// Write-only rollback of a KV v2 path to `target_version` without reading plaintext secrets:
    /// verifies metadata shows `target_version` exists and is not destroyed, undeletes it if
    /// previously soft-deleted, and soft-deletes any active versions strictly newer than
    /// `target_version` so readers immediately resolve `target_version`.
    pub async fn kv2_rollback(&self, rel_path: &str, target_version: u32) -> AppResult<u32> {
        self.ensure_transport_allowed()?;
        let clean = sanitize_path(rel_path)?;
        if target_version == 0 {
            return Err(AppError::Validation(
                "target_version must be >= 1".to_string(),
            ));
        }

        let mut newer_active: Vec<u32> = Vec::new();
        let mut needs_undelete = true;
        if let Ok(meta) = self.kv2_metadata(clean).await
            && !meta.versions.is_empty()
        {
            let target = meta
                .versions
                .iter()
                .find(|v| v.version == target_version)
                .ok_or_else(|| {
                    AppError::NotFound(format!(
                        "version {target_version} does not exist at {clean}"
                    ))
                })?;
            if target.destroyed {
                return Err(AppError::Validation(format!(
                    "version {target_version} at {clean} is permanently destroyed"
                )));
            }
            needs_undelete = target.deleted;
            newer_active = meta
                .versions
                .iter()
                .filter(|v| v.version > target_version && !v.deleted && !v.destroyed)
                .map(|v| v.version)
                .collect();
        }

        if needs_undelete {
            let url = format!("{}/v1/{}/undelete/{clean}", self.addr, self.mount);
            let resp = self
                .http
                .client()
                .post(&url)
                .header("X-Vault-Token", self.token.expose())
                .json(&serde_json::json!({ "versions": [target_version] }))
                .send()
                .await
                .map_err(|e| {
                    AppError::Internal(format!("openbao rollback undelete failed: {e}"))
                })?;
            if !resp.status().is_success() {
                return Err(AppError::Internal(format!(
                    "openbao rollback rejected with status {}",
                    resp.status().as_u16()
                )));
            }
        }

        if !newer_active.is_empty() {
            let del_url = format!("{}/v1/{}/delete/{clean}", self.addr, self.mount);
            let resp = self
                .http
                .client()
                .post(&del_url)
                .header("X-Vault-Token", self.token.expose())
                .json(&serde_json::json!({ "versions": newer_active }))
                .send()
                .await
                .map_err(|e| {
                    AppError::Internal(format!("openbao rollback soft-delete failed: {e}"))
                })?;
            if !resp.status().is_success() {
                return Err(AppError::Internal(format!(
                    "openbao rollback soft-delete rejected with status {}",
                    resp.status().as_u16()
                )));
            }
        }
        Ok(target_version)
    }

    /// Verify non-exportable Transit Ed25519 signer metadata (`GET /v1/transit/keys/{key_name}`).
    /// Never calls `transit/export/*`.
    pub async fn verify_transit_signer(&self, key_name: &str) -> AppResult<TransitKeyMetadata> {
        self.ensure_transport_allowed()?;
        let clean = sanitize_path(key_name)?;
        let url = format!("{}/v1/transit/keys/{clean}", self.addr);
        let resp = self
            .http
            .client()
            .get(&url)
            .header("X-Vault-Token", self.token.expose())
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("openbao transit key check failed: {e}")))?;
        if !resp.status().is_success() {
            return Err(AppError::Internal(format!(
                "openbao transit key {clean} rejected with status {}",
                resp.status().as_u16()
            )));
        }
        let body: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| AppError::Internal(format!("openbao transit key decode failed: {e}")))?;
        let data = body.get("data").unwrap_or(&serde_json::Value::Null);
        let key_type = data
            .get("type")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("ed25519")
            .to_string();
        let latest_version = data
            .get("latest_version")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(1) as u32;
        let exportable = data
            .get("exportable")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
        let latest_key_str = latest_version.to_string();
        let pub_raw = data
            .pointer(&format!("/keys/{latest_key_str}/public_key"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        let fp_short = if pub_raw.is_empty() {
            format!("pub:{key_type}:v{latest_version}")
        } else {
            let hash = blake3::hash(pub_raw.as_bytes()).to_hex();
            format!("pub:{key_type}:{}", &hash[..8])
        };
        Ok(TransitKeyMetadata {
            key_name: clean.to_string(),
            key_type,
            latest_version,
            exportable,
            public_key_fingerprint: fp_short,
        })
    }

    /// Delete KV v2 metadata/versions cleanly (`DELETE /v1/{mount}/metadata/{path}`).
    pub async fn kv2_delete_metadata(&self, rel_path: &str) -> AppResult<()> {
        self.ensure_transport_allowed()?;
        let clean = sanitize_path(rel_path)?;
        let url = format!("{}/v1/{}/metadata/{clean}", self.addr, self.mount);
        let resp = self
            .http
            .client()
            .delete(&url)
            .header("X-Vault-Token", self.token.expose())
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("openbao delete failed: {e}")))?;
        if !resp.status().is_success() && resp.status().as_u16() != 404 {
            return Err(AppError::Internal(format!(
                "openbao delete rejected with status {}",
                resp.status().as_u16()
            )));
        }
        Ok(())
    }

    /// Download raw Raft snapshot bytes strictly into RAM (`GET /v1/sys/storage/raft/snapshot`).
    pub async fn download_raft_snapshot(&self) -> AppResult<Vec<u8>> {
        self.ensure_transport_allowed()?;
        let url = format!("{}/v1/sys/storage/raft/snapshot", self.addr);
        let resp = self
            .http
            .client()
            .get(&url)
            .header("X-Vault-Token", self.token.expose())
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("openbao raft snapshot failed: {e}")))?;
        let status = resp.status().as_u16();
        if status == 400 || status == 501 {
            return Err(AppError::Forbidden(
                "VAULT_DEV_MEMORY_ONLY: Raft snapshots require persistent Raft storage (unavailable in temporary memory mode)."
                    .to_string(),
            ));
        }
        if !resp.status().is_success() {
            return Err(AppError::Internal(format!(
                "openbao raft snapshot rejected with status {status}"
            )));
        }
        resp.bytes()
            .await
            .map(|b| b.to_vec())
            .map_err(|e| AppError::Internal(format!("openbao snapshot read failed: {e}")))
    }

    /// Read live ACL policy HCL (`GET /v1/sys/policies/acl/{name}`).
    pub async fn get_acl_policy(&self, name: &str) -> AppResult<String> {
        self.ensure_transport_allowed()?;
        let clean = sanitize_path(name)?;
        let url = format!("{}/v1/sys/policies/acl/{clean}", self.addr);
        let resp = self
            .http
            .client()
            .get(&url)
            .header("X-Vault-Token", self.token.expose())
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("openbao get policy failed: {e}")))?;
        if resp.status().as_u16() == 404 {
            return Err(AppError::NotFound(format!(
                "openbao acl policy {clean} not found"
            )));
        }
        if !resp.status().is_success() {
            return Err(AppError::Internal(format!(
                "openbao get policy {clean} rejected with status {}",
                resp.status().as_u16()
            )));
        }
        let body: serde_json::Value = resp
            .json()
            .await
            .map_err(|e| AppError::Internal(format!("openbao policy decode failed: {e}")))?;
        Ok(body
            .pointer("/data/policy")
            .or_else(|| body.get("rules"))
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string())
    }

    /// Write/repair an ACL policy HCL (`PUT /v1/sys/policies/acl/{name}`).
    pub async fn put_acl_policy(&self, name: &str, policy_hcl: &str) -> AppResult<()> {
        self.ensure_transport_allowed()?;
        let clean = sanitize_path(name)?;
        let url = format!("{}/v1/sys/policies/acl/{clean}", self.addr);
        let resp = self
            .http
            .client()
            .put(&url)
            .header("X-Vault-Token", self.token.expose())
            .json(&serde_json::json!({ "policy": policy_hcl }))
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("openbao put policy failed: {e}")))?;
        if !resp.status().is_success() {
            return Err(AppError::Internal(format!(
                "openbao put policy {clean} rejected with status {}",
                resp.status().as_u16()
            )));
        }
        Ok(())
    }
}

fn sanitize_path(path: &str) -> AppResult<&str> {
    let rel = path.trim_matches('/');
    if rel.is_empty()
        || rel.contains("..")
        || rel.contains(['?', '#', '\\'])
        || rel.bytes().any(|b| b < 0x20 || b == 0x7f)
    {
        return Err(AppError::Validation("invalid openbao path".to_string()));
    }
    Ok(rel)
}

/// Unit tests.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod tests {
    use super::*;
    use app_config::AppConfig;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn test_pool() -> HttpClientPool {
        HttpClientPool::build(&AppConfig::for_tests()).unwrap()
    }

    #[tokio::test]
    async fn health_codes_501_503_200_dev_mode_and_kv2_patch_cas_conflict() {
        let server = MockServer::start().await;
        let client = OpenBaoAdminClient::new(
            test_pool(),
            server.uri(),
            SecretString::new("s.test-vault-admin-token"),
            "secret".to_string(),
        );

        // 1. 503 Sealed
        Mock::given(method("GET"))
            .and(path("/v1/sys/health"))
            .respond_with(ResponseTemplate::new(503).set_body_json(serde_json::json!({
                "initialized": true,
                "sealed": true,
                "version": "2.7.4",
                "storage_type": "raft"
            })))
            .up_to_n_times(1)
            .mount(&server)
            .await;
        let h_sealed = client.health().await.unwrap();
        assert!(h_sealed.initialized && h_sealed.sealed);
        assert_eq!(h_sealed.storage_mode, StorageMode::PersistentRaft);

        // 2. 501 Uninitialized + LocalDevMemoryOnly detection
        Mock::given(method("GET"))
            .and(path("/v1/sys/health"))
            .respond_with(ResponseTemplate::new(501).set_body_json(serde_json::json!({
                "initialized": false,
                "sealed": true,
                "version": "2.7.4",
                "storage_type": "inmem"
            })))
            .up_to_n_times(1)
            .mount(&server)
            .await;
        let h_uninit = client.health().await.unwrap();
        assert!(!h_uninit.initialized);
        assert_eq!(h_uninit.storage_mode, StorageMode::LocalDevMemoryOnly);

        // 3. 200 Unsealed
        Mock::given(method("GET"))
            .and(path("/v1/sys/health"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "initialized": true,
                "sealed": false,
                "version": "2.7.4",
                "storage_type": "raft"
            })))
            .mount(&server)
            .await;
        let h_ok = client.health().await.unwrap();
        assert!(h_ok.initialized && !h_ok.sealed);

        // 4. KV v2 PATCH success & CAS conflict (400)
        Mock::given(method("PATCH"))
            .and(path("/v1/secret/data/truefill/brokers/dhan"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "data": { "version": 3 }
            })))
            .up_to_n_times(1)
            .mount(&server)
            .await;
        let mut fields = BTreeMap::new();
        fields.insert(
            "api_key".to_string(),
            SecretString::new("dhan-secret-val-9999"),
        );
        let ver = client
            .kv2_write_or_patch("truefill/brokers/dhan", fields.clone(), Some(2))
            .await
            .unwrap();
        assert_eq!(ver, 3);

        Mock::given(method("PATCH"))
            .and(path("/v1/secret/data/truefill/brokers/dhan"))
            .respond_with(ResponseTemplate::new(400).set_body_json(serde_json::json!({
                "errors": ["check-and-set parameter did not match the current version"]
            })))
            .mount(&server)
            .await;
        let cas_err = client
            .kv2_write_or_patch("truefill/brokers/dhan", fields, Some(2))
            .await
            .unwrap_err();
        assert!(matches!(cas_err, AppError::Conflict(_)));

        // 5. seal-status & unseal reset & transit verify & TLS enforcement
        Mock::given(method("GET"))
            .and(path("/v1/sys/seal-status"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "initialized": true,
                "sealed": true,
                "t": 2,
                "n": 3,
                "progress": 1,
                "storage_type": "raft",
                "cluster_name": "truefill-prod"
            })))
            .mount(&server)
            .await;
        let h_ss = client.health().await.unwrap();
        assert_eq!(h_ss.seal_progress, (1, 2));
        assert_eq!(h_ss.total_shares, 3);
        assert_eq!(h_ss.cluster_name.as_deref(), Some("truefill-prod"));

        Mock::given(method("POST"))
            .and(path("/v1/sys/unseal"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "sealed": true,
                "t": 2,
                "progress": 0
            })))
            .mount(&server)
            .await;
        let reset = client.reset_unseal_progress().await.unwrap();
        assert_eq!(reset.progress, 0);

        Mock::given(method("GET"))
            .and(path("/v1/transit/keys/truefill-cert-signer"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "data": {
                    "type": "ed25519",
                    "latest_version": 2,
                    "exportable": false,
                    "keys": { "2": { "public_key": "BASE64_PUB_KEY_TEST==" } }
                }
            })))
            .mount(&server)
            .await;
        let tkey = client
            .verify_transit_signer("truefill-cert-signer")
            .await
            .unwrap();
        assert_eq!(tkey.key_type, "ed25519");
        assert!(!tkey.exportable);
        assert!(tkey.public_key_fingerprint.starts_with("pub:ed25519:"));

        // Production TLS enforcement blocks plain HTTP
        let tls_client = client.clone().with_require_tls(true);
        assert!(matches!(
            tls_client.health().await.unwrap_err(),
            AppError::Config(_)
        ));
    }
}
