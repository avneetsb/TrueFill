//! Durable PostgreSQL 17 repository backing Secret Vault non-secret metadata (`m0026` + `m0034`):
//! - `vault_secret_catalog_meta` (masked previews, field masks, HMAC fingerprints, version history, non-secret metadata)
//! - `vault_lifecycle_events` (append-only immutable audit log)
//! - `vault_snapshot_runs` (encrypted snapshot index & verification timestamps)
//!
//! Uses strictly parameterized SQL via `app_pools::DbPool` (SeaORM `Statement::from_sql_and_values`).
//! Zero plaintext secret material is ever stored in PostgreSQL.

use std::collections::BTreeMap;

use app_core::{AppError, AppResult};
use app_pools::DbPool;
use app_pools::sea_orm::{ConnectionTrait, DatabaseBackend, Statement, Value};
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::admin_client::KvVersionInfo;
use crate::catalog::{CatalogItemDto, FreshnessStatus, SecretDomain, VaultAuditEvent};
use crate::snapshot::SnapshotRunRecord;

/// Non-secret catalog row hydrated from `vault_secret_catalog_meta`.
#[derive(Debug, Clone)]
pub struct DbVaultCatalogRow {
    /// Hydrated non-secret catalog DTO.
    pub item: CatalogItemDto,
    /// Persisted KV v2 version history metadata (zero secret values).
    pub versions: Vec<KvVersionInfo>,
    /// Non-secret ancillary metadata (e.g., Telegram `chat_id`, SMTP `host`).
    pub non_secret_meta: BTreeMap<String, String>,
}

/// Parameterized PostgreSQL repository for Vault non-secret metadata.
#[derive(Clone)]
pub struct VaultPgRepository {
    db: DbPool,
}

fn parse_domain(raw: &str) -> SecretDomain {
    match raw {
        "broker" => SecretDomain::Broker,
        "alerting" => SecretDomain::Alerting,
        "backup" => SecretDomain::Backup,
        "internal" => SecretDomain::Internal,
        "tls" => SecretDomain::Tls,
        _ => SecretDomain::Internal,
    }
}

fn domain_str(d: SecretDomain) -> &'static str {
    match d {
        SecretDomain::Broker => "broker",
        SecretDomain::Alerting => "alerting",
        SecretDomain::Backup => "backup",
        SecretDomain::Internal => "internal",
        SecretDomain::Tls => "tls",
    }
}

fn strip_secret_data_prefix(openbao_path: &str) -> String {
    let trimmed = openbao_path.trim_matches('/');
    trimmed
        .strip_prefix("secret/data/")
        .unwrap_or(trimmed)
        .to_string()
}

fn format_secret_data_path(rel_path: &str) -> String {
    let trimmed = rel_path.trim_matches('/');
    if trimmed.starts_with("secret/data/") {
        trimmed.to_string()
    } else {
        format!("secret/data/{trimmed}")
    }
}

impl VaultPgRepository {
    /// Wrap a pooled [`DbPool`].
    #[must_use]
    pub fn new(db: DbPool) -> Self {
        Self { db }
    }

