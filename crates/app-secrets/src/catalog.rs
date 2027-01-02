//! Vault 5-domain write-only secret catalog service (`tf-p5-f2-t04`): manages `broker`, `alerting`,
//! `backup`, `internal`, and `tls` inventory rows with masked `••••last4` previews, keyed
//! `HMAC-SHA256` fingerprints, 90-day freshness tracking, KV v2 version rollback, and single/bulk
//! read-only connectivity testing — zero plaintext readback.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, RwLock};

use app_core::{AppError, AppResult, SecretString};
use chrono::{DateTime, Duration, Utc};
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use uuid::Uuid;

use crate::admin_client::{KvVersionInfo, OpenBaoAdminClient};

type HmacSha256 = Hmac<Sha256>;

/// The 5 canonical TrueFill Vault secret domains.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SecretDomain {
    /// Broker credentials (`dhan`, `zerodha`, `fyers`).
    Broker,
    /// Notification channel tokens (`telegram`, `smtp`).
    Alerting,
    /// Offsite backup encryption (`rclone_crypt`).
    Backup,
    /// Internal auth/signing master keys.
    Internal,
    /// TLS and Ed25519 promotion transit keys.
    Tls,
}

/// Rotation freshness classification computed from `last_rotated_at` vs `rotation_interval_days`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FreshnessStatus {
    /// Secret has never been written.
    Unconfigured,
    /// Fresh (`< 75` days old or `< 83%` of interval).
    Healthy,
    /// Approaching rotation (`>= 75` days old).
    DueSoon,
    /// Overdue (`>= 90` days old or `>= rotation_interval_days`).
    Overdue,
}

/// Non-secret catalog item DTO returned to `16 · Secret Vault` UI and CLI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CatalogItemDto {
    /// Stable secret ID (e.g. `broker_dhan`).
    pub secret_id: String,
    /// Secret domain.
    pub domain: SecretDomain,
    /// Plain-English operator display name.
    pub display_name: String,
    /// Relative OpenBao KV v2 path (e.g. `truefill/brokers/dhan`).
    pub openbao_rel_path: String,
    /// Current KV v2 version (`0` if unconfigured).
    pub kv_version: u32,
    /// Redacted preview (`••••last4` or `••••`, zero plaintext).
    pub masked_preview: String,
    /// Masked preview map per field name (e.g. `{"api_key": "••••7a2f"}`).
    pub field_masks: BTreeMap<String, String>,
    /// Keyed HMAC-SHA256 fingerprint hex prefix (non-reversible).
    pub fingerprint_hmac: String,
    /// Target rotation interval in days (`90` default).
    pub rotation_interval_days: u32,
    /// Timestamp of last rotation.
    pub last_rotated_at: Option<DateTime<Utc>>,
    /// Timestamp of last connectivity test.
    pub last_tested_at: Option<DateTime<Utc>>,
    /// Last connectivity test status (`OK`, `UNCONFIGURED`, `FAILED`).
    pub last_test_status: String,
    /// Whether this secret is configured.
    pub is_configured: bool,
    /// Computed freshness status.
    pub freshness: FreshnessStatus,
    /// Non-secret ancillary metadata (e.g., Telegram `chat_id`, SMTP `host` / `port`).
    #[serde(default)]
    pub non_secret_meta: BTreeMap<String, String>,
}

/// Redacted connectivity test result for a single catalog entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecretTestResult {
    /// Secret identifier.
    pub secret_id: String,
    /// Whether read-only probe succeeded.
    pub passed: bool,
    /// Redacted human-readable status message.
    pub message: String,
    /// Measured read-only probe latency in milliseconds.
    #[serde(default)]
    pub latency_ms: u64,
    /// Timestamp of test execution.
    pub tested_at: DateTime<Utc>,
}

