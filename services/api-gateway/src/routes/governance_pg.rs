#![allow(missing_docs)]
//! Parameterized PostgreSQL 17 persistence repository for Live Promotions
//! (`m0018` + `m0031`). Uses strictly `app_pools::DbPool` (`ARCH-05`) and zero raw string SQL.

use app_core::{AppError, AppResult};
use app_pools::DbPool;
use chrono::{DateTime, Utc};
use sea_orm::{ConnectionTrait, FromQueryResult, Statement, TransactionTrait};
use serde::{Deserialize, Serialize};
use tf_core::BrokerId;
use tf_governance::dossier::PromotionRulesConfig;
use tf_governance::lifecycle::DeploymentStage;
use uuid::Uuid;

/// Database row hydrated from `strategy_broker_deployments` (`m0018` + `m0031`).
#[derive(Clone, Debug, FromQueryResult)]
pub struct DbDeploymentRow {
    pub strategy_id: Uuid,
    pub broker_id: i16,
    pub broker_account_id: String,
    pub stage: String,
    pub active_cert_id: Option<Uuid>,
    pub dynamic_capital_cap_paise: i64,
    pub wind_down_started_at_ns: Option<i64>,
    pub wind_down_deadline_secs: i32,
    pub cusum_state_json: serde_json::Value,
    pub strategy_name: String,
    pub symbol: String,
    pub max_lots: i32,
    pub open_positions_count: i32,
    pub pnl_30d_paise: i64,
    pub live_trading_days: i32,
    pub pending_resize_json: serde_json::Value,
}

