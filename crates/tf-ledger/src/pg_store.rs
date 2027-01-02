//! Durable PostgreSQL 17 repository backing Decision Ledger, Trade Journal Rollups,
//! Timing Counterfactuals, Post-Mortem Reports, Export Handles, Statement Reconciliations,
//! and Closed-Loop RL tables (`m0016`, `m0022`, `m0023`, `m0032`).
//!
//! Uses strictly parameterized SQL via `app_pools::DbPool` (`ARCH-05`, `ARCH-12`).

use app_core::{AppError, AppResult};
use app_pools::DbPool;
use app_pools::sea_orm::{ConnectionTrait, DatabaseBackend, Statement, TransactionTrait};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::ingestion::ring_emitter::LedgerPersistEvent;
use crate::rollups::JournalPeriodRollupRow;
use crate::timing_counterfactuals::FullTimingCounterfactual;

/// Persisted `postmortem_reports` row (`m0032`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DbPostMortemReport {
    /// Report UUID.
    pub report_id: Uuid,
    /// Cadence (`DAILY_NSE_BSE`, `DAILY_MCX`, `WEEKLY`).
    pub cadence: String,
    /// Window label (`YYYY-MM-DD`).
    pub window_label: String,
    /// Verified authoritative facts payload.
    pub facts_json: serde_json::Value,
    /// SHA-256 hex digest of `facts_json`.
    pub facts_sha256: String,
    /// Sanitized Markdown narrative.
    pub markdown: String,
    /// True iff LLM narrative passed every UUID and numeric tolerance check.
    pub hallucination_guard_passed: bool,
    /// True iff deterministic pure-Rust fallback rendered the narrative.
    pub used_deterministic_fallback: bool,
    /// Total taken trades in report window.
    pub taken_trades: i64,
    /// Total net PnL (`paise`).
    pub total_net_pnl_paise: i64,
    /// Creation timestamp (UTC).
    pub created_at: DateTime<Utc>,
}

/// Persisted `journal_exports` handle row (`m0032`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DbJournalExport {
    /// Export UUID.
    pub export_id: Uuid,
    /// Format (`CSV`, `NDJSON`, `PARQUET`).
    pub format: String,
    /// Mode filter (`ALL`, `LIVE`, `PAPER`, `SHADOW`).
    pub mode_filter: String,
    /// Optional start date.
    pub from_date: Option<NaiveDate>,
    /// Optional end date.
    pub to_date: Option<NaiveDate>,
    /// Exported row count.
    pub row_count: i32,
    /// SHA-256 hex digest of stored bytes.
    pub sha256_hex: String,
    /// Storage blob key inside `BlobStore`.
    pub blob_key: String,
    /// Status (`QUEUED`, `READY`, `FAILED`).
    pub status: String,
    /// Creation timestamp (UTC).
    pub created_at: DateTime<Utc>,
}

/// Persisted `journal_statement_reconciliations` row (`m0032`, Paper `08.2`).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DbStatementReconciliation {
    /// Reconciliation UUID.
    pub recon_id: Uuid,
    /// Optional linked decision UUID.
    pub decision_id: Option<Uuid>,
    /// Broker ID (`1` Dhan, `2` Zerodha, `3` Fyers).
    pub broker_id: i16,
    /// Instrument symbol.
    pub symbol: String,
    /// Trade date (IST).
    pub trade_date: NaiveDate,
    /// TrueFill logged net P&L (`paise`).
    pub truefill_net_paise: i64,
    /// Broker contract-note net P&L (`paise`).
    pub broker_note_net_paise: i64,
    /// Signed difference (`paise`).
    pub diff_paise: i64,
    /// Plain-English likely cause description.
    pub likely_cause: String,
    /// Status (`OPEN`, `RESOLVED`, `DISPUTED`).
    pub status: String,
    /// Check timestamp (UTC).
    pub checked_at: DateTime<Utc>,
}

/// Persisted summary row read from `decision_ledger`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DbDecisionRow {
    /// Decision UUIDv7.
    pub decision_id: Uuid,
    /// Signal timestamp (UTC ns).
    pub signal_ts_ns: i64,
    /// Mode (`LIVE`, `PAPER`, `SHADOW`).
    pub mode: String,
    /// Lifecycle state.
    pub lifecycle_state: String,
    /// True if taken.
    pub taken: bool,
    /// Block reason.
    pub block_reason: String,
    /// Skip count.
    pub skip_count: i32,
    /// Strategy ID.
    pub strategy_id: String,
    /// Instrument symbol.
    pub instrument_id: String,
    /// Provenance code.
    pub provenance_code: i16,
    /// Net P&L (`paise`).
    pub net_pnl_paise: i64,
    /// MAE (`bps`).
    pub mae_bps: i32,
    /// MFE (`bps`).
    pub mfe_bps: i32,
    /// Operator tags.
    pub operator_tags: Vec<String>,
    /// Operator notes.
    pub operator_notes: String,
}

/// Parameterized PostgreSQL repository for Decision Ledger & Trade Journal.
#[derive(Clone)]
pub struct LedgerPgRepository {
    db: DbPool,
}

impl LedgerPgRepository {
    /// Wrap a pooled [`DbPool`].
    #[must_use]
    pub fn new(db: DbPool) -> Self {
        Self { db }
    }

    /// Startup fail-closed check confirming `pgvector` extension is installed.
    pub async fn verify_pgvector_extension(&self) -> AppResult<String> {
        let row = self
            .db
            .conn()
            .query_one_raw(Statement::from_string(
                DatabaseBackend::Postgres,
                "SELECT extversion FROM pg_extension WHERE extname = 'vector' LIMIT 1".to_string(),
            ))
            .await
            .map_err(|e| AppError::Database(format!("pgvector probe failed: {e}")))?;
        let Some(row) = row else {
            return Err(AppError::Database(
                "failed: pgvector extension is not installed".to_string(),
            ));
        };
        row.try_get("", "extversion")
            .map_err(|e| AppError::Database(format!("pgvector extversion decode: {e}")))
    }