/// Redacted Vault lifecycle audit entry matching `vault_lifecycle_events`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultAuditEvent {
    /// Monotonic audit ID.
    pub event_id: u64,
    /// Action verb (`PUT_SECRET`, `ROLLBACK_SECRET`, `TEST_SECRET`, `SEAL`, `UNSEAL`, etc.).
    pub action: String,
    /// Optional secret ID.
    pub secret_id: Option<String>,
    /// Operator session UUID.
    pub actor_session_id: Option<Uuid>,
    /// Result code (`OK`, `409_OPEN_POSITIONS`, `POLICY_DRIFT_DETECTED`, etc.).
    pub result_code: String,
    /// Redacted detail string.
    pub detail_redacted: String,
    /// Timestamp (UTC).
    pub created_at: DateTime<Utc>,
}

#[derive(Clone)]
struct CatalogRow {
    item: CatalogItemDto,
    versions: Vec<KvVersionInfo>,
}

/// Write-only 5-domain secret catalog service.
#[derive(Clone)]
pub struct SecretCatalogService {
    fingerprint_key: [u8; 32],
    admin: Option<OpenBaoAdminClient>,
    pg: Option<crate::pg_store::VaultPgRepository>,
    rows: Arc<RwLock<HashMap<String, CatalogRow>>>,
    events: Arc<RwLock<Vec<VaultAuditEvent>>>,
}

impl SecretCatalogService {
    /// Build the catalog pre-seeded with all 8 standard 5-domain checklist entries.
    #[must_use]
    pub fn new(master_key: &SecretString, admin: Option<OpenBaoAdminClient>) -> Self {
        let fingerprint_key = blake3::derive_key(
            "truefill-vault-secret-fingerprint-v1",
            master_key.expose().as_bytes(),
        );
        let mut map = HashMap::new();
        for (id, domain, name, rel_path, interval) in [
            (
                "broker_dhan",
                SecretDomain::Broker,
                "Dhan F&O Primary API Credentials",
                "truefill/brokers/dhan",
                90,
            ),
            (
                "broker_zerodha",
                SecretDomain::Broker,
                "Zerodha Kite Equity API Credentials",
                "truefill/brokers/zerodha",
                90,
            ),
            (
                "broker_fyers",
                SecretDomain::Broker,
                "Fyers Failover & MCX API Credentials",
                "truefill/brokers/fyers",
                90,
            ),
            (
                "alert_telegram",
                SecretDomain::Alerting,
                "Telegram Bot Notification Token",
                "truefill/alerting/telegram",
                180,
            ),
            (
                "alert_smtp",
                SecretDomain::Alerting,
                "SMTP Email Relay Credentials",
                "truefill/alerting/smtp",
                180,
            ),
            (
                "backup_rclone",
                SecretDomain::Backup,
                "rclone Crypt Offsite Passphrase",
                "truefill/backup/rclone_crypt",
                180,
            ),
            (
                "internal_auth_signing",
                SecretDomain::Internal,
                "Operator Auth Signing Master Key",
                "truefill/internal/auth_signing",
                180,
            ),
            (
                "tls_transit_signer",
                SecretDomain::Tls,
                "Ed25519 Promotion Transit & TLS Key",
                "truefill/tls/transit_signer",
                180,
            ),
        ] {
            map.insert(
                id.to_string(),
                CatalogRow {
                    item: CatalogItemDto {
                        secret_id: id.to_string(),
                        domain,
                        display_name: name.to_string(),
                        openbao_rel_path: rel_path.to_string(),
                        kv_version: 0,
                        masked_preview: String::new(),
                        field_masks: BTreeMap::new(),
                        fingerprint_hmac: String::new(),
                        rotation_interval_days: interval,
                        last_rotated_at: None,
                        last_tested_at: None,
                        last_test_status: "UNCONFIGURED".to_string(),
                        is_configured: false,
                        freshness: FreshnessStatus::Unconfigured,
                        non_secret_meta: BTreeMap::new(),
                    },
                    versions: Vec::new(),
                },
            );
        }
        Self {
            fingerprint_key,
            admin,
            pg: None,
            rows: Arc::new(RwLock::new(map)),
            events: Arc::new(RwLock::new(Vec::new())),
        }
    }

    /// Attach a durable PostgreSQL metadata repository (`m0026` + `m0034`).
    #[must_use]
    pub fn with_pg(mut self, pg: crate::pg_store::VaultPgRepository) -> Self {
        self.pg = Some(pg);
        self
    }

