#![allow(missing_docs)]
//! Parameterized PostgreSQL 17 persistence repository for C22 Dynamic Universe Screener
//! (`m0021` + `m0039`). Uses strictly `app_pools::DbPool` (`ARCH-05`) and parameterized SQL.

use app_core::{AppError, AppResult};
use app_pools::DbPool;
use chrono::{NaiveDate, Utc};
use sea_orm::{ConnectionTrait, FromQueryResult, Statement, Value};
use tf_screener::scorer::FourPillarWeightsBps;
use uuid::Uuid;

/// Hydrated row from `active_universe_members` (`m0021` + `m0039`).
#[derive(Clone, Debug, FromQueryResult)]
pub struct DbUniverseMemberRow {
    pub exchange: String,
    pub underlying: String,
    pub canonical_id: Option<String>,
    pub broker_segment: Option<String>,
    pub tier: String,
    pub latest_score_bps: i32,
    pub consecutive_below_exit_days: i16,
    pub pinned_reason: Option<String>,
    pub pending_demotion: bool,
    pub manual_excluded: bool,
    pub override_actor: Option<String>,
    pub override_reason: Option<String>,
    pub est_daily_bytes: i64,
    pub five_yr_bytes: i64,
    pub pending_approval_lock: bool,
}

/// Hydrated row from `screener_runs` (`m0021`).
#[derive(Clone, Debug, FromQueryResult)]
pub struct DbScreenerRunRow {
    pub run_id: Uuid,
    pub run_kind: String,
    pub as_of_date: NaiveDate,
    pub universe_snapshot_hash: Vec<u8>,
    pub candidates_evaluated: i32,
    pub disqualified_count: i32,
    pub tier_a_count: i32,
    pub tier_b_count: i32,
    pub tier_c_count: i32,
    pub pinned_kept_count: i32,
    pub est_daily_bytes: i64,
    pub status: String,
    pub duration_ms: i32,
    pub created_at: chrono::DateTime<Utc>,
}

/// Parameterized PostgreSQL repository for C22 Screener persistence.
#[derive(Clone)]
pub struct ScreenerPgRepo {
    db: DbPool,
}

impl ScreenerPgRepo {
    /// Construct a repository backed by the shared [`DbPool`].
    #[must_use]
    pub const fn new(db: DbPool) -> Self {
        Self { db }
    }

    /// Ensure the default `STANDARD_512G` budget row exists (idempotent).
    pub async fn ensure_default_budget_row(&self) -> AppResult<()> {
        let stmt = Statement::from_sql_and_values(
            sea_orm::DatabaseBackend::Postgres,
            r#"
INSERT INTO screener_tier_budgets (
    budget_tier_code, tier_a_max_underlyings, tier_a_max_stocks, tier_a_max_mcx,
    tier_a_atm_wings, tier_b_max_underlyings, tier_b_atm_wings, tier_c_max_symbols,
    daily_silver_cap_mb, local_bronze_days, pg_cold_offload_days, max_total_disk_gb
) VALUES (
    'STANDARD_512G', 12, 5, 3, 8, 30, 4, 650, 60, 14, 90, 234
)
ON CONFLICT (budget_tier_code) DO NOTHING
"#,
            vec![],
        );
        self.db.conn().execute_raw(stmt).await.map_err(|e| {
            AppError::Database(format!("ensure default screener budget failed: {e}"))
        })?;
        Ok(())
    }

    /// Load persisted 4-pillar weights JSON from `screener_tier_budgets`.
    pub async fn load_weights(&self) -> AppResult<Option<FourPillarWeightsBps>> {
        #[derive(Debug, FromQueryResult)]
        struct WeightsRow {
            weights_json: serde_json::Value,
        }
        let stmt = Statement::from_sql_and_values(
            sea_orm::DatabaseBackend::Postgres,
            "SELECT weights_json FROM screener_tier_budgets ORDER BY updated_at DESC LIMIT 1",
            vec![],
        );
        let row = WeightsRow::find_by_statement(stmt)
            .one(self.db.conn())
            .await
            .map_err(|e| AppError::Database(format!("load screener weights failed: {e}")))?;
        let Some(row) = row else {
            return Ok(None);
        };
        let parsed: FourPillarWeightsBps = serde_json::from_value(row.weights_json)
            .map_err(|e| AppError::Internal(format!("invalid weights_json in DB: {e}")))?;
        Ok(Some(parsed))
    }

