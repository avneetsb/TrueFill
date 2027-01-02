//! Governance background jobs for Live Promotions (`C18`, Paper `10.1`–`10.9`):
//! - `c18.drain_deadline_watcher` (30s interval): warns at 75% of wind-down deadline (`P1`) and
//!   calls the out-of-band emergency kill endpoint at 100% (`P0`).
//! - `c18.cert_expiry_hygiene` (3600s interval): expires `OPEN` promotion dossiers older than
//!   7 days and emits `P2`/`P1` alerts for live certificates approaching T-7d / T-1d expiry.

use std::sync::Arc;

use app_core::{AppError, AppResult};
use app_jobs::{JobContext, JobHandler};
use app_notify::{Notification, Notifier, NotifySeverity};
use app_pools::{DbPool, HttpClientPool};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sea_orm::{ConnectionTrait, FromQueryResult, Statement};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

/// Canonical job kind for the 30-second wind-down deadline watcher.
pub const JOB_DRAIN_DEADLINE_WATCHER: &str = "c18.drain_deadline_watcher";
/// Canonical job kind for the hourly certificate expiry & dossier hygiene sweep.
pub const JOB_CERT_EXPIRY_HYGIENE: &str = "c18.cert_expiry_hygiene";
/// Warning threshold percentage (75% of configured deadline -> P1 alert).
pub const DRAIN_WARN_THRESHOLD_PCT: u64 = 75;
/// Escalation threshold percentage (100% of configured deadline -> P0 + OOB kill).
pub const DRAIN_KILL_THRESHOLD_PCT: u64 = 100;

/// Snapshot of a deployment currently in `DRAIN_ONLY`.
#[derive(Debug, Clone, FromQueryResult, Serialize, Deserialize)]
pub struct DrainingDeploymentRow {
    pub strategy_id: Uuid,
    pub broker_account_id: String,
    pub wind_down_started_at: DateTime<Utc>,
    pub wind_down_deadline_secs: i32,
    pub open_positions_count: i32,
}

/// Pure evaluation outcome for a single draining deployment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrainDeadlineVerdict {
    /// Under 75% of deadline elapsed or already flat.
    Healthy,
    /// Between 75% and 99% elapsed with open exposure -> emit P1 warning.
    WarnP1 { elapsed_pct: u64 },
    /// At or past 100% elapsed with open exposure -> emit P0 and trigger OOB kill.
    EscalateKillP0 { elapsed_pct: u64 },
}

/// Pure, deterministic evaluator for wind-down deadline progress.
#[must_use]
pub fn evaluate_drain_deadline(
    started_at: DateTime<Utc>,
    deadline_secs: i32,
    open_positions_count: i32,
    now: DateTime<Utc>,
) -> DrainDeadlineVerdict {
    if open_positions_count <= 0 {
        return DrainDeadlineVerdict::Healthy;
    }
    let deadline = i64::from(deadline_secs.max(1));
    let elapsed = (now - started_at).num_seconds().max(0);
    let pct = ((elapsed as u128).saturating_mul(100) / (deadline as u128)) as u64;
    if pct >= DRAIN_KILL_THRESHOLD_PCT {
        DrainDeadlineVerdict::EscalateKillP0 { elapsed_pct: pct }
    } else if pct >= DRAIN_WARN_THRESHOLD_PCT {
        DrainDeadlineVerdict::WarnP1 { elapsed_pct: pct }
    } else {
        DrainDeadlineVerdict::Healthy
    }
}

/// 30-second interval job monitoring `DRAIN_ONLY` strategies against their flatten deadline.
pub struct C18DrainDeadlineWatcherJob {
    db: DbPool,
    http: HttpClientPool,
    notifier: Arc<dyn Notifier>,
    oob_kill_url: String,
}

impl C18DrainDeadlineWatcherJob {
    /// Construct a new deadline watcher job.
    #[must_use]
    pub fn new(
        db: DbPool,
        http: HttpClientPool,
        notifier: Arc<dyn Notifier>,
        oob_kill_url: String,
    ) -> Self {
        Self {
            db,
            http,
            notifier,
            oob_kill_url,
        }
    }
}

#[async_trait]
impl JobHandler for C18DrainDeadlineWatcherJob {
    fn kind(&self) -> &str {
        JOB_DRAIN_DEADLINE_WATCHER
    }