    /// Load all non-secret catalog metadata rows from `vault_secret_catalog_meta`.
    pub async fn load_catalog_meta(&self) -> AppResult<Vec<DbVaultCatalogRow>> {
        let sql = "SELECT secret_id, domain, display_name, openbao_path, kv_version, \
                   masked_preview, fingerprint_hmac, rotation_interval_days, last_rotated_at, \
                   last_tested_at, last_test_status, is_configured, field_masks, version_history, \
                   non_secret_meta \
                   FROM vault_secret_catalog_meta \
                   ORDER BY secret_id ASC";
        let rows = self
            .db
            .conn()
            .query_all_raw(Statement::from_string(
                DatabaseBackend::Postgres,
                sql.to_string(),
            ))
            .await
            .map_err(|e| {
                AppError::Database(format!("load vault_secret_catalog_meta failed: {e}"))
            })?;

        let now = Utc::now();
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let secret_id: String = row
                .try_get("", "secret_id")
                .map_err(|e| AppError::Database(format!("decode secret_id: {e}")))?;
            let domain_raw: String = row
                .try_get("", "domain")
                .map_err(|e| AppError::Database(format!("decode domain: {e}")))?;
            let display_name: String = row
                .try_get("", "display_name")
                .map_err(|e| AppError::Database(format!("decode display_name: {e}")))?;
            let openbao_path: String = row
                .try_get("", "openbao_path")
                .map_err(|e| AppError::Database(format!("decode openbao_path: {e}")))?;
            let kv_version: i32 = row.try_get("", "kv_version").unwrap_or(0);
            let masked_preview: String = row.try_get("", "masked_preview").unwrap_or_default();
            let fingerprint_hmac: String = row.try_get("", "fingerprint_hmac").unwrap_or_default();
            let rotation_interval_days: i32 =
                row.try_get("", "rotation_interval_days").unwrap_or(90);
            let last_rotated_at: Option<DateTime<Utc>> =
                row.try_get("", "last_rotated_at").ok().flatten();
            let last_tested_at: Option<DateTime<Utc>> =
                row.try_get("", "last_tested_at").ok().flatten();
            let last_test_status: String = row
                .try_get("", "last_test_status")
                .unwrap_or_else(|_| "UNCONFIGURED".to_string());
            let is_configured: bool = row.try_get("", "is_configured").unwrap_or(false);
            let field_masks_json: serde_json::Value = row
                .try_get("", "field_masks")
                .unwrap_or_else(|_| serde_json::json!({}));
            let version_history_json: serde_json::Value = row
                .try_get("", "version_history")
                .unwrap_or_else(|_| serde_json::json!([]));
            let non_secret_meta_json: serde_json::Value = row
                .try_get("", "non_secret_meta")
                .unwrap_or_else(|_| serde_json::json!({}));

            let field_masks: BTreeMap<String, String> =
                serde_json::from_value(field_masks_json).unwrap_or_default();
            let versions: Vec<KvVersionInfo> =
                serde_json::from_value(version_history_json).unwrap_or_default();
            let non_secret_meta: BTreeMap<String, String> =
                serde_json::from_value(non_secret_meta_json).unwrap_or_default();

            let interval_u32 = rotation_interval_days.max(7) as u32;
            let freshness = if is_configured {
                crate::catalog::SecretCatalogService::compute_freshness(
                    true,
                    last_rotated_at,
                    interval_u32,
                    now,
                )
            } else {
                FreshnessStatus::Unconfigured
            };

            out.push(DbVaultCatalogRow {
                item: CatalogItemDto {
                    secret_id,
                    domain: parse_domain(&domain_raw),
                    display_name,
                    openbao_rel_path: strip_secret_data_prefix(&openbao_path),
                    kv_version: kv_version.max(0) as u32,
                    masked_preview,
                    field_masks,
                    fingerprint_hmac,
                    rotation_interval_days: interval_u32,
                    last_rotated_at,
                    last_tested_at,
                    last_test_status,
                    is_configured,
                    freshness,
                    non_secret_meta: non_secret_meta.clone(),
                },
                versions,
                non_secret_meta,
            });
        }
        Ok(out)
    }

    /// Upsert one non-secret catalog metadata entry (masked previews & version timeline only).
    pub async fn upsert_catalog_meta(
        &self,
        item: &CatalogItemDto,
        versions: &[KvVersionInfo],
        non_secret_meta: &BTreeMap<String, String>,
    ) -> AppResult<()> {
        let masked_preview_clamped: String = item.masked_preview.chars().take(16).collect();
        let field_masks_json = serde_json::to_value(&item.field_masks)
            .map_err(|e| AppError::Internal(format!("serialize field_masks: {e}")))?;
        let versions_json = serde_json::to_value(versions)
            .map_err(|e| AppError::Internal(format!("serialize version_history: {e}")))?;
        let non_secret_json = serde_json::to_value(non_secret_meta)
            .map_err(|e| AppError::Internal(format!("serialize non_secret_meta: {e}")))?;

        let sql = r#"
INSERT INTO vault_secret_catalog_meta
    (secret_id, domain, display_name, openbao_path, kv_version, masked_preview,
     fingerprint_hmac, rotation_interval_days, last_rotated_at, last_tested_at,
     last_test_status, is_configured, field_masks, version_history, non_secret_meta, updated_at)
VALUES
    ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, NOW())
ON CONFLICT (secret_id) DO UPDATE SET
    kv_version             = EXCLUDED.kv_version,
    masked_preview         = EXCLUDED.masked_preview,
    fingerprint_hmac       = EXCLUDED.fingerprint_hmac,
    rotation_interval_days = EXCLUDED.rotation_interval_days,
    last_rotated_at        = EXCLUDED.last_rotated_at,
    last_tested_at         = EXCLUDED.last_tested_at,
    last_test_status       = EXCLUDED.last_test_status,
    is_configured          = EXCLUDED.is_configured,
    field_masks            = EXCLUDED.field_masks,
    version_history        = EXCLUDED.version_history,
    non_secret_meta        = EXCLUDED.non_secret_meta,
    updated_at             = NOW()