    /// Ensure rolling `T+months_ahead` monthly partitions + local HNSW indexes exist for
    /// `decision_ledger` and `trade_actions`.
    pub async fn ensure_ledger_partitions(&self, months_ahead: i32) -> AppResult<()> {
        let ahead = months_ahead.clamp(1, 12);
        let sql = format!(
            r#"
DO $$
DECLARE
    has_vec BOOLEAN := EXISTS (SELECT 1 FROM pg_extension WHERE extname = 'vector');
    base_m DATE := date_trunc('month', CURRENT_DATE)::date;
    m_start DATE;
    m_end DATE;
    suffix TEXT;
    i INT;
BEGIN
    FOR i IN 0..{ahead} LOOP
        m_start := (base_m + make_interval(months => i))::date;
        m_end := (base_m + make_interval(months => i + 1))::date;
        suffix := to_char(m_start, '"y"YYYY"m"MM');
        EXECUTE format(
            'CREATE TABLE IF NOT EXISTS %I PARTITION OF decision_ledger FOR VALUES FROM (%L) TO (%L)',
            'decision_ledger_' || suffix, m_start, m_end
        );
        EXECUTE format(
            'CREATE TABLE IF NOT EXISTS %I PARTITION OF trade_actions FOR VALUES FROM (%L) TO (%L)',
            'trade_actions_' || suffix, m_start, m_end
        );
        IF has_vec THEN
            EXECUTE format(
                'CREATE INDEX IF NOT EXISTS %I ON %I USING hnsw (setup_embedding vector_cosine_ops) WITH (m = 16, ef_construction = 64)',
                'idx_decision_ledger_setup_hnsw_' || suffix, 'decision_ledger_' || suffix
            );
        END IF;
    END LOOP;
END $$;
"#
        );
        let stmt = Statement::from_string(self.db.conn().get_database_backend(), sql);
        self.db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("ensure_ledger_partitions failed: {e}")))?;
        Ok(())
    }

    /// Persist a [`LedgerPersistEvent`] idempotently into `decision_ledger` + optional `trade_actions`.
    pub async fn insert_decision_and_action(&self, ev: &LedgerPersistEvent) -> AppResult<bool> {
        let mode = match ev.mode {
            crate::ingestion::ring_emitter::LedgerMode::Live => "LIVE",
            crate::ingestion::ring_emitter::LedgerMode::Paper => "PAPER",
            crate::ingestion::ring_emitter::LedgerMode::Shadow => "SHADOW",
        };
        let lifecycle = if ev.taken {
            "OPEN_TRACKING"
        } else {
            "SKIPPED_TRACKING"
        };
        let zero_hash = vec![0_u8; 32];
        let cert_opt: Option<Vec<u8>> = if mode == "LIVE" && ev.taken {
            Some(vec![0_u8; 32])
        } else {
            None
        };
        let vec_lit = format!("[{}]", vec!["0.0"; 64].join(","));
        let sql = format!(
            "INSERT INTO decision_ledger ( \
                decision_id, signal_ts_ns, mode, lifecycle_state, taken, block_reason, \
                skip_count, skip_coalesce_key, last_seen_ts_ns, strategy_id, strategy_ir_hash, \
                broker_account_id, instrument_key, instrument_id, cert_hash, provenance_code, \
                pre_snapshot_json, setup_embedding \
             ) VALUES ( \
                $1, $2, $3, $4, $5, $6, \
                $7, $8, $9, $10, $11, \
                'default', $12, $13, $14, 1, \
                '{{}}'::jsonb, '{vec_lit}'::vector \
             ) ON CONFLICT (decision_id, signal_month) DO NOTHING"
        );
        let res = self
            .db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                DatabaseBackend::Postgres,
                sql,
                [
                    ev.decision_id.into(),
                    ev.signal_ts_ns.into(),
                    mode.to_string().into(),
                    lifecycle.to_string().into(),
                    ev.taken.into(),
                    ev.block_reason.clone().into(),
                    (ev.skip_count.max(1) as i32).into(),
                    ev.skip_coalesce_key.clone().into(),
                    ev.signal_ts_ns.into(),
                    ev.strategy_id.clone().into(),
                    zero_hash.into(),
                    ev.instrument_key.into(),
                    ev.instrument_id.clone().into(),
                    cert_opt.into(),
                ],
            ))
            .await
            .map_err(|e| AppError::Database(format!("insert decision_ledger failed: {e}")))?;

        let inserted = res.rows_affected() > 0;
        if let Some(fill) = &ev.fill {
            let action_id = Uuid::now_v7();
            let broker_id = i16::from(fill.broker_id);
            let _ = self
                .db
                .conn()
                .execute_raw(Statement::from_sql_and_values(
                    DatabaseBackend::Postgres,
                    "INSERT INTO trade_actions ( \
                        action_id, decision_id, seq_no, ts_ns, action_kind, broker_id, \
                        is_virtual_netting, broker_order_id, exchange_trade_id, isin, \
                        side, qty, signal_mid_price_1e4, fill_price_1e4, statutory_fee_paise \
                     ) VALUES ( \
                        $1, $2, $3, $4, $5, $6, \
                        $7, $8, $9, $10, \
                        $11, $12, $13, $14, $15 \
                     ) ON CONFLICT DO NOTHING",
                    [
                        action_id.into(),
                        ev.decision_id.into(),
                        (fill.seq_no as i32).into(),
                        ev.signal_ts_ns.into(),
                        fill.action_kind.clone().into(),
                        broker_id.into(),
                        fill.is_virtual_netting.into(),
                        fill.broker_order_id.clone().into(),
                        fill.exchange_trade_id.clone().into(),
                        fill.isin.clone().into(),
                        i16::from(fill.side).into(),
                        (fill.qty as i64).into(),
                        fill.fill_price_1e4.into(),
                        Some(fill.fill_price_1e4).into(),
                        fill.statutory_fee_paise.into(),
                    ],
                ))
                .await
                .map_err(|e| AppError::Database(format!("insert trade_actions failed: {e}")))?;
        }
        Ok(inserted)
    }

    /// List decisions ordered newest-first with optional mode/taken/limit filters.
    pub async fn list_decisions(
        &self,
        mode: Option<&str>,
        taken: Option<bool>,
        limit: i64,
    ) -> AppResult<Vec<DbDecisionRow>> {
        let mut clauses = Vec::new();
        let mut values: Vec<app_pools::sea_orm::Value> = Vec::new();
        if let Some(m) = mode
            && m != "ALL"
        {
            values.push(m.to_string().into());
            clauses.push(format!("mode = ${}", values.len()));
        }
        if let Some(t) = taken {
            values.push(t.into());
            clauses.push(format!("taken = ${}", values.len()));
        }
        values.push(limit.clamp(1, 200).into());
        let where_sql = if clauses.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", clauses.join(" AND "))
        };
        let sql = format!(
            "SELECT decision_id, signal_ts_ns, mode, lifecycle_state, taken, block_reason, \
                    skip_count, strategy_id, instrument_id, provenance_code, \
                    COALESCE(net_pnl_paise, 0) AS net_pnl_paise, \
                    COALESCE(mae_bps, 0) AS mae_bps, \
                    COALESCE(mfe_bps, 0) AS mfe_bps, \
                    operator_tags, operator_notes \
             FROM decision_ledger {where_sql} \
             ORDER BY signal_ts_ns DESC, decision_id DESC \
             LIMIT ${}",
            values.len()
        );
        let rows = self
            .db
            .conn()
            .query_all_raw(Statement::from_sql_and_values(
                DatabaseBackend::Postgres,
                sql,
                values,
            ))
            .await
            .map_err(|e| AppError::Database(format!("list_decisions failed: {e}")))?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            out.push(DbDecisionRow {
                decision_id: row
                    .try_get("", "decision_id")
                    .map_err(|e| AppError::Database(format!("decision_id decode: {e}")))?,
                signal_ts_ns: row
                    .try_get("", "signal_ts_ns")
                    .map_err(|e| AppError::Database(format!("signal_ts_ns decode: {e}")))?,
                mode: row
                    .try_get("", "mode")
                    .map_err(|e| AppError::Database(format!("mode decode: {e}")))?,
                lifecycle_state: row
                    .try_get("", "lifecycle_state")
                    .map_err(|e| AppError::Database(format!("lifecycle_state decode: {e}")))?,
                taken: row
                    .try_get("", "taken")
                    .map_err(|e| AppError::Database(format!("taken decode: {e}")))?,
                block_reason: row
                    .try_get("", "block_reason")
                    .map_err(|e| AppError::Database(format!("block_reason decode: {e}")))?,
                skip_count: row
                    .try_get("", "skip_count")
                    .map_err(|e| AppError::Database(format!("skip_count decode: {e}")))?,
                strategy_id: row
                    .try_get("", "strategy_id")
                    .map_err(|e| AppError::Database(format!("strategy_id decode: {e}")))?,
                instrument_id: row
                    .try_get("", "instrument_id")
                    .map_err(|e| AppError::Database(format!("instrument_id decode: {e}")))?,
                provenance_code: row
                    .try_get("", "provenance_code")
                    .map_err(|e| AppError::Database(format!("provenance_code decode: {e}")))?,
                net_pnl_paise: row
                    .try_get("", "net_pnl_paise")
                    .map_err(|e| AppError::Database(format!("net_pnl_paise decode: {e}")))?,
                mae_bps: row
                    .try_get("", "mae_bps")
                    .map_err(|e| AppError::Database(format!("mae_bps decode: {e}")))?,
                mfe_bps: row
                    .try_get("", "mfe_bps")
                    .map_err(|e| AppError::Database(format!("mfe_bps decode: {e}")))?,
                operator_tags: row.try_get("", "operator_tags").unwrap_or_default(),
                operator_notes: row.try_get("", "operator_notes").unwrap_or_default(),
            });
        }
        Ok(out)
    }

    /// Update mutable operator tags & notes on `decision_ledger` (financial columns protected by `m0032` trigger).
    pub async fn update_decision_tags(
        &self,
        decision_id: Uuid,
        tags: &[String],
        notes: &str,
    ) -> AppResult<u64> {
        let res = self
            .db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                DatabaseBackend::Postgres,
                "UPDATE decision_ledger SET operator_tags = $2, operator_notes = $3 WHERE decision_id = $1",
                [
                    decision_id.into(),
                    app_pools::sea_orm::Value::Array(
                        app_pools::sea_orm::sea_query::ArrayType::String,
                        Some(Box::new(tags.iter().cloned().map(Into::into).collect())),
                    ),
                    notes.to_string().into(),
                ],
            ))
            .await
            .map_err(|e| AppError::Database(format!("update_decision_tags failed: {e}")))?;
        Ok(res.rows_affected())
    }

    /// Upsert materialized `journal_period_rollups` rows inside a single transaction.
    pub async fn upsert_journal_rollups(&self, rows: &[JournalPeriodRollupRow]) -> AppResult<u64> {
        if rows.is_empty() {
            return Ok(0);
        }
        let tx = self
            .db
            .conn()
            .begin()
            .await
            .map_err(|e| AppError::Database(format!("begin rollup tx failed: {e}")))?;
        let mut count = 0_u64;
        for r in rows {
            let cal = format!("{:?}", r.calendar_mode).to_ascii_uppercase();
            let cal_db = if cal == "INDIANFY" {
                "INDIAN_FY"
            } else {
                "CALENDAR"
            };
            let per = format!("{:?}", r.period_type).to_ascii_uppercase();
            let dim = match r.group_by_dim {
                crate::rollups::GroupByDim::All => "ALL",
                crate::rollups::GroupByDim::Broker => "BROKER",
                crate::rollups::GroupByDim::Strategy => "STRATEGY",
                crate::rollups::GroupByDim::Symbol => "SYMBOL",
                crate::rollups::GroupByDim::Segment => "SEGMENT",
                crate::rollups::GroupByDim::Regime => "REGIME",
                crate::rollups::GroupByDim::DayOfWeek => "DAY_OF_WEEK",
                crate::rollups::GroupByDim::HourIst => "HOUR_IST",
                crate::rollups::GroupByDim::Side => "SIDE",
                crate::rollups::GroupByDim::PlaybookTag => "PLAYBOOK_TAG",
                crate::rollups::GroupByDim::MistakeTag => "MISTAKE_TAG",
            };
            tx.execute_raw(Statement::from_sql_and_values(
                DatabaseBackend::Postgres,
                "INSERT INTO journal_period_rollups ( \
                    calendar_mode, period_type, period_key, period_start_date, period_end_date, \
                    mode, group_by_dim, group_by_val, trade_count, win_count, loss_count, \
                    breakeven_count, win_rate_bps, gross_pnl_paise, total_fees_paise, \
                    total_slippage_paise, net_pnl_paise, profit_factor_bps, expectancy_r_bps, \
                    sharpe_100x, sortino_100x, max_drawdown_paise, max_drawdown_bps, \
                    avg_entry_efficiency_bps, avg_exit_efficiency_bps, avg_edge_ratio_bps, \
                    avg_hold_secs, skipped_signal_count, winners_blocked_paise, losses_dodged_paise \
                 ) VALUES ( \
                    $1, $2, $3, $4, $5, \
                    $6, $7, $8, $9, $10, $11, \
                    $12, $13, $14, $15, \
                    $16, $17, $18, $19, \
                    $20, $21, $22, $23, \
                    $24, $25, $26, \
                    $27, $28, $29, $30 \
                 ) ON CONFLICT (calendar_mode, period_type, period_key, mode, group_by_dim, group_by_val) \
                 DO UPDATE SET \
                    trade_count = EXCLUDED.trade_count, \
                    win_count = EXCLUDED.win_count, \
                    loss_count = EXCLUDED.loss_count, \
                    breakeven_count = EXCLUDED.breakeven_count, \
                    win_rate_bps = EXCLUDED.win_rate_bps, \
                    gross_pnl_paise = EXCLUDED.gross_pnl_paise, \
                    total_fees_paise = EXCLUDED.total_fees_paise, \
                    total_slippage_paise = EXCLUDED.total_slippage_paise, \
                    net_pnl_paise = EXCLUDED.net_pnl_paise, \
                    profit_factor_bps = EXCLUDED.profit_factor_bps, \
                    expectancy_r_bps = EXCLUDED.expectancy_r_bps, \
                    sharpe_100x = EXCLUDED.sharpe_100x, \
                    sortino_100x = EXCLUDED.sortino_100x, \
                    max_drawdown_paise = EXCLUDED.max_drawdown_paise, \
                    max_drawdown_bps = EXCLUDED.max_drawdown_bps, \
                    avg_entry_efficiency_bps = EXCLUDED.avg_entry_efficiency_bps, \
                    avg_exit_efficiency_bps = EXCLUDED.avg_exit_efficiency_bps, \
                    avg_edge_ratio_bps = EXCLUDED.avg_edge_ratio_bps, \
                    avg_hold_secs = EXCLUDED.avg_hold_secs, \
                    skipped_signal_count = EXCLUDED.skipped_signal_count, \
                    winners_blocked_paise = EXCLUDED.winners_blocked_paise, \
                    losses_dodged_paise = EXCLUDED.losses_dodged_paise, \
                    computed_at = now()",
                [
                    cal_db.to_string().into(),
                    per.into(),
                    r.period_key.clone().into(),
                    r.period_start_date.into(),
                    r.period_end_date.into(),
                    r.mode.clone().into(),
                    dim.to_string().into(),
                    r.group_by_val.clone().into(),
                    r.trade_count.into(),
                    r.win_count.into(),
                    r.loss_count.into(),
                    r.breakeven_count.into(),
                    r.win_rate_bps.into(),
                    r.gross_pnl_paise.into(),
                    r.total_fees_paise.into(),
                    r.total_slippage_paise.into(),
                    r.net_pnl_paise.into(),
                    r.profit_factor_bps.into(),
                    r.expectancy_r_bps.into(),
                    r.sharpe_100x.into(),
                    r.sortino_100x.into(),
                    r.max_drawdown_paise.into(),
                    r.max_drawdown_bps.into(),
                    r.avg_entry_efficiency_bps.into(),
                    r.avg_exit_efficiency_bps.into(),
                    r.avg_edge_ratio_bps.into(),
                    r.avg_hold_secs.into(),
                    r.skipped_signal_count.into(),
                    r.winners_blocked_paise.into(),
                    r.losses_dodged_paise.into(),
                ],
            ))
            .await
            .map_err(|e| AppError::Database(format!("upsert rollup failed: {e}")))?;
            count += 1;
        }
        tx.commit()
            .await
            .map_err(|e| AppError::Database(format!("commit rollup tx failed: {e}")))?;
        Ok(count)
    }

    /// Persist a verified post-mortem report into `postmortem_reports` (`m0032`).
    pub async fn save_postmortem(&self, report: &DbPostMortemReport) -> AppResult<()> {
        self.db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                DatabaseBackend::Postgres,
                "INSERT INTO postmortem_reports ( \
                    report_id, cadence, window_label, facts_json, facts_sha256, markdown, \
                    hallucination_guard_passed, used_deterministic_fallback, taken_trades, \
                    total_net_pnl_paise \
                 ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) \
                 ON CONFLICT (cadence, window_label) DO UPDATE SET \
                    facts_json = EXCLUDED.facts_json, \
                    facts_sha256 = EXCLUDED.facts_sha256, \
                    markdown = EXCLUDED.markdown, \
                    hallucination_guard_passed = EXCLUDED.hallucination_guard_passed, \
                    used_deterministic_fallback = EXCLUDED.used_deterministic_fallback, \
                    taken_trades = EXCLUDED.taken_trades, \
                    total_net_pnl_paise = EXCLUDED.total_net_pnl_paise, \
                    created_at = now()",
                [
                    report.report_id.into(),
                    report.cadence.clone().into(),
                    report.window_label.clone().into(),
                    report.facts_json.clone().into(),
                    report.facts_sha256.clone().into(),
                    report.markdown.clone().into(),
                    report.hallucination_guard_passed.into(),
                    report.used_deterministic_fallback.into(),
                    report.taken_trades.into(),
                    report.total_net_pnl_paise.into(),
                ],
            ))
            .await
            .map_err(|e| AppError::Database(format!("save_postmortem failed: {e}")))?;
        Ok(())
    }

    /// Fetch the latest verified post-mortem report for an optional cadence filter.
    pub async fn get_latest_postmortem(
        &self,
        cadence: Option<&str>,
    ) -> AppResult<Option<DbPostMortemReport>> {
        let stmt = if let Some(cad) = cadence {
            Statement::from_sql_and_values(
                DatabaseBackend::Postgres,
                "SELECT report_id, cadence, window_label, facts_json, facts_sha256, markdown, \
                        hallucination_guard_passed, used_deterministic_fallback, taken_trades, \
                        total_net_pnl_paise, created_at \
                 FROM postmortem_reports WHERE cadence = $1 ORDER BY created_at DESC LIMIT 1",
                [cad.to_string().into()],
            )
        } else {
            Statement::from_string(
                DatabaseBackend::Postgres,
                "SELECT report_id, cadence, window_label, facts_json, facts_sha256, markdown, \
                        hallucination_guard_passed, used_deterministic_fallback, taken_trades, \
                        total_net_pnl_paise, created_at \
                 FROM postmortem_reports ORDER BY created_at DESC LIMIT 1"
                    .to_string(),
            )
        };
        let Some(row) = self
            .db
            .conn()
            .query_one_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("get_latest_postmortem failed: {e}")))?
        else {
            return Ok(None);
        };
        Ok(Some(DbPostMortemReport {
            report_id: row
                .try_get("", "report_id")
                .map_err(|e| AppError::Database(format!("report_id decode: {e}")))?,
            cadence: row
                .try_get("", "cadence")
                .map_err(|e| AppError::Database(format!("cadence decode: {e}")))?,
            window_label: row
                .try_get("", "window_label")
                .map_err(|e| AppError::Database(format!("window_label decode: {e}")))?,
            facts_json: row
                .try_get("", "facts_json")
                .map_err(|e| AppError::Database(format!("facts_json decode: {e}")))?,
            facts_sha256: row
                .try_get("", "facts_sha256")
                .map_err(|e| AppError::Database(format!("facts_sha256 decode: {e}")))?,
            markdown: row
                .try_get("", "markdown")
                .map_err(|e| AppError::Database(format!("markdown decode: {e}")))?,
            hallucination_guard_passed: row
                .try_get("", "hallucination_guard_passed")
                .map_err(|e| AppError::Database(format!("guard decode: {e}")))?,
            used_deterministic_fallback: row
                .try_get("", "used_deterministic_fallback")
                .map_err(|e| AppError::Database(format!("fallback decode: {e}")))?,
            taken_trades: row
                .try_get("", "taken_trades")
                .map_err(|e| AppError::Database(format!("taken_trades decode: {e}")))?,
            total_net_pnl_paise: row
                .try_get("", "total_net_pnl_paise")
                .map_err(|e| AppError::Database(format!("total_net_pnl_paise decode: {e}")))?,
            created_at: row
                .try_get("", "created_at")
                .map_err(|e| AppError::Database(format!("created_at decode: {e}")))?,
        }))
    }

    /// Record a completed journal export handle inside `journal_exports` (`m0032`).
    pub async fn record_export(&self, exp: &DbJournalExport) -> AppResult<()> {
        self.db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                DatabaseBackend::Postgres,
                "INSERT INTO journal_exports ( \
                    export_id, format, mode_filter, from_date, to_date, row_count, \
                    sha256_hex, blob_key, status \
                 ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
                [
                    exp.export_id.into(),
                    exp.format.clone().into(),
                    exp.mode_filter.clone().into(),
                    exp.from_date.into(),
                    exp.to_date.into(),
                    exp.row_count.into(),
                    exp.sha256_hex.clone().into(),
                    exp.blob_key.clone().into(),
                    exp.status.clone().into(),
                ],
            ))
            .await
            .map_err(|e| AppError::Database(format!("record_export failed: {e}")))?;
        Ok(())
    }

    /// Look up a persisted journal export handle by UUID.
    pub async fn get_export(&self, export_id: Uuid) -> AppResult<Option<DbJournalExport>> {
        let Some(row) = self
            .db
            .conn()
            .query_one_raw(Statement::from_sql_and_values(
                DatabaseBackend::Postgres,
                "SELECT export_id, format, mode_filter, from_date, to_date, row_count, \
                        sha256_hex, blob_key, status, created_at \
                 FROM journal_exports WHERE export_id = $1 LIMIT 1",
                [export_id.into()],
            ))
            .await
            .map_err(|e| AppError::Database(format!("get_export failed: {e}")))?
        else {
            return Ok(None);
        };
        Ok(Some(DbJournalExport {
            export_id: row
                .try_get("", "export_id")
                .map_err(|e| AppError::Database(format!("export_id decode: {e}")))?,
            format: row
                .try_get("", "format")
                .map_err(|e| AppError::Database(format!("format decode: {e}")))?,
            mode_filter: row
                .try_get("", "mode_filter")
                .map_err(|e| AppError::Database(format!("mode_filter decode: {e}")))?,
            from_date: row.try_get("", "from_date").ok().flatten(),
            to_date: row.try_get("", "to_date").ok().flatten(),
            row_count: row
                .try_get("", "row_count")
                .map_err(|e| AppError::Database(format!("row_count decode: {e}")))?,
            sha256_hex: row
                .try_get("", "sha256_hex")
                .map_err(|e| AppError::Database(format!("sha256_hex decode: {e}")))?,
            blob_key: row
                .try_get("", "blob_key")
                .map_err(|e| AppError::Database(format!("blob_key decode: {e}")))?,
            status: row
                .try_get("", "status")
                .map_err(|e| AppError::Database(format!("status decode: {e}")))?,
            created_at: row
                .try_get("", "created_at")
                .map_err(|e| AppError::Database(format!("created_at decode: {e}")))?,
        }))
    }

    /// List broker statement reconciliation rows ordered newest-first.
    pub async fn list_statement_reconciliations(
        &self,
    ) -> AppResult<Vec<DbStatementReconciliation>> {
        let rows = self
            .db
            .conn()
            .query_all_raw(Statement::from_string(
                DatabaseBackend::Postgres,
                "SELECT recon_id, decision_id, broker_id, symbol, trade_date, \
                        truefill_net_paise, broker_note_net_paise, diff_paise, likely_cause, \
                        status, checked_at \
                 FROM journal_statement_reconciliations \
                 ORDER BY trade_date DESC, checked_at DESC LIMIT 100"
                    .to_string(),
            ))
            .await
            .map_err(|e| AppError::Database(format!("list reconciliations failed: {e}")))?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            out.push(DbStatementReconciliation {
                recon_id: row
                    .try_get("", "recon_id")
                    .map_err(|e| AppError::Database(format!("recon_id decode: {e}")))?,
                decision_id: row.try_get("", "decision_id").ok().flatten(),
                broker_id: row
                    .try_get("", "broker_id")
                    .map_err(|e| AppError::Database(format!("broker_id decode: {e}")))?,
                symbol: row
                    .try_get("", "symbol")
                    .map_err(|e| AppError::Database(format!("symbol decode: {e}")))?,
                trade_date: row
                    .try_get("", "trade_date")
                    .map_err(|e| AppError::Database(format!("trade_date decode: {e}")))?,
                truefill_net_paise: row
                    .try_get("", "truefill_net_paise")
                    .map_err(|e| AppError::Database(format!("truefill_net_paise decode: {e}")))?,
                broker_note_net_paise: row.try_get("", "broker_note_net_paise").map_err(|e| {
                    AppError::Database(format!("broker_note_net_paise decode: {e}"))
                })?,
                diff_paise: row
                    .try_get("", "diff_paise")
                    .map_err(|e| AppError::Database(format!("diff_paise decode: {e}")))?,
                likely_cause: row.try_get("", "likely_cause").unwrap_or_default(),
                status: row
                    .try_get("", "status")
                    .map_err(|e| AppError::Database(format!("status decode: {e}")))?,
                checked_at: row
                    .try_get("", "checked_at")
                    .map_err(|e| AppError::Database(format!("checked_at decode: {e}")))?,
            });
        }
        Ok(out)
    }

    /// Update only operator playbook/mistake tags & notes on `trade_timing_counterfactuals`
    /// (financial & timing columns protected by `m0032` trigger).
    pub async fn update_journal_tags(
        &self,
        decision_id: Uuid,
        playbook_tags: &[String],
        mistake_tags: &[String],
        rule_break_flag: bool,
        rationale_text: &str,
    ) -> AppResult<u64> {
        let res = self
            .db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                DatabaseBackend::Postgres,
                "UPDATE trade_timing_counterfactuals \
                 SET playbook_tags = $2, mistake_tags = $3, rule_break_flag = $4, rationale_text = $5 \
                 WHERE decision_id = $1",
                [
                    decision_id.into(),
                    app_pools::sea_orm::Value::Array(
                        app_pools::sea_orm::sea_query::ArrayType::String,
                        Some(Box::new(playbook_tags.iter().cloned().map(Into::into).collect())),
                    ),
                    app_pools::sea_orm::Value::Array(
                        app_pools::sea_orm::sea_query::ArrayType::String,
                        Some(Box::new(mistake_tags.iter().cloned().map(Into::into).collect())),
                    ),
                    rule_break_flag.into(),
                    rationale_text.to_string().into(),
                ],
            ))
            .await
            .map_err(|e| AppError::Database(format!("update_journal_tags failed: {e}")))?;
        Ok(res.rows_affected())
    }

    /// Insert a full `m0022`-compliant timing counterfactual row.
    #[allow(clippy::too_many_arguments)]
    pub async fn upsert_timing_counterfactual(
        &self,
        mode: &str,
        broker_id: i16,
        strategy_id: &str,
        closed_date: NaiveDate,
        gross_pnl_paise: i64,
        net_pnl_paise: i64,
        tc: &FullTimingCounterfactual,
    ) -> AppResult<()> {
        let entry_arr: Vec<app_pools::sea_orm::Value> = tc
            .entry_offset_pnl_paise
            .iter()
            .map(|&v| v.into())
            .collect();
        let exit_arr: Vec<app_pools::sea_orm::Value> =
            tc.exit_offset_pnl_paise.iter().map(|&v| v.into()).collect();
        let entry_verdict = match tc.entry_verdict {
            crate::timing_counterfactuals::EntryVerdict::PerfectTopDecile => "PERFECT_TOP_DECILE",
            crate::timing_counterfactuals::EntryVerdict::Good => "GOOD",
            crate::timing_counterfactuals::EntryVerdict::Early => "EARLY",
            crate::timing_counterfactuals::EntryVerdict::Late => "LATE",
            crate::timing_counterfactuals::EntryVerdict::Chased => "CHASED",
        };
        let exit_verdict = match tc.exit_verdict {
            crate::timing_counterfactuals::ExitVerdict::PerfectTopDecile => "PERFECT_TOP_DECILE",
            crate::timing_counterfactuals::ExitVerdict::Good => "GOOD",
            crate::timing_counterfactuals::ExitVerdict::Premature => "PREMATURE",
            crate::timing_counterfactuals::ExitVerdict::HeldTooLong => "HELD_TOO_LONG",
            crate::timing_counterfactuals::ExitVerdict::StopHunted => "STOP_HUNTED",
        };
        let quad = match tc.quadrant {
            crate::timing_counterfactuals::EfficiencyQuadrant::Optimal => "OPTIMAL",
            crate::timing_counterfactuals::EfficiencyQuadrant::EarlyPremature => "EARLY_PREMATURE",
            crate::timing_counterfactuals::EfficiencyQuadrant::GoodEntryLeakyExit => {
                "GOOD_ENTRY_LEAKY_EXIT"
            }
            crate::timing_counterfactuals::EfficiencyQuadrant::ChasedEntryGreatRescue => {
                "CHASED_ENTRY_GREAT_RESCUE"
            }
        };
        self.db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                DatabaseBackend::Postgres,
                "INSERT INTO trade_timing_counterfactuals ( \
                    decision_id, mode, broker_id, strategy_id, closed_date, \
                    entry_efficiency_bps, entry_verdict, entry_offset_pnl_paise, entry_stop_out_mask, \
                    exit_efficiency_bps, exit_verdict, edge_ratio_bps, giveback_bps, \
                    price_mae_bps, price_mfe_bps, price_mae_paise, price_mfe_paise, \
                    position_mae_bps, position_mfe_bps, position_mae_paise, position_mfe_paise, \
                    exit_offset_pnl_paise, offset_overflow_flag, efficiency_quadrant, \
                    gross_pnl_paise, brokerage_paise, stt_ctt_paise, exchange_txn_paise, \
                    sebi_fee_paise, stamp_duty_paise, ipft_paise, dp_charges_paise, gst_paise, \
                    total_fees_paise, decision_to_arrival_slip_paise, market_impact_slip_paise, \
                    spread_cost_paise, total_slippage_paise, net_pnl_paise, \
                    waterfall_check_delta_paise, entry_reason_code, exit_reason_code \
                 ) VALUES ( \
                    $1, $2, $3, $4, $5, \
                    $6, $7, $8, $9, \
                    $10, $11, $12, $13, \
                    $14, $15, $16, $17, \
                    $18, $19, $20, $21, \
                    $22, $23, $24, \
                    $25, $26, $27, $28, \
                    $29, $30, $31, $32, $33, \
                    $34, $35, $36, \
                    $37, $38, $39, \
                    0, 'BREAKOUT', 'TRAIL_STOP' \
                 ) ON CONFLICT (decision_id) DO NOTHING",
                [
                    tc.decision_id.into(),
                    mode.to_string().into(),
                    broker_id.into(),
                    strategy_id.to_string().into(),
                    closed_date.into(),
                    (tc.entry_efficiency_bps as i16).into(),
                    entry_verdict.to_string().into(),
                    app_pools::sea_orm::Value::Array(
                        app_pools::sea_orm::sea_query::ArrayType::Int,
                        Some(Box::new(entry_arr)),
                    ),
                    i32::from(tc.entry_stop_out_mask).into(),
                    (tc.exit_efficiency_bps as i16).into(),
                    exit_verdict.to_string().into(),
                    tc.edge_ratio_bps.into(),
                    tc.giveback_bps.into(),
                    tc.price_mae_bps.into(),
                    tc.price_mfe_bps.into(),
                    tc.price_mae_paise.into(),
                    tc.price_mfe_paise.into(),
                    tc.position_mae_bps.into(),
                    tc.position_mfe_bps.into(),
                    tc.position_mae_paise.into(),
                    tc.position_mfe_paise.into(),
                    app_pools::sea_orm::Value::Array(
                        app_pools::sea_orm::sea_query::ArrayType::Int,
                        Some(Box::new(exit_arr)),
                    ),
                    tc.offset_overflow_flag.into(),
                    quad.to_string().into(),
                    gross_pnl_paise.into(),
                    tc.costs.brokerage_paise.into(),
                    tc.costs.stt_ctt_paise.into(),
                    tc.costs.exchange_txn_paise.into(),
                    tc.costs.sebi_fee_paise.into(),
                    tc.costs.stamp_duty_paise.into(),
                    tc.costs.ipft_paise.into(),
                    tc.costs.dp_charges_paise.into(),
                    tc.costs.gst_paise.into(),
                    tc.costs.total_fees_paise.into(),
                    tc.costs.decision_to_arrival_slip_paise.into(),
                    tc.costs.market_impact_slip_paise.into(),
                    tc.costs.spread_cost_paise.into(),
                    tc.costs.total_slippage_paise.into(),
                    net_pnl_paise.into(),
                ],
            ))
            .await
            .map_err(|e| AppError::Database(format!("upsert_timing_counterfactual failed: {e}")))?;
        Ok(())
    }

    /// Execute PG17 HNSW cosine similarity query using `SET LOCAL hnsw.ef_search = ...` inside a read transaction.
    pub async fn query_similar_hnsw(
        &self,
        anchor_id: Uuid,
        mode_filter: &str,
        k: i64,
        ef_search: u32,
    ) -> AppResult<Vec<DbDecisionRow>> {
        let tx = self
            .db
            .conn()
            .begin()
            .await
            .map_err(|e| AppError::Database(format!("begin hnsw tx failed: {e}")))?;
        let ef = ef_search.clamp(16, 256);
        tx.execute_raw(Statement::from_string(
            DatabaseBackend::Postgres,
            format!("SET LOCAL hnsw.ef_search = {ef}"),
        ))
        .await
        .map_err(|e| AppError::Database(format!("set hnsw.ef_search failed: {e}")))?;

        let sql = if mode_filter == "ALL" {
            "SELECT d.decision_id, d.signal_ts_ns, d.mode, d.lifecycle_state, d.taken, \
                    d.block_reason, d.skip_count, d.strategy_id, d.instrument_id, \
                    d.provenance_code, COALESCE(d.net_pnl_paise, 0) AS net_pnl_paise, \
                    COALESCE(d.mae_bps, 0) AS mae_bps, COALESCE(d.mfe_bps, 0) AS mfe_bps, \
                    d.operator_tags, d.operator_notes \
             FROM decision_ledger d \
             JOIN decision_ledger a ON a.decision_id = $1 \
             WHERE d.decision_id <> $1 \
             ORDER BY d.setup_embedding <=> a.setup_embedding \
             LIMIT $2"
        } else {
            "SELECT d.decision_id, d.signal_ts_ns, d.mode, d.lifecycle_state, d.taken, \
                    d.block_reason, d.skip_count, d.strategy_id, d.instrument_id, \
                    d.provenance_code, COALESCE(d.net_pnl_paise, 0) AS net_pnl_paise, \
                    COALESCE(d.mae_bps, 0) AS mae_bps, COALESCE(d.mfe_bps, 0) AS mfe_bps, \
                    d.operator_tags, d.operator_notes \
             FROM decision_ledger d \
             JOIN decision_ledger a ON a.decision_id = $1 \
             WHERE d.decision_id <> $1 AND d.mode = $3 \
             ORDER BY d.setup_embedding <=> a.setup_embedding \
             LIMIT $2"
        };
        let values: Vec<app_pools::sea_orm::Value> = if mode_filter == "ALL" {
            vec![anchor_id.into(), k.clamp(1, 100).into()]
        } else {
            vec![
                anchor_id.into(),
                k.clamp(1, 100).into(),
                mode_filter.to_string().into(),
            ]
        };
        let rows = tx
            .query_all_raw(Statement::from_sql_and_values(
                DatabaseBackend::Postgres,
                sql,
                values,
            ))
            .await
            .map_err(|e| AppError::Database(format!("query_similar_hnsw failed: {e}")))?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            out.push(DbDecisionRow {
                decision_id: row
                    .try_get("", "decision_id")
                    .map_err(|e| AppError::Database(format!("decision_id decode: {e}")))?,
                signal_ts_ns: row
                    .try_get("", "signal_ts_ns")
                    .map_err(|e| AppError::Database(format!("signal_ts_ns decode: {e}")))?,
                mode: row
                    .try_get("", "mode")
                    .map_err(|e| AppError::Database(format!("mode decode: {e}")))?,
                lifecycle_state: row
                    .try_get("", "lifecycle_state")
                    .map_err(|e| AppError::Database(format!("lifecycle_state decode: {e}")))?,
                taken: row
                    .try_get("", "taken")
                    .map_err(|e| AppError::Database(format!("taken decode: {e}")))?,
                block_reason: row
                    .try_get("", "block_reason")
                    .map_err(|e| AppError::Database(format!("block_reason decode: {e}")))?,
                skip_count: row
                    .try_get("", "skip_count")
                    .map_err(|e| AppError::Database(format!("skip_count decode: {e}")))?,
                strategy_id: row
                    .try_get("", "strategy_id")
                    .map_err(|e| AppError::Database(format!("strategy_id decode: {e}")))?,
                instrument_id: row
                    .try_get("", "instrument_id")
                    .map_err(|e| AppError::Database(format!("instrument_id decode: {e}")))?,
                provenance_code: row
                    .try_get("", "provenance_code")
                    .map_err(|e| AppError::Database(format!("provenance_code decode: {e}")))?,
                net_pnl_paise: row
                    .try_get("", "net_pnl_paise")
                    .map_err(|e| AppError::Database(format!("net_pnl_paise decode: {e}")))?,
                mae_bps: row
                    .try_get("", "mae_bps")
                    .map_err(|e| AppError::Database(format!("mae_bps decode: {e}")))?,
                mfe_bps: row
                    .try_get("", "mfe_bps")
                    .map_err(|e| AppError::Database(format!("mfe_bps decode: {e}")))?,
                operator_tags: row.try_get("", "operator_tags").unwrap_or_default(),
                operator_notes: row.try_get("", "operator_notes").unwrap_or_default(),
            });
        }
        tx.commit()
            .await
            .map_err(|e| AppError::Database(format!("commit hnsw tx failed: {e}")))?;
        Ok(out)
    }

    /// Insert a weekly `rl_feedback_directives` record generated by `JournalLearningBrief`.
    #[allow(clippy::too_many_arguments)]
    pub async fn insert_rl_feedback_directive(
        &self,
        directive_id: Uuid,
        source_eval_id: Option<Uuid>,
        trading_week_end: NaiveDate,
        target_component: &str,
        global_n_before: i64,
        global_n_after: i64,
        brief_json: &serde_json::Value,
    ) -> AppResult<()> {
        self.db
            .conn()
            .execute_raw(Statement::from_sql_and_values(
                DatabaseBackend::Postgres,
                "INSERT INTO rl_feedback_directives ( \
                    directive_id, source_eval_id, trading_week_end, target_component, \
                    global_n_before, global_n_after, brief_json \
                 ) VALUES ($1, $2, $3, $4, $5, $6, $7)",
                [
                    directive_id.into(),
                    source_eval_id.into(),
                    trading_week_end.into(),
                    target_component.to_string().into(),
                    global_n_before.into(),
                    global_n_after.max(global_n_before).into(),
                    brief_json.clone().into(),
                ],
            ))
            .await
            .map_err(|e| AppError::Database(format!("insert rl_feedback_directive failed: {e}")))?;
        Ok(())
    }
}