    async fn execute(
        &self,
        _ctx: JobContext,
        _payload: serde_json::Value,
    ) -> AppResult<serde_json::Value> {
        let backend = self.db.conn().get_database_backend();
        let stmt = Statement::from_string(
            backend,
            r#"
            SELECT strategy_id,
                   broker_account_id,
                   COALESCE(wind_down_started_at, updated_at) AS wind_down_started_at,
                   COALESCE(wind_down_deadline_secs, 3600) AS wind_down_deadline_secs,
                   COALESCE(open_positions_count, 0) AS open_positions_count
            FROM strategy_broker_deployments
            WHERE stage = 'DRAIN_ONLY'
            "#
            .to_string(),
        );
        let rows = match DrainingDeploymentRow::find_by_statement(stmt)
            .all(self.db.conn())
            .await
        {
            Ok(rows) => rows,
            Err(err) => {
                tracing::warn!(error = %err, "c18.drain_deadline_watcher query failed");
                return Ok(json!({ "checked": 0, "skipped": true, "error": err.to_string() }));
            }
        };

        let now = Utc::now();
        let mut warned = 0_u64;
        let mut escalated = 0_u64;

        for row in &rows {
            match evaluate_drain_deadline(
                row.wind_down_started_at,
                row.wind_down_deadline_secs,
                row.open_positions_count,
                now,
            ) {
                DrainDeadlineVerdict::Healthy => {}
                DrainDeadlineVerdict::WarnP1 { elapsed_pct } => {
                    warned += 1;
                    metrics::counter!("tf_c18_drain_deadline_warnings_total").increment(1);
                    let _ = self
                        .notifier
                        .send(&Notification {
                            severity: NotifySeverity::Warning,
                            title: "Wind-Down Approaching Deadline".to_string(),
                            message: format!(
                                "[{}] Strategy {} on {} is at {}% of its wind-down deadline with {} open position(s).",
                                JOB_DRAIN_DEADLINE_WATCHER,
                                row.strategy_id,
                                row.broker_account_id,
                                elapsed_pct,
                                row.open_positions_count
                            ),
                        })
                        .await;
                }
                DrainDeadlineVerdict::EscalateKillP0 { elapsed_pct } => {
                    escalated += 1;
                    metrics::counter!("tf_c18_drain_deadline_escalations_total").increment(1);
                    let _ = self
                        .notifier
                        .send(&Notification {
                            severity: NotifySeverity::Critical,
                            title: "Wind-Down Deadline Exceeded — Emergency Flatten".to_string(),
                            message: format!(
                                "[{}] Strategy {} on {} exceeded wind-down deadline ({}%) with {} open position(s). Triggering out-of-band kill.",
                                JOB_DRAIN_DEADLINE_WATCHER,
                                row.strategy_id,
                                row.broker_account_id,
                                elapsed_pct,
                                row.open_positions_count
                            ),
                        })
                        .await;
                    if !self.oob_kill_url.trim().is_empty() {
                        let resp = self
                            .http
                            .client()
                            .post(&self.oob_kill_url)
                            .json(&json!({
                                "reason": "C18_DRAIN_DEADLINE_EXCEEDED",
                                "strategy_id": row.strategy_id,
                                "broker_account_id": row.broker_account_id,
                                "elapsed_pct": elapsed_pct,
                            }))
                            .send()
                            .await;
                        if let Err(err) = resp {
                            return Err(AppError::Internal(format!(
                                "OOB kill escalation failed for {}: {err}",
                                row.strategy_id
                            )));
                        }
                    }
                }
            }
        }

        Ok(json!({
            "checked": rows.len(),
            "warned_p1": warned,
            "escalated_p0": escalated,
        }))
    }
}

/// Active certificate expiry projection row.
#[derive(Debug, Clone, FromQueryResult)]
struct ExpiringCertRow {
    cert_id: Uuid,
    strategy_id: Uuid,
    broker_account_id: String,
    expires_at: DateTime<Utc>,
}

/// Pure expiry urgency classification (`T-7d` Warning, `T-1d` Critical).
#[must_use]
pub fn classify_cert_expiry_hours(hours_remaining: i64) -> Option<NotifySeverity> {
    if hours_remaining <= 24 {
        Some(NotifySeverity::Critical)
    } else if hours_remaining <= 7 * 24 {
        Some(NotifySeverity::Warning)
    } else {
        None
    }
}

/// Hourly interval job expiring stale `> 7 day` dossiers and alerting on expiring certs.
pub struct C18CertExpiryHygieneJob {
    db: DbPool,
    notifier: Arc<dyn Notifier>,
}