/// Database row hydrated from `promotion_dossiers` (`m0018` + `m0031`).
#[derive(Clone, Debug, FromQueryResult)]
pub struct DbDossierRow {
    pub dossier_id: Uuid,
    pub strategy_id: Uuid,
    pub strategy_name: String,
    pub broker_account_id: String,
    pub from_stage: String,
    pub target_stage: String,
    pub machine_checks_passed: bool,
    pub checks_breakdown_json: serde_json::Value,
    pub artifact_hashes_json: serde_json::Value,
    pub strategy_capital_spec_json: serde_json::Value,
    pub status: String,
    pub rejection_reason_code: Option<String>,
    pub operator_notes: Option<String>,
    pub created_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

/// Database row hydrated from `promotion_certificates` (`m0018`).
#[derive(Clone, Debug, FromQueryResult)]
pub struct DbCertificateRow {
    pub cert_id: Uuid,
    pub dossier_id: Uuid,
    pub strategy_id: Uuid,
    pub broker_id: i16,
    pub broker_account_id: String,
    pub stage: String,
    pub canonical_payload: Vec<u8>,
    pub ed25519_sig: Vec<u8>,
    pub key_version: i32,
    pub issued_at_ns: i64,
    pub expires_at_ns: i64,
}

/// Database row hydrated from `cert_revocations` (`m0018`).
#[derive(Clone, Debug, FromQueryResult)]
pub struct DbRevocationRow {
    pub cert_id: Uuid,
    pub revoked_at_ns: i64,
    pub actor: String,
    pub reason: String,
}

/// Database row hydrated from `retirement_postmortems` (`m0018`).
#[derive(Clone, Debug, FromQueryResult)]
pub struct DbPostmortemRow {
    pub postmortem_id: Uuid,
    pub strategy_id: Uuid,
    pub broker_account_id: String,
    pub reason_code: String,
    pub lifetime_pnl_paise: i64,
    pub lifetime_trades: i32,
    pub realized_sharpe_bps: i32,
    pub max_dd_bps: i32,
    pub registry_cooldown_until_date: chrono::NaiveDate,
    pub notes: String,
    pub sealed_at: DateTime<Utc>,
}

/// Database row hydrated from `governance_promotion_rules` (`m0031`).
#[derive(Clone, Debug, FromQueryResult)]
pub struct DbPromotionRulesRow {
    pub min_practice_days: i16,
    pub min_completed_trades: i32,
    pub max_drawdown_bps: i32,
    pub max_slippage_drift_bps: i32,
    pub max_win_rate_drift_bps: i32,
    pub max_portfolio_corr_bps: i32,
    pub min_cash_headroom_bps: i32,
    pub min_cash_buffer_multiple_bps: i32,
    pub watchlist_auto_halve_dip_bps: i32,
    pub retirement_cooldown_days: i32,
}

/// Database row hydrated from `governance_broker_migrations` (`m0031`).
#[derive(Clone, Debug, FromQueryResult, Serialize, Deserialize)]
pub struct DbMigrationRow {
    pub migration_id: Uuid,
    pub strategy_id: Uuid,
    pub strategy_name: String,
    pub old_broker_id: i16,
    pub old_broker_account_id: String,
    pub new_broker_id: i16,
    pub new_broker_account_id: String,
    pub c_global_paise: i64,
    pub old_used_paise: i64,
    pub new_cap_paise: i64,
    pub new_used_paise: i64,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

/// Snapshot loaded from PostgreSQL at `api-gateway` startup.
#[derive(Clone, Debug, Default)]
pub struct GovernanceHydrationSnapshot {
    pub deployments: Vec<DbDeploymentRow>,
    pub dossiers: Vec<DbDossierRow>,
    pub certificates: Vec<DbCertificateRow>,
    pub revocations: Vec<DbRevocationRow>,
    pub postmortems: Vec<DbPostmortemRow>,
    pub rules: Option<PromotionRulesConfig>,
    pub migrations: Vec<DbMigrationRow>,
}

/// Parameters for atomic dossier approval + certificate mint + deployment update.
pub struct AtomicApproveParams<'a> {
    pub dossier_id: Uuid,
    pub cert_id: Uuid,
    pub strategy_id: Uuid,
    pub strategy_name: &'a str,
    pub broker_id: BrokerId,
    pub broker_account_id: &'a str,
    pub target_stage: DeploymentStage,
    pub capital_spec_json: serde_json::Value,
    pub canonical_payload_283: &'a [u8],
    pub ed25519_sig_64: &'a [u8],
    pub key_version: u32,
    pub issued_at_ns: i64,
    pub expires_at_ns: i64,
    pub capital_cap_paise: i64,
    pub max_lots: u32,
    pub operator_notes: &'a str,
}

/// Parameters for persisting a retirement postmortem (`m0018`).
pub struct InsertPostmortemParams<'a> {
    pub postmortem_id: Uuid,
    pub strategy_id: Uuid,
    pub canonical_ast_hash: &'a [u8],
    pub broker_account_id: &'a str,
    pub reason_code: &'a str,
    pub lifetime_pnl_paise: i64,
    pub lifetime_trades: i32,
    pub realized_sharpe_bps: i32,
    pub max_dd_bps: i32,
    pub cooldown_until_date: chrono::NaiveDate,
    pub notes: &'a str,
}

/// Parameterized PostgreSQL repository for Live Promotions state.
#[derive(Clone)]
pub struct GovernancePgRepo {
    db: DbPool,
}

impl GovernancePgRepo {
    /// Construct a repository backed by the shared [`DbPool`].
    #[must_use]
    pub fn new(db: DbPool) -> Self {
        Self { db }
    }

