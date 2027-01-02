//! Durable PostgreSQL 17 repository backing `m0027` observability metadata tables:
//! - `monitor_saved_views`
//! - `monitor_incident_bookmarks`
//! - `monitor_storage_audits`
//!
//! Zero raw log lines or raw metric timeseries are ever stored in PostgreSQL.

use app_core::{AppError, AppResult};
use app_pools::DbPool;
use app_pools::sea_orm::{ConnectionTrait, Statement};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::support_bundle::StorageBudgetDto;

/// Persisted `monitor_saved_views` row.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SavedMonitorViewRecord {
    /// View UUID.
    pub view_id: Uuid,
    /// Operator title (`1..=120` chars).
    pub title: String,
    /// Filter JSON payload.
    pub filter_json: serde_json::Value,
    /// Creation timestamp (UTC).
    pub created_at: DateTime<Utc>,
}

/// Persisted `monitor_incident_bookmarks` row.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IncidentBookmarkRecord {
    /// Bookmark UUID.
    pub bookmark_id: Uuid,
    /// Bookmark kind (`log_filter`, `trace_id`, `metric_window`).
    pub kind: String,
    /// Operator title (`1..=160` chars).
    pub title: String,
    /// Query payload JSON.
    pub query_json: serde_json::Value,
    /// Investigation note.
    pub note: String,
    /// Creation timestamp (UTC).
    pub created_at: DateTime<Utc>,
}

/// Persisted `monitor_storage_audits` row.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageAuditRecord {
    /// Audit sequence ID.
    pub audit_id: i64,
    /// Prometheus TSDB bytes.
    pub prometheus_bytes: i64,
    /// NATS `TF_LOGS` stream bytes.
    pub nats_tf_logs_bytes: i64,
    /// Zstd-19 rolling archive bytes.
    pub zstd_archive_bytes: i64,
    /// Tempo blocks bytes.
    pub tempo_bytes: i64,
    /// Sum of all 4 buckets.
    pub total_bytes: i64,
    /// Combined hard cap (`1_374_389_534`).
    pub cap_bytes: i64,
    /// True iff `total_bytes <= cap_bytes`.
    pub within_cap: bool,
    /// Audit timestamp (UTC).
    pub audited_at: DateTime<Utc>,
}

/// Parameterized SeaORM repository for `m0027` metadata tables.
#[derive(Clone)]
pub struct MonitorPgRepository {
    db: DbPool,
}

impl MonitorPgRepository {
    /// Wrap a pooled [`DbPool`].
    #[must_use]
    pub const fn new(db: DbPool) -> Self {
        Self { db }
    }