impl C18CertExpiryHygieneJob {
    /// Construct a new certificate expiry hygiene job.
    #[must_use]
    pub fn new(db: DbPool, notifier: Arc<dyn Notifier>) -> Self {
        Self { db, notifier }
    }
}

#[async_trait]
impl JobHandler for C18CertExpiryHygieneJob {
    fn kind(&self) -> &str {
        JOB_CERT_EXPIRY_HYGIENE
    }

    async fn execute(
        &self,
        _ctx: JobContext,
        _payload: serde_json::Value,
    ) -> AppResult<serde_json::Value> {
        let backend = self.db.conn().get_database_backend();
        let expire_res = self
            .db
            .conn()
            .execute_raw(Statement::from_string(
                backend,
                r#"
                UPDATE promotion_dossiers
                SET status = 'EXPIRED', updated_at = NOW()
                WHERE status = 'OPEN'
                  AND COALESCE(expires_at, created_at + INTERVAL '7 days') <= NOW()
                "#
                .to_string(),
            ))
            .await;
        let expired_dossiers = match expire_res {
            Ok(res) => res.rows_affected(),
            Err(err) => {
                tracing::warn!(error = %err, "c18.cert_expiry_hygiene dossier expire failed");
                0
            }
        };

        let expiring_stmt = Statement::from_string(
            backend,
            r#"
            SELECT c.cert_id, c.strategy_id, d.broker_account_id, c.expires_at
            FROM promotion_certificates c
            JOIN strategy_broker_deployments d
              ON d.active_cert_id = c.cert_id
            WHERE c.expires_at <= NOW() + INTERVAL '7 days'
              AND c.expires_at > NOW()
            "#
            .to_string(),
        );
        let certs = match ExpiringCertRow::find_by_statement(expiring_stmt)
            .all(self.db.conn())
            .await
        {
            Ok(rows) => rows,
            Err(err) => {
                tracing::warn!(error = %err, "c18.cert_expiry_hygiene cert scan failed");
                Vec::new()
            }
        };

        let now = Utc::now();
        let mut alerted = 0_u64;
        for cert in &certs {
            let hours_left = (cert.expires_at - now).num_hours().max(0);
            if let Some(severity) = classify_cert_expiry_hours(hours_left) {
                alerted += 1;
                let _ = self
                    .notifier
                    .send(&Notification {
                        severity,
                        title: "Live Promotion Certificate Expiring Soon".to_string(),
                        message: format!(
                            "[{}] Certificate {} for strategy {} on {} expires in {}h.",
                            JOB_CERT_EXPIRY_HYGIENE,
                            cert.cert_id,
                            cert.strategy_id,
                            cert.broker_account_id,
                            hours_left
                        ),
                    })
                    .await;
            }
        }

        Ok(json!({
            "expired_dossiers": expired_dossiers,
            "expiring_certs_alerted": alerted,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Duration as ChronoDuration;

    #[test]
    fn drain_deadline_watcher_thresholds_75_warn_and_100_kill() {
        let now = Utc::now();
        let start_50 = now - ChronoDuration::seconds(1_800);
        assert_eq!(
            evaluate_drain_deadline(start_50, 3_600, 2, now),
            DrainDeadlineVerdict::Healthy
        );
        let start_75 = now - ChronoDuration::seconds(2_700);
        assert_eq!(
            evaluate_drain_deadline(start_75, 3_600, 1, now),
            DrainDeadlineVerdict::WarnP1 { elapsed_pct: 75 }
        );
        let start_100 = now - ChronoDuration::seconds(3_600);
        assert_eq!(
            evaluate_drain_deadline(start_100, 3_600, 1, now),
            DrainDeadlineVerdict::EscalateKillP0 { elapsed_pct: 100 }
        );
        // Flat positions never escalate even past 100%.
        assert_eq!(
            evaluate_drain_deadline(start_100, 3_600, 0, now),
            DrainDeadlineVerdict::Healthy
        );
    }

    #[test]
    fn cert_expiry_classifies_t1d_critical_and_t7d_warning() {
        assert_eq!(
            classify_cert_expiry_hours(24),
            Some(NotifySeverity::Critical)
        );
        assert_eq!(
            classify_cert_expiry_hours(72),
            Some(NotifySeverity::Warning)
        );
        assert_eq!(classify_cert_expiry_hours(200), None);
    }
}