    /// Hydrate deployments, dossiers, certificates, revocations, postmortems, rules, and migrations.
    pub async fn hydrate_all(&self) -> AppResult<GovernanceHydrationSnapshot> {
        let backend = self.db.conn().get_database_backend();
        let deployments = DbDeploymentRow::find_by_statement(Statement::from_sql_and_values(
            backend,
            "SELECT strategy_id, broker_id, broker_account_id, stage, active_cert_id, \
             dynamic_capital_cap_paise, wind_down_started_at_ns, wind_down_deadline_secs, \
             cusum_state_json, strategy_name, symbol, max_lots, open_positions_count, \
             pnl_30d_paise, live_trading_days, pending_resize_json \
             FROM strategy_broker_deployments ORDER BY strategy_id, broker_account_id",
            [],
        ))
        .all(self.db.conn())
        .await
        .map_err(|e| AppError::Database(format!("hydrate deployments failed: {e}")))?;

        let dossiers = DbDossierRow::find_by_statement(Statement::from_sql_and_values(
            backend,
            "SELECT dossier_id, strategy_id, strategy_name, broker_account_id, from_stage, \
             target_stage, machine_checks_passed, checks_breakdown_json, artifact_hashes_json, \
             strategy_capital_spec_json, status, rejection_reason_code, operator_notes, \
             created_at, expires_at \
             FROM promotion_dossiers ORDER BY created_at DESC LIMIT 200",
            [],
        ))
        .all(self.db.conn())
        .await
        .map_err(|e| AppError::Database(format!("hydrate dossiers failed: {e}")))?;

        let certificates = DbCertificateRow::find_by_statement(Statement::from_sql_and_values(
            backend,
            "SELECT cert_id, dossier_id, strategy_id, broker_id, broker_account_id, stage, \
             canonical_payload, ed25519_sig, key_version, issued_at_ns, expires_at_ns \
             FROM promotion_certificates ORDER BY issued_at_ns ASC",
            [],
        ))
        .all(self.db.conn())
        .await
        .map_err(|e| AppError::Database(format!("hydrate certificates failed: {e}")))?;

        let revocations = DbRevocationRow::find_by_statement(Statement::from_sql_and_values(
            backend,
            "SELECT cert_id, revoked_at_ns, actor, reason FROM cert_revocations",
            [],
        ))
        .all(self.db.conn())
        .await
        .map_err(|e| AppError::Database(format!("hydrate revocations failed: {e}")))?;

        let postmortems = DbPostmortemRow::find_by_statement(Statement::from_sql_and_values(
            backend,
            "SELECT postmortem_id, strategy_id, broker_account_id, reason_code, \
             lifetime_pnl_paise, lifetime_trades, realized_sharpe_bps, max_dd_bps, \
             registry_cooldown_until_date, notes, sealed_at \
             FROM retirement_postmortems ORDER BY sealed_at DESC LIMIT 200",
            [],
        ))
        .all(self.db.conn())
        .await
        .map_err(|e| AppError::Database(format!("hydrate postmortems failed: {e}")))?;

        let rules_row = DbPromotionRulesRow::find_by_statement(Statement::from_sql_and_values(
            backend,
            "SELECT min_practice_days, min_completed_trades, max_drawdown_bps, \
             max_slippage_drift_bps, max_win_rate_drift_bps, max_portfolio_corr_bps, \
             min_cash_headroom_bps, min_cash_buffer_multiple_bps, watchlist_auto_halve_dip_bps, \
             retirement_cooldown_days \
             FROM governance_promotion_rules WHERE singleton_id = 1",
            [],
        ))
        .one(self.db.conn())
        .await
        .map_err(|e| AppError::Database(format!("hydrate rules failed: {e}")))?;

        let rules = rules_row.map(|r| PromotionRulesConfig {
            min_practice_days: u16::try_from(r.min_practice_days.max(5)).unwrap_or(10),
            min_completed_trades: u32::try_from(r.min_completed_trades.max(10)).unwrap_or(30),
            max_drawdown_bps: u16::try_from(r.max_drawdown_bps.max(100)).unwrap_or(800),
            max_slippage_drift_bps: u16::try_from(r.max_slippage_drift_bps.max(500))
                .unwrap_or(2500),
            max_win_rate_drift_bps: u16::try_from(r.max_win_rate_drift_bps.max(100)).unwrap_or(800),
            max_portfolio_corr_bps: u16::try_from(r.max_portfolio_corr_bps.max(1000))
                .unwrap_or(6500),
            min_cash_headroom_bps: u16::try_from(r.min_cash_headroom_bps.max(500)).unwrap_or(2000),
            min_cash_buffer_multiple_bps: u16::try_from(r.min_cash_buffer_multiple_bps.max(15000))
                .unwrap_or(25000),
            watchlist_auto_halve_dip_bps: u16::try_from(r.watchlist_auto_halve_dip_bps.max(200))
                .unwrap_or(600),
            retirement_cooldown_days: u16::try_from(r.retirement_cooldown_days.max(14))
                .unwrap_or(180),
        });

        let migrations = DbMigrationRow::find_by_statement(Statement::from_sql_and_values(
            backend,
            "SELECT migration_id, strategy_id, strategy_name, old_broker_id, old_broker_account_id, \
             new_broker_id, new_broker_account_id, c_global_paise, old_used_paise, new_cap_paise, \
             new_used_paise, status, created_at \
             FROM governance_broker_migrations ORDER BY created_at DESC LIMIT 100",
            [],
        ))
        .all(self.db.conn())
        .await
        .map_err(|e| AppError::Database(format!("hydrate migrations failed: {e}")))?;

        Ok(GovernanceHydrationSnapshot {
            deployments,
            dossiers,
            certificates,
            revocations,
            postmortems,
            rules,
            migrations,
        })
    }