    /// List saved filter views ordered newest-first.
    pub async fn list_saved_views(&self) -> AppResult<Vec<SavedMonitorViewRecord>> {
        let backend = self.db.conn().get_database_backend();
        let rows = self
            .db
            .conn()
            .query_all_raw(Statement::from_string(
                backend,
                "SELECT view_id, title, filter_json, created_at \
                 FROM monitor_saved_views ORDER BY created_at DESC LIMIT 200"
                    .to_string(),
            ))
            .await
            .map_err(|e| AppError::Database(format!("list monitor_saved_views failed: {e}")))?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            out.push(SavedMonitorViewRecord {
                view_id: row
                    .try_get("", "view_id")
                    .map_err(|e| AppError::Database(format!("decode view_id: {e}")))?,
                title: row
                    .try_get("", "title")
                    .map_err(|e| AppError::Database(format!("decode title: {e}")))?,
                filter_json: row
                    .try_get("", "filter_json")
                    .unwrap_or_else(|_| serde_json::json!({})),
                created_at: row.try_get("", "created_at").unwrap_or_else(|_| Utc::now()),
            });
        }
        Ok(out)
    }

    /// Persist a new saved filter view.
    pub async fn insert_saved_view(&self, rec: &SavedMonitorViewRecord) -> AppResult<()> {
        let backend = self.db.conn().get_database_backend();
        self.db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                backend,
                "INSERT INTO monitor_saved_views (view_id, title, filter_json, created_at) \
                 VALUES ($1, $2, $3, $4)",
                [
                    rec.view_id.into(),
                    rec.title.clone().into(),
                    rec.filter_json.clone().into(),
                    rec.created_at.into(),
                ],
            ))
            .await
            .map_err(|e| AppError::Database(format!("insert monitor_saved_views failed: {e}")))?;
        Ok(())
    }

    /// Delete a saved filter view by UUID; returns `true` if a row was deleted.
    pub async fn delete_saved_view(&self, view_id: Uuid) -> AppResult<bool> {
        let backend = self.db.conn().get_database_backend();
        let res = self
            .db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                backend,
                "DELETE FROM monitor_saved_views WHERE view_id = $1",
                [view_id.into()],
            ))
            .await
            .map_err(|e| AppError::Database(format!("delete monitor_saved_views failed: {e}")))?;
        Ok(res.rows_affected() > 0)
    }

    /// List incident investigation bookmarks ordered newest-first.
    pub async fn list_bookmarks(&self) -> AppResult<Vec<IncidentBookmarkRecord>> {
        let backend = self.db.conn().get_database_backend();
        let rows = self
            .db
            .conn()
            .query_all_raw(Statement::from_string(
                backend,
                "SELECT bookmark_id, kind, title, query_json, note, created_at \
                 FROM monitor_incident_bookmarks ORDER BY created_at DESC LIMIT 200"
                    .to_string(),
            ))
            .await
            .map_err(|e| {
                AppError::Database(format!("list monitor_incident_bookmarks failed: {e}"))
            })?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            out.push(IncidentBookmarkRecord {
                bookmark_id: row
                    .try_get("", "bookmark_id")
                    .map_err(|e| AppError::Database(format!("decode bookmark_id: {e}")))?,
                kind: row
                    .try_get("", "kind")
                    .map_err(|e| AppError::Database(format!("decode kind: {e}")))?,
                title: row
                    .try_get("", "title")
                    .map_err(|e| AppError::Database(format!("decode title: {e}")))?,
                query_json: row
                    .try_get("", "query_json")
                    .unwrap_or_else(|_| serde_json::json!({})),
                note: row.try_get("", "note").unwrap_or_default(),
                created_at: row.try_get("", "created_at").unwrap_or_else(|_| Utc::now()),
            });
        }
        Ok(out)
    }

    /// Persist a new incident bookmark.
    pub async fn insert_bookmark(&self, rec: &IncidentBookmarkRecord) -> AppResult<()> {
        let backend = self.db.conn().get_database_backend();
        self.db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                backend,
                "INSERT INTO monitor_incident_bookmarks \
                 (bookmark_id, kind, title, query_json, note, created_at) \
                 VALUES ($1, $2, $3, $4, $5, $6)",
                [
                    rec.bookmark_id.into(),
                    rec.kind.clone().into(),
                    rec.title.clone().into(),
                    rec.query_json.clone().into(),
                    rec.note.clone().into(),
                    rec.created_at.into(),
                ],
            ))
            .await
            .map_err(|e| {
                AppError::Database(format!("insert monitor_incident_bookmarks failed: {e}"))
            })?;
        Ok(())
    }

    /// Delete an incident bookmark by UUID; returns `true` if a row was deleted.
    pub async fn delete_bookmark(&self, bookmark_id: Uuid) -> AppResult<bool> {
        let backend = self.db.conn().get_database_backend();
        let res = self
            .db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                backend,
                "DELETE FROM monitor_incident_bookmarks WHERE bookmark_id = $1",
                [bookmark_id.into()],
            ))
            .await
            .map_err(|e| {
                AppError::Database(format!("delete monitor_incident_bookmarks failed: {e}"))
            })?;
        Ok(res.rows_affected() > 0)
    }

    /// Record a 4-bucket observability storage budget audit row (`monitor_storage_audits`).
    pub async fn insert_storage_audit(&self, budget: &StorageBudgetDto) -> AppResult<i64> {
        let backend = self.db.conn().get_database_backend();
        let to_i64 = |v: u64| i64::try_from(v).unwrap_or(i64::MAX);
        let row = self
            .db
            .conn()
            .query_one_raw(Statement::from_sql_and_values(
                backend,
                "INSERT INTO monitor_storage_audits \
                 (prometheus_bytes, nats_tf_logs_bytes, zstd_archive_bytes, tempo_bytes, \
                  total_bytes, cap_bytes, within_cap, audited_at) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8) \
                 RETURNING audit_id",
                [
                    to_i64(budget.prometheus_bytes).into(),
                    to_i64(budget.nats_tf_logs_bytes).into(),
                    to_i64(budget.zstd_archive_bytes).into(),
                    to_i64(budget.tempo_bytes).into(),
                    to_i64(budget.total_bytes).into(),
                    to_i64(budget.cap_bytes).into(),
                    budget.within_cap.into(),
                    budget.audited_at.into(),
                ],
            ))
            .await
            .map_err(|e| {
                AppError::Database(format!("insert monitor_storage_audits failed: {e}"))
            })?;
        let audit_id = row
            .and_then(|r| r.try_get::<i64>("", "audit_id").ok())
            .unwrap_or(0);
        Ok(audit_id)
    }

    /// List recent storage audit snapshots ordered newest-first.
    pub async fn list_storage_audits(&self, limit: u32) -> AppResult<Vec<StorageAuditRecord>> {
        let backend = self.db.conn().get_database_backend();
        let clamped = i64::from(limit.clamp(1, 200));
        let rows = self
            .db
            .conn()
            .query_all_raw(Statement::from_sql_and_values(
                backend,
                "SELECT audit_id, prometheus_bytes, nats_tf_logs_bytes, zstd_archive_bytes, \
                 tempo_bytes, total_bytes, cap_bytes, within_cap, audited_at \
                 FROM monitor_storage_audits ORDER BY audited_at DESC LIMIT $1",
                [clamped.into()],
            ))
            .await
            .map_err(|e| AppError::Database(format!("list monitor_storage_audits failed: {e}")))?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            out.push(StorageAuditRecord {
                audit_id: row.try_get("", "audit_id").unwrap_or(0),
                prometheus_bytes: row.try_get("", "prometheus_bytes").unwrap_or(0),
                nats_tf_logs_bytes: row.try_get("", "nats_tf_logs_bytes").unwrap_or(0),
                zstd_archive_bytes: row.try_get("", "zstd_archive_bytes").unwrap_or(0),
                tempo_bytes: row.try_get("", "tempo_bytes").unwrap_or(0),
                total_bytes: row.try_get("", "total_bytes").unwrap_or(0),
                cap_bytes: row.try_get("", "cap_bytes").unwrap_or(1_374_389_534),
                within_cap: row.try_get("", "within_cap").unwrap_or(true),
                audited_at: row.try_get("", "audited_at").unwrap_or_else(|_| Utc::now()),
            });
        }
        Ok(out)
    }
}