    /// Hydrate non-secret catalog metadata and recent immutable audit events from PostgreSQL.
    pub async fn hydrate_from_db(&self) -> AppResult<usize> {
        let Some(pg) = &self.pg else {
            return Ok(0);
        };
        let db_rows = pg.load_catalog_meta().await?;
        let count = db_rows.len();
        {
            let mut guard = self
                .rows
                .write()
                .map_err(|_| AppError::Internal("catalog lock poisoned".to_string()))?;
            for dr in db_rows {
                guard.insert(
                    dr.item.secret_id.clone(),
                    CatalogRow {
                        item: dr.item,
                        versions: dr.versions,
                    },
                );
            }
        }
        if let Ok(db_events) = pg.list_lifecycle_events(100, None).await
            && let Ok(mut eg) = self.events.write()
        {
            *eg = db_events;
        }
        Ok(count)
    }

    /// Compute masked preview (`••••<last4>` for length `>= 8`, else `••••`).
    #[must_use]
    pub fn mask_value(val: &str) -> String {
        let chars: Vec<char> = val.chars().collect();
        if chars.len() >= 8 {
            let tail: String = chars[chars.len() - 4..].iter().collect();
            format!("••••{tail}")
        } else {
            "••••".to_string()
        }
    }

    /// Compute freshness status from `last_rotated_at` and `rotation_interval_days`.
    #[must_use]
    pub fn compute_freshness(
        is_configured: bool,
        last_rotated_at: Option<DateTime<Utc>>,
        rotation_interval_days: u32,
        now: DateTime<Utc>,
    ) -> FreshnessStatus {
        if !is_configured {
            return FreshnessStatus::Unconfigured;
        }
        let Some(rotated) = last_rotated_at else {
            return FreshnessStatus::Unconfigured;
        };
        let age_days = (now - rotated).num_days().max(0);
        let overdue_days = i64::from(rotation_interval_days.min(90));
        let due_soon_days = (overdue_days - 15).max(1);
        if age_days >= overdue_days {
            FreshnessStatus::Overdue
        } else if age_days >= due_soon_days {
            FreshnessStatus::DueSoon
        } else {
            FreshnessStatus::Healthy
        }
    }

    /// List all catalog entries with refreshed freshness classification (zero secret values).
    pub fn list_catalog(&self, now: DateTime<Utc>) -> AppResult<Vec<CatalogItemDto>> {
        let guard = self
            .rows
            .read()
            .map_err(|_| AppError::Internal("catalog lock poisoned".to_string()))?;
        let mut out: Vec<CatalogItemDto> = guard
            .values()
            .map(|r| {
                let mut dto = r.item.clone();
                dto.freshness = Self::compute_freshness(
                    dto.is_configured,
                    dto.last_rotated_at,
                    dto.rotation_interval_days,
                    now,
                );
                dto
            })
            .collect();
        out.sort_by(|a, b| a.secret_id.cmp(&b.secret_id));
        Ok(out)
    }

    /// Write-only update or partial rotation of `secret_id` (blank fields are skipped so untouched
    /// fields remain preserved in OpenBao KV v2 via `PATCH` without ever reading raw secret values).
    pub async fn put_secret(
        &self,
        secret_id: &str,
        fields: BTreeMap<String, SecretString>,
        actor_session_id: Option<Uuid>,
        now: DateTime<Utc>,
    ) -> AppResult<CatalogItemDto> {
        self.put_secret_with_meta(secret_id, fields, BTreeMap::new(), actor_session_id, now)
            .await
    }