    /// Persist validated 4-pillar weights JSON into `screener_tier_budgets`.
    pub async fn save_weights(&self, weights: FourPillarWeightsBps) -> AppResult<()> {
        self.ensure_default_budget_row().await?;
        let json = serde_json::to_value(weights)
            .map_err(|e| AppError::Internal(format!("serialize weights failed: {e}")))?;
        let stmt = Statement::from_sql_and_values(
            sea_orm::DatabaseBackend::Postgres,
            "UPDATE screener_tier_budgets SET weights_json = $1, updated_at = now() WHERE budget_tier_code = 'STANDARD_512G'",
            vec![Value::Json(Some(Box::new(json)))],
        );
        self.db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("save screener weights failed: {e}")))?;
        Ok(())
    }

    /// Load persisted Saturday swap decisions map (`swap_id -> decision`).
    pub async fn load_swap_decisions(
        &self,
    ) -> AppResult<std::collections::BTreeMap<String, String>> {
        #[derive(Debug, FromQueryResult)]
        struct DecisionsRow {
            swap_decisions_json: serde_json::Value,
        }
        let stmt = Statement::from_sql_and_values(
            sea_orm::DatabaseBackend::Postgres,
            "SELECT swap_decisions_json FROM screener_tier_budgets ORDER BY updated_at DESC LIMIT 1",
            vec![],
        );
        let row = DecisionsRow::find_by_statement(stmt)
            .one(self.db.conn())
            .await
            .map_err(|e| AppError::Database(format!("load swap decisions failed: {e}")))?;
        let Some(row) = row else {
            return Ok(std::collections::BTreeMap::new());
        };
        let map: std::collections::BTreeMap<String, String> =
            serde_json::from_value(row.swap_decisions_json).unwrap_or_default();
        Ok(map)
    }

    /// Persist swap decisions map (`swap_id -> decision`) into `screener_tier_budgets`.
    pub async fn save_swap_decisions(
        &self,
        decisions: &std::collections::BTreeMap<String, String>,
    ) -> AppResult<()> {
        self.ensure_default_budget_row().await?;
        let json = serde_json::to_value(decisions)
            .map_err(|e| AppError::Internal(format!("serialize swap decisions failed: {e}")))?;
        let stmt = Statement::from_sql_and_values(
            sea_orm::DatabaseBackend::Postgres,
            "UPDATE screener_tier_budgets SET swap_decisions_json = $1, updated_at = now() WHERE budget_tier_code = 'STANDARD_512G'",
            vec![Value::Json(Some(Box::new(json)))],
        );
        self.db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("save swap decisions failed: {e}")))?;
        Ok(())
    }

    /// Load recent `screener_runs` audit rows ordered newest-first.
    pub async fn list_runs(&self, limit: i64) -> AppResult<Vec<DbScreenerRunRow>> {
        let clamped = limit.clamp(1, 100);
        let stmt = Statement::from_sql_and_values(
            sea_orm::DatabaseBackend::Postgres,
            r#"
SELECT run_id, run_kind, as_of_date, universe_snapshot_hash,
       candidates_evaluated, disqualified_count, tier_a_count, tier_b_count,
       tier_c_count, pinned_kept_count, est_daily_bytes, status, duration_ms, created_at
FROM screener_runs
ORDER BY created_at DESC
LIMIT $1
"#,
            vec![Value::BigInt(Some(clamped))],
        );
        DbScreenerRunRow::find_by_statement(stmt)
            .all(self.db.conn())
            .await
            .map_err(|e| AppError::Database(format!("list screener_runs failed: {e}")))
    }

    /// Insert a new `screener_runs` audit header row (unique hash conflict ignored cleanly).
    #[allow(clippy::too_many_arguments)]
    pub async fn insert_run(
        &self,
        run_id: Uuid,
        run_kind: &str,
        as_of_date: NaiveDate,
        universe_hash_32: [u8; 32],
        candidates_evaluated: i32,
        disqualified_count: i32,
        tier_a_count: i32,
        tier_b_count: i32,
        tier_c_count: i32,
        pinned_kept_count: i32,
        est_daily_bytes: i64,
        status: &str,
        duration_ms: i32,
    ) -> AppResult<()> {
        let zero_hash = vec![0u8; 32];
        let stmt = Statement::from_sql_and_values(
            sea_orm::DatabaseBackend::Postgres,
            r#"
INSERT INTO screener_runs (
    run_id, run_kind, as_of_date, rules_snapshot_hash, c13_snapshot_hash,
    c16_policy_version, deployable_cap_paise, c06_macro_regime, universe_snapshot_hash,
    candidates_evaluated, disqualified_count, tier_a_count, tier_b_count, tier_c_count,
    pinned_kept_count, est_daily_bytes, status, duration_ms
) VALUES (
    $1, $2, $3, $4, $5,
    1, 250000000, 'STEADY_UPTREND', $6,
    $7, $8, $9, $10, $11,
    $12, $13, $14, $15
)
ON CONFLICT (universe_snapshot_hash) DO NOTHING
"#,
            vec![
                Value::Uuid(Some(run_id)),
                Value::String(Some(run_kind.to_string())),
                Value::ChronoDate(Some(as_of_date)),
                Value::Bytes(Some(zero_hash.clone())),
                Value::Bytes(Some(zero_hash)),
                Value::Bytes(Some(universe_hash_32.to_vec())),
                Value::Int(Some(candidates_evaluated)),
                Value::Int(Some(disqualified_count)),
                Value::Int(Some(tier_a_count)),
                Value::Int(Some(tier_b_count)),
                Value::Int(Some(tier_c_count)),
                Value::Int(Some(pinned_kept_count)),
                Value::BigInt(Some(est_daily_bytes.max(0))),
                Value::String(Some(status.to_string())),
                Value::Int(Some(duration_ms.max(0))),
            ],
        );
        self.db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("insert screener_run failed: {e}")))?;
        Ok(())
    }

    /// Load all persisted rows from `active_universe_members`.
    pub async fn load_active_members(&self) -> AppResult<Vec<DbUniverseMemberRow>> {
        let stmt = Statement::from_sql_and_values(
            sea_orm::DatabaseBackend::Postgres,
            r#"
SELECT exchange, underlying, canonical_id, broker_segment, tier, latest_score_bps,
       consecutive_below_exit_days, pinned_reason, pending_demotion, manual_excluded,
       override_actor, override_reason, est_daily_bytes, five_yr_bytes, pending_approval_lock
FROM active_universe_members
ORDER BY tier DESC, latest_score_bps DESC, underlying ASC
"#,
            vec![],
        );
        DbUniverseMemberRow::find_by_statement(stmt)
            .all(self.db.conn())
            .await
            .map_err(|e| AppError::Database(format!("load active_universe_members failed: {e}")))
    }

    /// Upsert one member row in `active_universe_members`.
    #[allow(clippy::too_many_arguments)]
    pub async fn upsert_member(
        &self,
        exchange: &str,
        underlying: &str,
        canonical_id: &str,
        broker_segment: &str,
        segment_class: &str,
        tier: &str,
        atm_wings: i16,
        promoted_via: &str,
        latest_score_bps: i32,
        dwell_days: i16,
        pinned_reason: Option<&str>,
        pending_demotion: bool,
        manual_excluded: bool,
        override_actor: Option<&str>,
        override_reason: Option<&str>,
        est_daily_bytes: i64,
        five_yr_bytes: i64,
        pending_approval_lock: bool,
        last_run_id: Uuid,
    ) -> AppResult<()> {
        let safe_pending_demotion =
            pending_demotion && (pinned_reason.is_some() || manual_excluded);
        let stmt = Statement::from_sql_and_values(
            sea_orm::DatabaseBackend::Postgres,
            r#"
INSERT INTO active_universe_members (
    exchange, underlying, canonical_id, broker_segment, segment_class, tier,
    atm_wings, promoted_via, latest_score_bps, consecutive_below_exit_days,
    pinned_reason, pending_demotion, manual_excluded, override_actor, override_reason,
    est_daily_bytes, five_yr_bytes, pending_approval_lock, last_run_id, updated_at
) VALUES (
    $1, $2, $3, $4, $5, $6,
    $7, $8, $9, $10,
    $11, $12, $13, $14, $15,
    $16, $17, $18, $19, now()
)
ON CONFLICT (exchange, underlying) DO UPDATE SET
    canonical_id = EXCLUDED.canonical_id,
    broker_segment = EXCLUDED.broker_segment,
    segment_class = EXCLUDED.segment_class,
    tier = EXCLUDED.tier,
    atm_wings = EXCLUDED.atm_wings,
    promoted_via = EXCLUDED.promoted_via,
    latest_score_bps = EXCLUDED.latest_score_bps,
    consecutive_below_exit_days = EXCLUDED.consecutive_below_exit_days,
    pinned_reason = EXCLUDED.pinned_reason,
    pending_demotion = EXCLUDED.pending_demotion,
    manual_excluded = EXCLUDED.manual_excluded,
    override_actor = EXCLUDED.override_actor,
    override_reason = EXCLUDED.override_reason,
    est_daily_bytes = EXCLUDED.est_daily_bytes,
    five_yr_bytes = EXCLUDED.five_yr_bytes,
    pending_approval_lock = EXCLUDED.pending_approval_lock,
    last_run_id = EXCLUDED.last_run_id,
    updated_at = now()
"#,
            vec![
                Value::String(Some(exchange.to_string())),
                Value::String(Some(underlying.to_string())),
                Value::String(Some(canonical_id.to_string())),
                Value::String(Some(broker_segment.to_string())),
                Value::String(Some(segment_class.to_string())),
                Value::String(Some(tier.to_string())),
                Value::SmallInt(Some(atm_wings.clamp(0, 16))),
                Value::String(Some(promoted_via.to_string())),
                Value::Int(Some(latest_score_bps.clamp(0, 10_000))),
                Value::SmallInt(Some(dwell_days.max(0))),
                Value::String(pinned_reason.map(str::to_string)),
                Value::Bool(Some(safe_pending_demotion)),
                Value::Bool(Some(manual_excluded)),
                Value::String(override_actor.map(str::to_string)),
                Value::String(override_reason.map(str::to_string)),
                Value::BigInt(Some(est_daily_bytes.max(0))),
                Value::BigInt(Some(five_yr_bytes.max(0))),
                Value::Bool(Some(pending_approval_lock)),
                Value::Uuid(Some(last_run_id)),
            ],
        );
        self.db.conn().execute_raw(stmt).await.map_err(|e| {
            AppError::Database(format!("upsert active_universe_member failed: {e}"))
        })?;
        Ok(())
    }
}