"#;
        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            sql,
            vec![
                Value::from(item.secret_id.clone()),
                Value::from(domain_str(item.domain).to_string()),
                Value::from(item.display_name.clone()),
                Value::from(format_secret_data_path(&item.openbao_rel_path)),
                Value::from(i32::try_from(item.kv_version).unwrap_or(0)),
                Value::from(masked_preview_clamped),
                Value::from(item.fingerprint_hmac.clone()),
                Value::from(i32::try_from(item.rotation_interval_days.clamp(7, 365)).unwrap_or(90)),
                Value::from(item.last_rotated_at),
                Value::from(item.last_tested_at),
                Value::from(item.last_test_status.clone()),
                Value::from(item.is_configured),
                Value::from(field_masks_json),
                Value::from(versions_json),
                Value::from(non_secret_json),
            ],
        );
        self.db.conn().execute_raw(stmt).await.map_err(|e| {
            AppError::Database(format!("upsert vault_secret_catalog_meta failed: {e}"))
        })?;
        Ok(())
    }

    /// Append a redacted event to immutable `vault_lifecycle_events` returning its generated `event_id`.
    #[allow(clippy::too_many_arguments)]
    pub async fn append_lifecycle_event(
        &self,
        action: &str,
        secret_id: Option<&str>,
        actor_session_id: Option<Uuid>,
        result_code: &str,
        detail_redacted: &str,
        created_at: DateTime<Utc>,
    ) -> AppResult<u64> {
        let sql = r#"
INSERT INTO vault_lifecycle_events
    (action, secret_id, actor_session_id, result_code, detail_redacted, created_at)
VALUES ($1, $2, $3, $4, $5, $6)
RETURNING event_id
"#;
        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            sql,
            vec![
                Value::from(action.to_string()),
                Value::from(secret_id.map(str::to_string)),
                Value::from(actor_session_id),
                Value::from(result_code.to_string()),
                Value::from(detail_redacted.to_string()),
                Value::from(created_at),
            ],
        );
        let row = self
            .db
            .conn()
            .query_one_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("append vault_lifecycle_events failed: {e}")))?
            .ok_or_else(|| {
                AppError::Database("vault_lifecycle_events insert returned no row".to_string())
            })?;
        let event_id: i64 = row
            .try_get("", "event_id")
            .map_err(|e| AppError::Database(format!("decode event_id: {e}")))?;
        Ok(event_id.max(0) as u64)
    }

    /// Query recent redacted `vault_lifecycle_events`, optionally filtered by `action`.
    pub async fn list_lifecycle_events(
        &self,
        limit: i64,
        action_filter: Option<&str>,
    ) -> AppResult<Vec<VaultAuditEvent>> {
        let clamped = limit.clamp(1, 500);
        let stmt = if let Some(action) = action_filter.map(str::trim).filter(|s| !s.is_empty()) {
            Statement::from_sql_and_values(
                DatabaseBackend::Postgres,
                "SELECT event_id, action, secret_id, actor_session_id, result_code, \
                 detail_redacted, created_at \
                 FROM vault_lifecycle_events \
                 WHERE action = $1 \
                 ORDER BY created_at DESC, event_id DESC LIMIT $2",
                vec![Value::from(action.to_string()), Value::from(clamped)],
            )
        } else {
            Statement::from_sql_and_values(
                DatabaseBackend::Postgres,
                "SELECT event_id, action, secret_id, actor_session_id, result_code, \
                 detail_redacted, created_at \
                 FROM vault_lifecycle_events \
                 ORDER BY created_at DESC, event_id DESC LIMIT $1",
                vec![Value::from(clamped)],
            )
        };
        let rows =
            self.db.conn().query_all_raw(stmt).await.map_err(|e| {
                AppError::Database(format!("list vault_lifecycle_events failed: {e}"))
            })?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let event_id: i64 = row.try_get("", "event_id").unwrap_or(0);
            let action: String = row.try_get("", "action").unwrap_or_default();
            let secret_id: Option<String> = row.try_get("", "secret_id").ok().flatten();
            let actor_session_id: Option<Uuid> = row.try_get("", "actor_session_id").ok().flatten();
            let result_code: String = row.try_get("", "result_code").unwrap_or_default();
            let detail_redacted: String = row.try_get("", "detail_redacted").unwrap_or_default();
            let created_at: DateTime<Utc> =
                row.try_get("", "created_at").unwrap_or_else(|_| Utc::now());
            out.push(VaultAuditEvent {
                event_id: event_id.max(0) as u64,
                action,
                secret_id,
                actor_session_id,
                result_code,
                detail_redacted,
                created_at,
            });
        }
        Ok(out)
    }

    /// Record a completed encrypted snapshot run in `vault_snapshot_runs`.
    pub async fn insert_snapshot_run(&self, rec: &SnapshotRunRecord) -> AppResult<()> {
        let sql = r#"
INSERT INTO vault_snapshot_runs
    (snapshot_id, storage_target, file_name, size_bytes, blake3_hex, cipher_algo,
     verified_at, created_at, pruned_count)
VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
ON CONFLICT (file_name) DO NOTHING
"#;
        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            sql,
            vec![
                Value::from(rec.snapshot_id),
                Value::from(rec.storage_target.clone()),
                Value::from(rec.file_name.clone()),
                Value::from(i64::try_from(rec.size_bytes).unwrap_or(0)),
                Value::from(rec.blake3_hex.clone()),
                Value::from(rec.cipher_algo.clone()),
                Value::from(rec.verified_at),
                Value::from(rec.created_at),
                Value::from(i32::try_from(rec.pruned_count).unwrap_or(0)),
            ],
        );
        self.db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("insert vault_snapshot_runs failed: {e}")))?;
        Ok(())
    }

    /// Update `verified_at` for an existing encrypted snapshot run.
    pub async fn mark_snapshot_verified(
        &self,
        snapshot_id: Uuid,
        verified_at: DateTime<Utc>,
    ) -> AppResult<()> {
        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "UPDATE vault_snapshot_runs SET verified_at = $1 WHERE snapshot_id = $2",
            vec![Value::from(verified_at), Value::from(snapshot_id)],
        );
        self.db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("update vault_snapshot_runs failed: {e}")))?;
        Ok(())
    }

    /// List recorded encrypted snapshots newest-first.
    pub async fn list_snapshot_runs(&self, limit: i64) -> AppResult<Vec<SnapshotRunRecord>> {
        let clamped = limit.clamp(1, 200);
        let stmt = Statement::from_sql_and_values(
            DatabaseBackend::Postgres,
            "SELECT snapshot_id, storage_target, file_name, size_bytes, blake3_hex, \
             cipher_algo, verified_at, created_at, pruned_count \
             FROM vault_snapshot_runs \
             ORDER BY created_at DESC LIMIT $1",
            vec![Value::from(clamped)],
        );
        let rows = self
            .db
            .conn()
            .query_all_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("list vault_snapshot_runs failed: {e}")))?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let snapshot_id: Uuid = row
                .try_get("", "snapshot_id")
                .map_err(|e| AppError::Database(format!("decode snapshot_id: {e}")))?;
            let storage_target: String = row.try_get("", "storage_target").unwrap_or_default();
            let file_name: String = row.try_get("", "file_name").unwrap_or_default();
            let size_bytes: i64 = row.try_get("", "size_bytes").unwrap_or(0);
            let blake3_hex: String = row.try_get("", "blake3_hex").unwrap_or_default();
            let cipher_algo: String = row
                .try_get("", "cipher_algo")
                .unwrap_or_else(|_| "xchacha20poly1305".to_string());
            let verified_at: Option<DateTime<Utc>> = row.try_get("", "verified_at").ok().flatten();
            let created_at: DateTime<Utc> =
                row.try_get("", "created_at").unwrap_or_else(|_| Utc::now());
            let pruned_count: i32 = row.try_get("", "pruned_count").unwrap_or(0);
            out.push(SnapshotRunRecord {
                snapshot_id,
                storage_target,
                file_name,
                size_bytes: size_bytes.max(0) as u64,
                blake3_hex,
                cipher_algo,
                verified_at,
                created_at,
                pruned_count: pruned_count.max(0) as usize,
            });
        }
        Ok(out)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn path_and_domain_helpers_normalize_cleanly() {
        assert_eq!(
            strip_secret_data_prefix("secret/data/truefill/brokers/dhan"),
            "truefill/brokers/dhan"
        );
        assert_eq!(
            format_secret_data_path("truefill/brokers/dhan"),
            "secret/data/truefill/brokers/dhan"
        );
        assert_eq!(domain_str(SecretDomain::Broker), "broker");
        assert_eq!(parse_domain("alerting"), SecretDomain::Alerting);
        assert_eq!(parse_domain("tls"), SecretDomain::Tls);
        assert_eq!(parse_domain("unknown"), SecretDomain::Internal);
    }
}