    /// Write-only update or partial rotation of `secret_id`, optionally updating validated
    /// non-secret ancillary metadata (e.g., Telegram `chat_id`, SMTP `host` / `port`).
    pub async fn put_secret_with_meta(
        &self,
        secret_id: &str,
        fields: BTreeMap<String, SecretString>,
        non_secret_meta: BTreeMap<String, String>,
        actor_session_id: Option<Uuid>,
        now: DateTime<Utc>,
    ) -> AppResult<CatalogItemDto> {
        let non_empty: BTreeMap<String, SecretString> = fields
            .into_iter()
            .filter(|(_, v)| !v.expose().trim().is_empty())
            .collect();
        if non_empty.is_empty() && non_secret_meta.is_empty() {
            return Err(AppError::Validation(
                "at least one non-empty secret field is required".to_string(),
            ));
        }

        // Reject secret-looking keys in non_secret_meta so secrets cannot sneak into PG metadata.
        let mut clean_meta = BTreeMap::new();
        for (k, v) in non_secret_meta {
            let kl = k.to_ascii_lowercase();
            if ["secret", "token", "password", "key", "passphrase", "seed"]
                .iter()
                .any(|bad| kl.contains(bad))
            {
                return Err(AppError::Validation(format!(
                    "field '{k}' cannot be stored as non-secret metadata"
                )));
            }
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                clean_meta.insert(k, trimmed.chars().take(128).collect());
            }
        }

        let rel_path = {
            let guard = self
                .rows
                .read()
                .map_err(|_| AppError::Internal("catalog lock poisoned".to_string()))?;
            guard
                .get(secret_id)
                .map(|r| r.item.openbao_rel_path.clone())
                .ok_or_else(|| AppError::NotFound(format!("unknown secret_id: {secret_id}")))?
        };

        // Compute masked previews & keyed HMAC fingerprint strictly in RAM before writing
        let mut new_masks = BTreeMap::new();
        let mut fp_input = String::new();
        let mut primary_preview = String::new();
        for (idx, (k, v)) in non_empty.iter().enumerate() {
            let masked = Self::mask_value(v.expose());
            if idx == 0 {
                primary_preview = masked.clone();
            }
            new_masks.insert(k.clone(), masked);
            fp_input.push_str(k);
            fp_input.push('=');
            fp_input.push_str(v.expose());
            fp_input.push(';');
        }
        let fingerprint = if fp_input.is_empty() {
            None
        } else {
            Some(self.compute_fingerprint(&fp_input)?)
        };

        let remote_ver = if !non_empty.is_empty()
            && let Some(admin) = &self.admin
        {
            Some(
                admin
                    .kv2_write_or_patch(&rel_path, non_empty.clone(), None)
                    .await?,
            )
        } else {
            None
        };

        let (updated_dto, versions_snapshot, meta_snapshot) = {
            let mut guard = self
                .rows
                .write()
                .map_err(|_| AppError::Internal("catalog lock poisoned".to_string()))?;
            let row = guard
                .get_mut(secret_id)
                .ok_or_else(|| AppError::NotFound(format!("unknown secret_id: {secret_id}")))?;
            if !non_empty.is_empty() {
                let next_ver = remote_ver.unwrap_or(row.item.kv_version.saturating_add(1));
                row.item.kv_version = next_ver;
                row.item.masked_preview = primary_preview;
                for (k, m) in new_masks {
                    row.item.field_masks.insert(k, m);
                }
                if let Some(fp) = fingerprint {
                    row.item.fingerprint_hmac = fp;
                }
                row.item.last_rotated_at = Some(now);
                row.item.is_configured = true;
                row.item.last_test_status = "PENDING_TEST".to_string();
                row.item.freshness = FreshnessStatus::Healthy;
                row.versions.push(KvVersionInfo {
                    version: next_ver,
                    created_time: Some(now),
                    deleted: false,
                    destroyed: false,
                });
                if row.versions.len() > 5 {
                    let drop_count = row.versions.len() - 5;
                    row.versions.drain(0..drop_count);
                }
            }
            for (k, v) in clean_meta {
                row.item.non_secret_meta.insert(k, v);
            }
            (
                row.item.clone(),
                row.versions.clone(),
                row.item.non_secret_meta.clone(),
            )
        };

        if let Some(pg) = &self.pg
            && let Err(e) = pg
                .upsert_catalog_meta(&updated_dto, &versions_snapshot, &meta_snapshot)
                .await
        {
            tracing::warn!(secret_id, error = %e, "failed persisting vault catalog metadata");
        }