    /// Persist a newly compiled promotion dossier (`status = 'OPEN'`).
    #[allow(clippy::too_many_arguments)]
    pub async fn insert_dossier(
        &self,
        dossier_id: Uuid,
        strategy_id: Uuid,
        strategy_name: &str,
        broker_account_id: &str,
        from_stage: DeploymentStage,
        target_stage: DeploymentStage,
        machine_checks_passed: bool,
        checks_json: serde_json::Value,
        artifacts_json: serde_json::Value,
        capital_spec_json: serde_json::Value,
    ) -> AppResult<()> {
        let backend = self.db.conn().get_database_backend();
        self.db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                backend,
                "INSERT INTO promotion_dossiers \
                 (dossier_id, strategy_id, strategy_name, broker_account_id, from_stage, target_stage, \
                  machine_checks_passed, checks_breakdown_json, artifact_hashes_json, strategy_capital_spec_json, \
                  status, expires_at) \
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,'OPEN', now() + interval '7 days')",
                [
                    dossier_id.into(),
                    strategy_id.into(),
                    strategy_name.to_string().into(),
                    broker_account_id.to_string().into(),
                    from_stage.as_sql().to_string().into(),
                    target_stage.as_sql().to_string().into(),
                    machine_checks_passed.into(),
                    checks_json.into(),
                    artifacts_json.into(),
                    capital_spec_json.into(),
                ],
            ))
            .await
            .map_err(|e| AppError::Database(format!("insert dossier failed: {e}")))?;
        Ok(())
    }

    /// Atomically lock dossier (`SELECT ... FOR UPDATE`), confirm `OPEN`, insert signed `283 B` cert,
    /// mark `APPROVED`, and upsert `strategy_broker_deployments`.
    pub async fn approve_dossier_atomic(&self, p: AtomicApproveParams<'_>) -> AppResult<()> {
        let backend = self.db.conn().get_database_backend();
        let tx = self
            .db
            .conn()
            .begin()
            .await
            .map_err(|e| AppError::Database(format!("begin approve tx failed: {e}")))?;

        let status_row = tx
            .query_one_raw(Statement::from_sql_and_values(
                backend,
                "SELECT status FROM promotion_dossiers WHERE dossier_id = $1 FOR UPDATE",
                [p.dossier_id.into()],
            ))
            .await
            .map_err(|e| AppError::Database(format!("lock dossier failed: {e}")))?;
        let Some(row) = status_row else {
            return Err(AppError::NotFound(format!(
                "dossier {} not found",
                p.dossier_id
            )));
        };
        let status: String = row
            .try_get("", "status")
            .map_err(|e| AppError::Database(format!("read dossier status failed: {e}")))?;
        if status != "OPEN" {
            return Err(AppError::Conflict(format!(
                "dossier {} is already '{status}'",
                p.dossier_id
            )));
        }

        tx.execute_raw(Statement::from_sql_and_values(
            backend,
            "INSERT INTO promotion_certificates \
             (cert_id, dossier_id, strategy_id, broker_id, broker_account_id, stage, \
              strategy_capital_spec_json, canonical_payload, ed25519_sig, key_version, issued_at_ns, expires_at_ns) \
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)",
            [
                p.cert_id.into(),
                p.dossier_id.into(),
                p.strategy_id.into(),
                i16::from(p.broker_id as u8).into(),
                p.broker_account_id.to_string().into(),
                p.target_stage.as_sql().to_string().into(),
                p.capital_spec_json.into(),
                p.canonical_payload_283.to_vec().into(),
                p.ed25519_sig_64.to_vec().into(),
                i32::try_from(p.key_version).unwrap_or(1).into(),
                p.issued_at_ns.into(),
                p.expires_at_ns.into(),
            ],
        ))
        .await
        .map_err(|e| AppError::Database(format!("insert promotion_certificates failed: {e}")))?;

        tx.execute_raw(Statement::from_sql_and_values(
            backend,
            "UPDATE promotion_dossiers SET status = 'APPROVED', operator_notes = $2, decided_at = now() \
             WHERE dossier_id = $1",
            [p.dossier_id.into(), p.operator_notes.to_string().into()],
        ))
        .await
        .map_err(|e| AppError::Database(format!("update dossier approved failed: {e}")))?;

        tx.execute_raw(Statement::from_sql_and_values(
            backend,
            "INSERT INTO strategy_broker_deployments \
             (strategy_id, broker_id, broker_account_id, stage, active_cert_id, dynamic_capital_cap_paise, \
              strategy_name, max_lots, updated_at) \
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,now()) \
             ON CONFLICT (strategy_id, broker_account_id) DO UPDATE SET \
              prior_stage = strategy_broker_deployments.stage, \
              stage = EXCLUDED.stage, \
              active_cert_id = EXCLUDED.active_cert_id, \
              dynamic_capital_cap_paise = EXCLUDED.dynamic_capital_cap_paise, \
              max_lots = EXCLUDED.max_lots, \
              strategy_name = CASE WHEN EXCLUDED.strategy_name <> '' THEN EXCLUDED.strategy_name ELSE strategy_broker_deployments.strategy_name END, \
              updated_at = now()",
            [
                p.strategy_id.into(),
                i16::from(p.broker_id as u8).into(),
                p.broker_account_id.to_string().into(),
                p.target_stage.as_sql().to_string().into(),
                p.cert_id.into(),
                p.capital_cap_paise.into(),
                p.strategy_name.to_string().into(),
                i32::try_from(p.max_lots.max(1)).unwrap_or(1).into(),
            ],
        ))
        .await
        .map_err(|e| AppError::Database(format!("upsert deployment failed: {e}")))?;

        tx.commit()
            .await
            .map_err(|e| AppError::Database(format!("commit approve tx failed: {e}")))?;
        Ok(())
    }

    /// Persist rejection of a promotion dossier.
    pub async fn reject_dossier(
        &self,
        dossier_id: Uuid,
        reason_code: &str,
        operator_notes: &str,
    ) -> AppResult<()> {
        let backend = self.db.conn().get_database_backend();
        self.db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                backend,
                "UPDATE promotion_dossiers SET status = 'REJECTED', rejection_reason_code = $2, \
                 operator_notes = $3, decided_at = now() WHERE dossier_id = $1",
                [
                    dossier_id.into(),
                    reason_code.to_string().into(),
                    operator_notes.to_string().into(),
                ],
            ))
            .await
            .map_err(|e| AppError::Database(format!("reject dossier failed: {e}")))?;
        Ok(())
    }

    /// Persist downward safety brake transition and optional `cert_revocations` insert atomically.
    #[allow(clippy::too_many_arguments)]
    pub async fn transition_deployment_downward(
        &self,
        strategy_id: Uuid,
        broker_account_id: &str,
        from_stage: DeploymentStage,
        to_stage: DeploymentStage,
        revoked_cert_id: Option<Uuid>,
        reason: &str,
        wind_down_started_at_ns: Option<i64>,
    ) -> AppResult<()> {
        let backend = self.db.conn().get_database_backend();
        let tx = self
            .db
            .conn()
            .begin()
            .await
            .map_err(|e| AppError::Database(format!("begin transition tx failed: {e}")))?;

        if let Some(cert_id) = revoked_cert_id {
            let now_ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
            tx.execute_raw(Statement::from_sql_and_values(
                backend,
                "INSERT INTO cert_revocations (cert_id, revoked_at_ns, actor, reason) \
                 VALUES ($1,$2,'owner',$3) ON CONFLICT (cert_id) DO NOTHING",
                [cert_id.into(), now_ns.into(), reason.to_string().into()],
            ))
            .await
            .map_err(|e| AppError::Database(format!("insert cert_revocation failed: {e}")))?;
        }

        tx.execute_raw(Statement::from_sql_and_values(
            backend,
            "UPDATE strategy_broker_deployments \
             SET prior_stage = $3, stage = $4, \
                 active_cert_id = CASE WHEN $5 THEN NULL ELSE active_cert_id END, \
                 wind_down_started_at_ns = COALESCE($6, wind_down_started_at_ns), \
                 updated_at = now() \
             WHERE strategy_id = $1 AND broker_account_id = $2",
            [
                strategy_id.into(),
                broker_account_id.to_string().into(),
                from_stage.as_sql().to_string().into(),
                to_stage.as_sql().to_string().into(),
                revoked_cert_id.is_some().into(),
                wind_down_started_at_ns.into(),
            ],
        ))
        .await
        .map_err(|e| AppError::Database(format!("update deployment downward failed: {e}")))?;

        tx.commit()
            .await
            .map_err(|e| AppError::Database(format!("commit transition tx failed: {e}")))?;
        Ok(())
    }

    /// Persist an immutable retirement postmortem (`m0018`).
    pub async fn insert_postmortem(&self, p: InsertPostmortemParams<'_>) -> AppResult<()> {
        let backend = self.db.conn().get_database_backend();
        self.db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                backend,
                "INSERT INTO retirement_postmortems \
                 (postmortem_id, strategy_id, canonical_ast_hash, broker_account_id, reason_code, \
                  lifetime_pnl_paise, lifetime_trades, realized_sharpe_bps, max_dd_bps, \
                  registry_cooldown_until_date, notes) \
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
                [
                    p.postmortem_id.into(),
                    p.strategy_id.into(),
                    p.canonical_ast_hash.to_vec().into(),
                    p.broker_account_id.to_string().into(),
                    p.reason_code.to_string().into(),
                    p.lifetime_pnl_paise.into(),
                    p.lifetime_trades.into(),
                    p.realized_sharpe_bps.into(),
                    p.max_dd_bps.into(),
                    p.cooldown_until_date.into(),
                    p.notes.to_string().into(),
                ],
            ))
            .await
            .map_err(|e| AppError::Database(format!("insert postmortem failed: {e}")))?;
        Ok(())
    }

    /// Upsert singleton `governance_promotion_rules` (`m0031`).
    pub async fn upsert_rules(&self, r: &PromotionRulesConfig, actor: &str) -> AppResult<()> {
        let backend = self.db.conn().get_database_backend();
        self.db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                backend,
                "INSERT INTO governance_promotion_rules \
                 (singleton_id, min_practice_days, min_completed_trades, max_drawdown_bps, \
                  max_slippage_drift_bps, max_win_rate_drift_bps, max_portfolio_corr_bps, \
                  min_cash_headroom_bps, min_cash_buffer_multiple_bps, watchlist_auto_halve_dip_bps, \
                  retirement_cooldown_days, updated_at, updated_by) \
                 VALUES (1,$1,$2,$3,$4,$5,$6,$7,$8,$9,$10,now(),$11) \
                 ON CONFLICT (singleton_id) DO UPDATE SET \
                  min_practice_days = EXCLUDED.min_practice_days, \
                  min_completed_trades = EXCLUDED.min_completed_trades, \
                  max_drawdown_bps = EXCLUDED.max_drawdown_bps, \
                  max_slippage_drift_bps = EXCLUDED.max_slippage_drift_bps, \
                  max_win_rate_drift_bps = EXCLUDED.max_win_rate_drift_bps, \
                  max_portfolio_corr_bps = EXCLUDED.max_portfolio_corr_bps, \
                  min_cash_headroom_bps = EXCLUDED.min_cash_headroom_bps, \
                  min_cash_buffer_multiple_bps = EXCLUDED.min_cash_buffer_multiple_bps, \
                  watchlist_auto_halve_dip_bps = EXCLUDED.watchlist_auto_halve_dip_bps, \
                  retirement_cooldown_days = EXCLUDED.retirement_cooldown_days, \
                  updated_at = now(), \
                  updated_by = EXCLUDED.updated_by",
                [
                    i16::try_from(r.min_practice_days).unwrap_or(10).into(),
                    i32::try_from(r.min_completed_trades).unwrap_or(30).into(),
                    i32::from(r.max_drawdown_bps).into(),
                    i32::from(r.max_slippage_drift_bps).into(),
                    i32::from(r.max_win_rate_drift_bps).into(),
                    i32::from(r.max_portfolio_corr_bps).into(),
                    i32::from(r.min_cash_headroom_bps).into(),
                    i32::from(r.min_cash_buffer_multiple_bps).into(),
                    i32::from(r.watchlist_auto_halve_dip_bps).into(),
                    i32::from(r.retirement_cooldown_days).into(),
                    actor.to_string().into(),
                ],
            ))
            .await
            .map_err(|e| AppError::Database(format!("upsert promotion rules failed: {e}")))?;
        Ok(())
    }

    /// Persist a new zero-overlap broker migration row (`m0031`).
    #[allow(clippy::too_many_arguments)]
    pub async fn insert_migration(
        &self,
        migration_id: Uuid,
        strategy_id: Uuid,
        strategy_name: &str,
        old_broker_id: BrokerId,
        old_broker_account_id: &str,
        new_broker_id: BrokerId,
        new_broker_account_id: &str,
        c_global_paise: i64,
        old_used_paise: i64,
        artifact_hashes_json: serde_json::Value,
    ) -> AppResult<()> {
        let backend = self.db.conn().get_database_backend();
        self.db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                backend,
                "INSERT INTO governance_broker_migrations \
                 (migration_id, strategy_id, strategy_name, old_broker_id, old_broker_account_id, \
                  new_broker_id, new_broker_account_id, c_global_paise, old_used_paise, \
                  new_cap_paise, new_used_paise, status, artifact_hashes_json) \
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,0,0,'ACTIVE',$10)",
                [
                    migration_id.into(),
                    strategy_id.into(),
                    strategy_name.to_string().into(),
                    i16::from(old_broker_id as u8).into(),
                    old_broker_account_id.to_string().into(),
                    i16::from(new_broker_id as u8).into(),
                    new_broker_account_id.to_string().into(),
                    c_global_paise.into(),
                    old_used_paise.into(),
                    artifact_hashes_json.into(),
                ],
            ))
            .await
            .map_err(|e| AppError::Database(format!("insert migration failed: {e}")))?;
        Ok(())
    }
}