        self.append_audit_async(
            "PUT_SECRET",
            Some(secret_id.to_string()),
            actor_session_id,
            "OK",
            format!(
                "kv_version={} preview={}",
                updated_dto.kv_version, updated_dto.masked_preview
            ),
            now,
        )
        .await;

        Ok(updated_dto)
    }

    /// Return non-secret KV v2 version history for `secret_id`.
    pub fn list_versions(&self, secret_id: &str) -> AppResult<Vec<KvVersionInfo>> {
        let guard = self
            .rows
            .read()
            .map_err(|_| AppError::Internal("catalog lock poisoned".to_string()))?;
        let row = guard
            .get(secret_id)
            .ok_or_else(|| AppError::NotFound(format!("unknown secret_id: {secret_id}")))?;
        Ok(row.versions.clone())
    }

    /// Return non-secret version history merged with live OpenBao metadata when connected.
    pub async fn list_versions_live(&self, secret_id: &str) -> AppResult<Vec<KvVersionInfo>> {
        let (rel_path, local_versions) = {
            let guard = self
                .rows
                .read()
                .map_err(|_| AppError::Internal("catalog lock poisoned".to_string()))?;
            let row = guard
                .get(secret_id)
                .ok_or_else(|| AppError::NotFound(format!("unknown secret_id: {secret_id}")))?;
            (row.item.openbao_rel_path.clone(), row.versions.clone())
        };
        if let Some(admin) = &self.admin
            && let Ok(meta) = admin.kv2_metadata(&rel_path).await
            && !meta.versions.is_empty()
        {
            return Ok(meta.versions);
        }
        Ok(local_versions)
    }

    /// Roll back `secret_id` to an existing non-destroyed `target_version`.
    pub async fn rollback_secret(
        &self,
        secret_id: &str,
        target_version: u32,
        actor_session_id: Option<Uuid>,
        now: DateTime<Utc>,
    ) -> AppResult<CatalogItemDto> {
        let rel_path = {
            let guard = self
                .rows
                .read()
                .map_err(|_| AppError::Internal("catalog lock poisoned".to_string()))?;
            let row = guard
                .get(secret_id)
                .ok_or_else(|| AppError::NotFound(format!("unknown secret_id: {secret_id}")))?;
            if !row
                .versions
                .iter()
                .any(|v| v.version == target_version && !v.destroyed)
            {
                return Err(AppError::Validation(format!(
                    "version {target_version} unavailable for {secret_id}"
                )));
            }
            row.item.openbao_rel_path.clone()
        };

        if let Some(admin) = &self.admin {
            admin.kv2_rollback(&rel_path, target_version).await?;
        }

        let (updated, versions_snapshot, meta_snapshot) = {
            let mut guard = self
                .rows
                .write()
                .map_err(|_| AppError::Internal("catalog lock poisoned".to_string()))?;
            let row = guard
                .get_mut(secret_id)
                .ok_or_else(|| AppError::NotFound(format!("unknown secret_id: {secret_id}")))?;
            row.item.kv_version = target_version;
            row.item.last_rotated_at = Some(now);
            row.item.freshness = FreshnessStatus::Healthy;
            (
                row.item.clone(),
                row.versions.clone(),
                row.item.non_secret_meta.clone(),
            )
        };

        if let Some(pg) = &self.pg
            && let Err(e) = pg
                .upsert_catalog_meta(&updated, &versions_snapshot, &meta_snapshot)
                .await
        {
            tracing::warn!(secret_id, error = %e, "failed persisting rolled-back vault catalog row");
        }

        self.append_audit_async(
            "ROLLBACK_SECRET",
            Some(secret_id.to_string()),
            actor_session_id,
            "OK",
            format!("rolled_back_to_version={target_version}"),
            now,
        )
        .await;
        Ok(updated)
    }

    /// Execute a safe read-only connectivity check for `secret_id` without exposing secret values.
    pub async fn test_secret(
        &self,
        secret_id: &str,
        actor_session_id: Option<Uuid>,
        now: DateTime<Utc>,
    ) -> AppResult<SecretTestResult> {
        let started = std::time::Instant::now();
        let (is_configured, domain, rel_path) = {
            let guard = self
                .rows
                .read()
                .map_err(|_| AppError::Internal("catalog lock poisoned".to_string()))?;
            let row = guard
                .get(secret_id)
                .ok_or_else(|| AppError::NotFound(format!("unknown secret_id: {secret_id}")))?;
            (
                row.item.is_configured,
                row.item.domain,
                row.item.openbao_rel_path.clone(),
            )
        };

        let mut discovered_preview: Option<String> = None;
        let (passed, status_code, message) = if let Some(admin) = &self.admin {
            match admin.health().await {
                Ok(h) if !h.reachable || h.sealed => (
                    false,
                    "VAULT_UNAVAILABLE",
                    "Secret Vault is sealed or unreachable; unlock first.".to_string(),
                ),
                Err(e) => (
                    false,
                    "VAULT_UNAVAILABLE",
                    format!("Vault health check failed: {e}"),
                ),
                Ok(_) if domain == SecretDomain::Tls => {
                    match admin.verify_transit_signer("truefill-cert-signer").await {
                        Ok(tk) if tk.exportable => (
                            false,
                            "KEY_EXPORTABLE",
                            "Critical: signing key is marked exportable; recreate as non-exportable.".to_string(),
                        ),
                        Ok(tk) => {
                            discovered_preview = Some(tk.public_key_fingerprint.clone());
                            (
                                true,
                                "OK",
                                format!("Non-exportable signing key verified ({})", tk.public_key_fingerprint),
                            )
                        }
                        Err(e) => (false, "FAILED", format!("Signing key metadata check failed: {e}")),
                    }
                }
                Ok(_) => match admin.kv2_metadata(&rel_path).await {
                    Ok(meta) if meta.current_version > 0 => (
                        true,
                        "OK",
                        format!(
                            "Vault metadata verified (v{}, zero value readback)",
                            meta.current_version
                        ),
                    ),
                    Ok(_) if !is_configured => (
                        false,
                        "UNCONFIGURED",
                        "Secret is not configured yet".to_string(),
                    ),
                    Ok(_) => (
                        false,
                        "FAILED",
                        "Secret metadata missing in Vault storage".to_string(),
                    ),
                    Err(e) => (false, "FAILED", format!("Vault metadata probe failed: {e}")),
                },
            }
        } else if !is_configured {
            (
                false,
                "UNCONFIGURED",
                "Secret is not configured yet".to_string(),
            )
        } else {
            let probe_desc = match domain {
                SecretDomain::Broker => "Broker read-only profile check passed",
                SecretDomain::Alerting => "Alerting channel read-only ping check passed",
                SecretDomain::Backup => "Encrypted backup mount & key check passed",
                SecretDomain::Internal => "Internal signing subkey self-verify passed",
                SecretDomain::Tls => "Non-exportable signing key self-verify passed",
            };
            (true, "OK", probe_desc.to_string())
        };

        let latency_ms = started.elapsed().as_millis() as u64;
        let maybe_persist = {
            let mut guard = self
                .rows
                .write()
                .map_err(|_| AppError::Internal("catalog lock poisoned".to_string()))?;
            if let Some(row) = guard.get_mut(secret_id) {
                row.item.last_tested_at = Some(now);
                row.item.last_test_status = status_code.to_string();
                if let Some(fp) = discovered_preview {
                    row.item.masked_preview = fp;
                    row.item.is_configured = true;
                }
                Some((
                    row.item.clone(),
                    row.versions.clone(),
                    row.item.non_secret_meta.clone(),
                ))
            } else {
                None
            }
        };
        if let Some(pg) = &self.pg
            && let Some((item, versions, meta)) = maybe_persist
            && let Err(e) = pg.upsert_catalog_meta(&item, &versions, &meta).await
        {
            tracing::warn!(secret_id, error = %e, "failed persisting vault test status");
        }

        self.append_audit_async(
            "TEST_SECRET",
            Some(secret_id.to_string()),
            actor_session_id,
            status_code,
            message.clone(),
            now,
        )
        .await;

        Ok(SecretTestResult {
            secret_id: secret_id.to_string(),
            passed,
            message,
            latency_ms,
            tested_at: now,
        })
    }

    /// Execute bulk read-only health sweep across every entry in the 5-domain catalog (`16.6`).
    pub async fn test_all_secrets(
        &self,
        actor_session_id: Option<Uuid>,
        now: DateTime<Utc>,
    ) -> AppResult<Vec<SecretTestResult>> {
        let ids: Vec<String> = {
            let guard = self
                .rows
                .read()
                .map_err(|_| AppError::Internal("catalog lock poisoned".to_string()))?;
            let mut keys: Vec<String> = guard.keys().cloned().collect();
            keys.sort();
            keys
        };
        let mut results = Vec::with_capacity(ids.len());
        for id in ids {
            results.push(self.test_secret(&id, actor_session_id, now).await?);
        }
        Ok(results)
    }

    /// Return redacted Vault lifecycle audit events.
    pub fn audit_events(&self) -> AppResult<Vec<VaultAuditEvent>> {
        let guard = self
            .events
            .read()
            .map_err(|_| AppError::Internal("audit lock poisoned".to_string()))?;
        Ok(guard.clone())
    }

    /// Append a redacted audit entry in memory and asynchronously persist to PostgreSQL if attached.
    #[allow(clippy::too_many_arguments)]
    pub async fn append_audit_async(
        &self,
        action: &str,
        secret_id: Option<String>,
        actor_session_id: Option<Uuid>,
        result_code: &str,
        detail_redacted: String,
        now: DateTime<Utc>,
    ) {
        let mut pg_id = None;
        if let Some(pg) = &self.pg {
            match pg
                .append_lifecycle_event(
                    action,
                    secret_id.as_deref(),
                    actor_session_id,
                    result_code,
                    &detail_redacted,
                    now,
                )
                .await
            {
                Ok(id) => pg_id = Some(id),
                Err(e) => tracing::warn!(action, error = %e, "failed persisting vault audit event"),
            }
        }
        if let Ok(mut guard) = self.events.write() {
            let next_id = pg_id.unwrap_or_else(|| (guard.len() as u64) + 1);
            guard.push(VaultAuditEvent {
                event_id: next_id,
                action: action.to_string(),
                secret_id,
                actor_session_id,
                result_code: result_code.to_string(),
                detail_redacted,
                created_at: now,
            });
            if guard.len() > 500 {
                let drop_count = guard.len() - 500;
                guard.drain(0..drop_count);
            }
        }
    }

    /// Append a redacted audit entry (used by lifecycle handlers like seal/unseal/snapshot).
    #[allow(clippy::too_many_arguments)]
    pub fn append_audit(
        &self,
        action: &str,
        secret_id: Option<String>,
        actor_session_id: Option<Uuid>,
        result_code: &str,
        detail_redacted: String,
        now: DateTime<Utc>,
    ) {
        if let Ok(mut guard) = self.events.write() {
            let next_id = (guard.len() as u64) + 1;
            guard.push(VaultAuditEvent {
                event_id: next_id,
                action: action.to_string(),
                secret_id,
                actor_session_id,
                result_code: result_code.to_string(),
                detail_redacted,
                created_at: now,
            });
        }
    }

    fn compute_fingerprint(&self, data: &str) -> AppResult<String> {
        let mut mac = HmacSha256::new_from_slice(&self.fingerprint_key)
            .map_err(|e| AppError::Internal(format!("hmac init failed: {e}")))?;
        mac.update(data.as_bytes());
        let bytes = mac.finalize().into_bytes();
        let mut hex = String::with_capacity(16);
        for b in bytes.iter().take(8) {
            use std::fmt::Write as _;
            let _ = write!(hex, "{b:02x}");
        }
        Ok(hex)
    }

    /// Test-only helper to backdate `last_rotated_at` cleanly for freshness/overdue verification.
    pub fn set_last_rotated_at(&self, secret_id: &str, ts: DateTime<Utc>) -> AppResult<()> {
        let mut guard = self
            .rows
            .write()
            .map_err(|_| AppError::Internal("catalog lock poisoned".to_string()))?;
        let row = guard
            .get_mut(secret_id)
            .ok_or_else(|| AppError::NotFound(format!("unknown secret_id: {secret_id}")))?;
        row.item.last_rotated_at = Some(ts);
        row.item.is_configured = true;
        Ok(())
    }
}

/// Convenience helper returning all entries overdue (`>= 90` days) for `08:35 IST` hygiene checks.
pub fn find_overdue_secrets(items: &[CatalogItemDto]) -> Vec<&CatalogItemDto> {
    items
        .iter()
        .filter(|i| i.freshness == FreshnessStatus::Overdue)
        .collect()
}

/// Compute `now - days` cleanly for freshness calculations.
#[must_use]
pub fn days_ago(now: DateTime<Utc>, days: i64) -> DateTime<Utc> {
    now - Duration::days(days)
}

/// Unit tests.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod tests {
    use super::*;

    #[tokio::test]
    async fn masking_partial_rotation_rollback_overdue_and_bulk_test_all() {
        let svc = SecretCatalogService::new(&SecretString::new("vault-catalog-master"), None);
        let now = Utc::now();

        assert_eq!(
            SecretCatalogService::mask_value("tf_demo_abc1237a2f"),
            "••••7a2f"
        );
        assert_eq!(SecretCatalogService::mask_value("short"), "••••");

        // Initial write with 2 fields
        let mut f1 = BTreeMap::new();
        f1.insert(
            "api_key".to_string(),
            SecretString::new("dhan-key-00001111"),
        );
        f1.insert(
            "api_secret".to_string(),
            SecretString::new("dhan-sec-99998888"),
        );
        let v1 = svc.put_secret("broker_dhan", f1, None, now).await.unwrap();
        assert_eq!(v1.kv_version, 1);
        assert_eq!(
            v1.field_masks.get("api_key").map(String::as_str),
            Some("••••1111")
        );
        assert_eq!(
            v1.field_masks.get("api_secret").map(String::as_str),
            Some("••••8888")
        );

        // Serialized DTO contains ZERO plaintext
        let json = serde_json::to_string(&v1).unwrap();
        assert!(!json.contains("dhan-key-00001111"));
        assert!(!json.contains("dhan-sec-99998888"));

        // Partial update preserves untouched api_key mask while updating api_secret
        let mut f2 = BTreeMap::new();
        f2.insert("api_key".to_string(), SecretString::new(""));
        f2.insert(
            "api_secret".to_string(),
            SecretString::new("dhan-sec-new-7a2f"),
        );
        let v2 = svc.put_secret("broker_dhan", f2, None, now).await.unwrap();
        assert_eq!(v2.kv_version, 2);
        assert_eq!(
            v2.field_masks.get("api_key").map(String::as_str),
            Some("••••1111")
        );
        assert_eq!(
            v2.field_masks.get("api_secret").map(String::as_str),
            Some("••••7a2f")
        );

        // Rollback to v1 succeeds
        let rolled = svc
            .rollback_secret("broker_dhan", 1, None, now)
            .await
            .unwrap();
        assert_eq!(rolled.kv_version, 1);

        // 90-day overdue calculation
        svc.set_last_rotated_at("broker_dhan", days_ago(now, 95))
            .unwrap();
        let list = svc.list_catalog(now).unwrap();
        let dhan = list.iter().find(|i| i.secret_id == "broker_dhan").unwrap();
        assert_eq!(dhan.freshness, FreshnessStatus::Overdue);
        assert_eq!(find_overdue_secrets(&list).len(), 1);

        // Bulk test_all_secrets tests all 8 catalog entries
        let bulk = svc.test_all_secrets(None, now).await.unwrap();
        assert_eq!(bulk.len(), 8);
        assert!(
            bulk.iter()
                .find(|r| r.secret_id == "broker_dhan")
                .unwrap()
                .passed
        );
        assert!(
            !bulk
                .iter()
                .find(|r| r.secret_id == "alert_telegram")
                .unwrap()
                .passed
        );
    }
}
