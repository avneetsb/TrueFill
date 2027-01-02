//! m0022: multi-period journal rollups, entry/exit timing counterfactuals, RL snapshots, and data analytics & 4-stage readiness gates (8 tables).

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                r#"
CREATE TABLE IF NOT EXISTS journal_period_rollups (
    rollup_id                BIGSERIAL PRIMARY KEY,
    calendar_mode            TEXT NOT NULL CHECK (calendar_mode IN ('CALENDAR','INDIAN_FY')),
    period_type              TEXT NOT NULL CHECK (period_type IN ('DAILY','WEEKLY','MONTHLY','YEARLY')),
    period_key               TEXT NOT NULL,
    period_start_date        DATE NOT NULL,
    period_end_date          DATE NOT NULL CHECK (period_end_date >= period_start_date),
    mode                     TEXT NOT NULL CHECK (mode IN ('LIVE','PAPER','SHADOW')),
    group_by_dim             TEXT NOT NULL CHECK (group_by_dim IN (
        'ALL','BROKER','STRATEGY','SYMBOL','SEGMENT','REGIME',
        'DAY_OF_WEEK','HOUR_IST','SIDE','PLAYBOOK_TAG','MISTAKE_TAG'
    )),
    group_by_val             TEXT NOT NULL,
    trade_count              INTEGER NOT NULL DEFAULT 0 CHECK (trade_count >= 0),
    win_count                INTEGER NOT NULL DEFAULT 0 CHECK (win_count >= 0),
    loss_count               INTEGER NOT NULL DEFAULT 0 CHECK (loss_count >= 0),
    breakeven_count          INTEGER NOT NULL DEFAULT 0 CHECK (breakeven_count >= 0),
    win_rate_bps             INTEGER NOT NULL DEFAULT 0 CHECK (win_rate_bps BETWEEN 0 AND 10000),
    gross_pnl_paise          BIGINT NOT NULL DEFAULT 0,
    total_fees_paise         BIGINT NOT NULL DEFAULT 0 CHECK (total_fees_paise >= 0),
    total_slippage_paise     BIGINT NOT NULL DEFAULT 0,
    net_pnl_paise            BIGINT NOT NULL DEFAULT 0,
    profit_factor_bps        INTEGER NOT NULL DEFAULT 0 CHECK (profit_factor_bps >= 0),
    expectancy_r_bps         INTEGER NOT NULL DEFAULT 0,
    sharpe_100x              INTEGER NOT NULL DEFAULT 0,
    sortino_100x             INTEGER NOT NULL DEFAULT 0,
    max_drawdown_paise       BIGINT NOT NULL DEFAULT 0 CHECK (max_drawdown_paise >= 0),
    max_drawdown_bps         INTEGER NOT NULL DEFAULT 0 CHECK (max_drawdown_bps >= 0),
    avg_entry_efficiency_bps INTEGER NOT NULL DEFAULT 0 CHECK (avg_entry_efficiency_bps BETWEEN 0 AND 10000),
    avg_exit_efficiency_bps  INTEGER NOT NULL DEFAULT 0 CHECK (avg_exit_efficiency_bps BETWEEN 0 AND 10000),
    avg_edge_ratio_bps       INTEGER NOT NULL DEFAULT 0 CHECK (avg_edge_ratio_bps >= 0),
    avg_hold_secs            INTEGER NOT NULL DEFAULT 0 CHECK (avg_hold_secs >= 0),
    skipped_signal_count     INTEGER NOT NULL DEFAULT 0 CHECK (skipped_signal_count >= 0),
    winners_blocked_paise    BIGINT NOT NULL DEFAULT 0 CHECK (winners_blocked_paise >= 0),
    losses_dodged_paise      BIGINT NOT NULL DEFAULT 0 CHECK (losses_dodged_paise >= 0),
    computed_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (calendar_mode, period_type, period_key, mode, group_by_dim, group_by_val),
    CONSTRAINT chk_rollup_counts_sum CHECK (win_count + loss_count + breakeven_count = trade_count),
    CONSTRAINT chk_rollup_net_eq CHECK (gross_pnl_paise - total_fees_paise = net_pnl_paise)
);

CREATE INDEX IF NOT EXISTS idx_jpr_lookup
    ON journal_period_rollups (calendar_mode, period_type, period_start_date DESC, mode, group_by_dim);

CREATE TABLE IF NOT EXISTS trade_timing_counterfactuals (
    decision_id                       UUID PRIMARY KEY,
    decision_month                    DATE NOT NULL DEFAULT date_trunc('month', now())::date,
    mode                              TEXT NOT NULL CHECK (mode IN ('LIVE','PAPER','SHADOW')),
    broker_id                         SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3, 255)),
    strategy_id                       TEXT NOT NULL,
    closed_date                       DATE NOT NULL,
    hold_secs                         INTEGER NOT NULL DEFAULT 0 CHECK (hold_secs >= 0),
    entry_efficiency_bps              SMALLINT NOT NULL CHECK (entry_efficiency_bps BETWEEN 0 AND 10000),
    entry_verdict                     TEXT NOT NULL CHECK (entry_verdict IN ('PERFECT_TOP_DECILE','GOOD','EARLY','LATE','CHASED')),
    entry_offset_pnl_paise            INT[] NOT NULL CHECK (array_length(entry_offset_pnl_paise, 1) = 13),
    entry_stop_out_mask               INT NOT NULL DEFAULT 0 CHECK (entry_stop_out_mask BETWEEN 0 AND 8191),
    exit_efficiency_bps               SMALLINT NOT NULL CHECK (exit_efficiency_bps BETWEEN 0 AND 10000),
    exit_verdict                      TEXT NOT NULL CHECK (exit_verdict IN ('PERFECT_TOP_DECILE','GOOD','PREMATURE','HELD_TOO_LONG','STOP_HUNTED')),
    edge_ratio_bps                    INTEGER NOT NULL DEFAULT 0 CHECK (edge_ratio_bps >= 0),
    giveback_bps                      INTEGER NOT NULL DEFAULT 0 CHECK (giveback_bps >= 0),
    price_mae_bps                     INTEGER NOT NULL DEFAULT 0 CHECK (price_mae_bps >= 0),
    price_mfe_bps                     INTEGER NOT NULL DEFAULT 0 CHECK (price_mfe_bps >= 0),
    price_mae_paise                   BIGINT NOT NULL DEFAULT 0 CHECK (price_mae_paise >= 0),
    price_mfe_paise                   BIGINT NOT NULL DEFAULT 0 CHECK (price_mfe_paise >= 0),
    position_mae_bps                  INTEGER NOT NULL DEFAULT 0 CHECK (position_mae_bps >= 0),
    position_mfe_bps                  INTEGER NOT NULL DEFAULT 0 CHECK (position_mfe_bps >= 0),
    position_mae_paise                BIGINT NOT NULL DEFAULT 0 CHECK (position_mae_paise >= 0),
    position_mfe_paise                BIGINT NOT NULL DEFAULT 0 CHECK (position_mfe_paise >= 0),
    exit_offset_pnl_paise             INT[] NOT NULL CHECK (array_length(exit_offset_pnl_paise, 1) = 14),
    offset_overflow_flag              BOOLEAN NOT NULL DEFAULT false,
    efficiency_quadrant               TEXT NOT NULL CHECK (efficiency_quadrant IN (
        'OPTIMAL','EARLY_PREMATURE','GOOD_ENTRY_LEAKY_EXIT','CHASED_ENTRY_GREAT_RESCUE'
    )),
    gross_pnl_paise                   BIGINT NOT NULL,
    brokerage_paise                   BIGINT NOT NULL DEFAULT 0 CHECK (brokerage_paise >= 0),
    stt_ctt_paise                     BIGINT NOT NULL DEFAULT 0 CHECK (stt_ctt_paise >= 0),
    exchange_txn_paise                BIGINT NOT NULL DEFAULT 0 CHECK (exchange_txn_paise >= 0),
    sebi_fee_paise                    BIGINT NOT NULL DEFAULT 0 CHECK (sebi_fee_paise >= 0),
    stamp_duty_paise                  BIGINT NOT NULL DEFAULT 0 CHECK (stamp_duty_paise >= 0),
    ipft_paise                        BIGINT NOT NULL DEFAULT 0 CHECK (ipft_paise >= 0),
    dp_charges_paise                  BIGINT NOT NULL DEFAULT 0 CHECK (dp_charges_paise >= 0),
    gst_paise                         BIGINT NOT NULL DEFAULT 0 CHECK (gst_paise >= 0),
    total_fees_paise                  BIGINT NOT NULL DEFAULT 0 CHECK (total_fees_paise >= 0),
    decision_to_arrival_slip_paise    BIGINT NOT NULL DEFAULT 0,
    market_impact_slip_paise          BIGINT NOT NULL DEFAULT 0,
    spread_cost_paise                 BIGINT NOT NULL DEFAULT 0,
    total_slippage_paise              BIGINT NOT NULL DEFAULT 0,
    net_pnl_paise                     BIGINT NOT NULL,
    fee_drag_bps                      INTEGER NOT NULL DEFAULT 0 CHECK (fee_drag_bps >= 0),
    waterfall_check_delta_paise       BIGINT NOT NULL DEFAULT 0 CHECK (waterfall_check_delta_paise = 0),
    entry_reason_code                 TEXT NOT NULL CHECK (entry_reason_code IN (
        'BREAKOUT','VWAP_RECLAIM','IV_CRUSH','ORDER_FLOW_IMBALANCE',
        'REGIME_SWITCH','MEAN_REVERSION','MOMENTUM_CONTINUATION',
        'VOL_EXPANSION','GAMMA_SCALP','MANUAL_ENTRY'
    )),
    exit_reason_code                  TEXT NOT NULL CHECK (exit_reason_code IN (
        'TARGET_HIT','TRAIL_STOP','HARD_SL','TIME_EXIT','EOD_SQUARE_OFF',
        'ML_EXIT_ALERT','REGIME_FLIP','MANUAL_CLOSE','KILL_SWITCH'
    )),
    rationale_text                    TEXT NOT NULL DEFAULT '',
    playbook_tags                     TEXT[] NOT NULL DEFAULT '{}',
    mistake_tags                      TEXT[] NOT NULL DEFAULT '{}',
    rule_break_flag                   BOOLEAN NOT NULL DEFAULT false,
    what_if_followed_plan_delta_paise BIGINT NOT NULL DEFAULT 0,
    evaluated_at                      TIMESTAMPTZ NOT NULL DEFAULT now(),
    FOREIGN KEY (decision_id, decision_month) REFERENCES decision_ledger(decision_id, signal_month),
    CONSTRAINT chk_ttc_fee_sum CHECK (
        brokerage_paise + stt_ctt_paise + exchange_txn_paise + sebi_fee_paise
        + stamp_duty_paise + ipft_paise + dp_charges_paise + gst_paise = total_fees_paise
    ),
    CONSTRAINT chk_ttc_slip_sum CHECK (
        decision_to_arrival_slip_paise + market_impact_slip_paise + spread_cost_paise = total_slippage_paise
    ),
    CONSTRAINT chk_ttc_net_exact CHECK (
        gross_pnl_paise - total_fees_paise = net_pnl_paise
    )
);

CREATE INDEX IF NOT EXISTS idx_ttc_strategy_date
    ON trade_timing_counterfactuals (strategy_id, closed_date DESC, mode);
CREATE INDEX IF NOT EXISTS idx_ttc_quadrant
    ON trade_timing_counterfactuals (efficiency_quadrant, closed_date DESC);
CREATE INDEX IF NOT EXISTS idx_ttc_playbook_gin
    ON trade_timing_counterfactuals USING gin (playbook_tags);
CREATE INDEX IF NOT EXISTS idx_ttc_mistake_gin
    ON trade_timing_counterfactuals USING gin (mistake_tags);

CREATE TABLE IF NOT EXISTS rl_learning_snapshots (
    snapshot_id                  UUID PRIMARY KEY,
    entity_kind                  TEXT NOT NULL CHECK (entity_kind IN ('MODEL','STRATEGY')),
    entity_id                    TEXT NOT NULL,
    generation_num               INTEGER NOT NULL CHECK (generation_num >= 1),
    version_label                TEXT NOT NULL,
    model_or_ir_hash             BYTEA NOT NULL CHECK (octet_length(model_or_ir_hash) = 32),
    parent_snapshot_id           UUID REFERENCES rl_learning_snapshots(snapshot_id),
    eval_window_start            DATE NOT NULL,
    eval_window_end              DATE NOT NULL CHECK (eval_window_end >= eval_window_start),
    brier_score                  REAL CHECK (brier_score IS NULL OR (brier_score >= 0.0 AND brier_score <= 1.0)),
    accuracy_bps                 INTEGER NOT NULL DEFAULT 0 CHECK (accuracy_bps BETWEEN 0 AND 10000),
    profit_factor_bps            INTEGER NOT NULL DEFAULT 0 CHECK (profit_factor_bps >= 0),
    win_rate_bps                 INTEGER NOT NULL DEFAULT 0 CHECK (win_rate_bps BETWEEN 0 AND 10000),
    sharpe_100x                  INTEGER NOT NULL DEFAULT 0,
    sortino_100x                 INTEGER NOT NULL DEFAULT 0,
    max_dd_bps                   INTEGER NOT NULL DEFAULT 0 CHECK (max_dd_bps >= 0),
    avg_entry_efficiency_bps     INTEGER NOT NULL DEFAULT 0 CHECK (avg_entry_efficiency_bps BETWEEN 0 AND 10000),
    avg_exit_efficiency_bps      INTEGER NOT NULL DEFAULT 0 CHECK (avg_exit_efficiency_bps BETWEEN 0 AND 10000),
    avg_slippage_bps             INTEGER NOT NULL DEFAULT 0,
    net_expectancy_r_bps         INTEGER NOT NULL DEFAULT 0,
    rl_episodes_trained          BIGINT NOT NULL DEFAULT 0 CHECK (rl_episodes_trained >= 0),
    skipped_fraction_bps         INTEGER NOT NULL DEFAULT 0 CHECK (skipped_fraction_bps BETWEEN 0 AND 10000),
    trades_evaluated             INTEGER NOT NULL DEFAULT 0 CHECK (trades_evaluated >= 0),
    net_pnl_paise                BIGINT NOT NULL DEFAULT 0,
    top_learned_adjustments_json JSONB NOT NULL DEFAULT '[]',
    created_at                   TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (entity_kind, entity_id, generation_num)
);

CREATE INDEX IF NOT EXISTS idx_rls_entity_gen
    ON rl_learning_snapshots (entity_kind, entity_id, generation_num DESC);

CREATE TABLE IF NOT EXISTS data_coverage_daily (
    trade_date            DATE NOT NULL,
    exchange              TEXT NOT NULL CHECK (exchange IN ('NSE','BSE','MCX')),
    segment               TEXT NOT NULL CHECK (segment IN ('EQ','FNO','COM','AGRI')),
    underlying            TEXT NOT NULL,
    tier                  TEXT NOT NULL CHECK (tier IN ('TIER_A_FULL_L5','TIER_B_1S_L1','TIER_C_1M_BARS')),
    broker_id             SMALLINT NOT NULL CHECK (broker_id IN (0, 1, 2, 3)),
    expected_session_secs INTEGER NOT NULL CHECK (expected_session_secs >= 0),
    present_secs          INTEGER NOT NULL CHECK (present_secs >= 0 AND present_secs <= expected_session_secs),
    coverage_bps          INTEGER NOT NULL CHECK (coverage_bps BETWEEN 0 AND 10000),
    live_real_bps         INTEGER NOT NULL CHECK (live_real_bps BETWEEN 0 AND 10000),
    hist_real_bps         INTEGER NOT NULL CHECK (hist_real_bps BETWEEN 0 AND 10000),
    backfill_synth_bps    INTEGER NOT NULL CHECK (backfill_synth_bps BETWEEN 0 AND 10000),
    full_synth_bps        INTEGER NOT NULL CHECK (full_synth_bps BETWEEN 0 AND 10000),
    missing_bps           INTEGER NOT NULL CHECK (missing_bps BETWEEN 0 AND 10000),
    row_count             BIGINT NOT NULL CHECK (row_count >= 0),
    parquet_file_count    INTEGER NOT NULL CHECK (parquet_file_count >= 0),
    parquet_bytes         BIGINT NOT NULL CHECK (parquet_bytes >= 0),
    corrupt_files         INTEGER NOT NULL DEFAULT 0 CHECK (corrupt_files >= 0),
    rules_snapshot_hash   BYTEA NOT NULL CHECK (octet_length(rules_snapshot_hash) = 32),
    scanned_at            TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (trade_date, exchange, segment, underlying),
    CONSTRAINT chk_analytics_prov_sum_10000 CHECK (
        live_real_bps + hist_real_bps + backfill_synth_bps + full_synth_bps + missing_bps = 10000
    )
);

CREATE INDEX IF NOT EXISTS idx_analytics_cov_tier_date
    ON data_coverage_daily (tier, trade_date DESC);
CREATE INDEX IF NOT EXISTS idx_analytics_cov_low
    ON data_coverage_daily (trade_date DESC, coverage_bps) WHERE coverage_bps < 9800;

CREATE TABLE IF NOT EXISTS data_coverage_gaps (
    gap_id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    trade_date        DATE NOT NULL,
    exchange          TEXT NOT NULL CHECK (exchange IN ('NSE','BSE','MCX')),
    segment           TEXT NOT NULL CHECK (segment IN ('EQ','FNO','COM','AGRI')),
    underlying        TEXT NOT NULL,
    instrument_key    BIGINT,
    gap_start_ts_ns   BIGINT NOT NULL,
    gap_end_ts_ns     BIGINT NOT NULL CHECK (gap_end_ts_ns > gap_start_ts_ns),
    duration_secs     INTEGER NOT NULL CHECK (duration_secs > 0),
    gap_kind          TEXT NOT NULL CHECK (gap_kind IN (
        'BROKER_WS_DISCONNECT','REST_RATE_LIMITED','EXCHANGE_FEED_HALT',
        'PARTIAL_SESSION_OUTAGE','MISSING_BHAVCOPY','MISSING_OPTION_CHAIN',
        'CORRUPT_PARQUET_CHECKSUM','STAGING_ORPHAN_DETECTED',
        'CLOCK_SKEW_DROPPED','CORP_ACTION_UNADJUSTED'
    )),
    severity          TEXT NOT NULL CHECK (severity IN ('P0','P1','P2','INFO')),
    backfill_strategy TEXT NOT NULL CHECK (backfill_strategy IN ('BROKER_REST','EXCHANGE_EOD','SVI_SYNTH_DESCRIPTOR','MANUAL_IMPORT','NONE')),
    backfill_status   TEXT NOT NULL DEFAULT 'OPEN' CHECK (backfill_status IN ('OPEN','QUEUED','RUNNING','RESOLVED_REAL','RESOLVED_SYNTH','IGNORED_EXCHANGE_HALT','FAILED')),
    backfill_job_id   UUID,
    detail_text       TEXT NOT NULL DEFAULT '',
    detected_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    resolved_at       TIMESTAMPTZ,
    CONSTRAINT uq_analytics_gap_window UNIQUE (exchange, segment, underlying, gap_start_ts_ns, gap_end_ts_ns)
);

CREATE INDEX IF NOT EXISTS idx_analytics_gaps_open_sev
    ON data_coverage_gaps (severity, trade_date DESC)
    WHERE backfill_status IN ('OPEN','QUEUED','RUNNING','FAILED');
CREATE INDEX IF NOT EXISTS idx_analytics_gaps_symbol_date
    ON data_coverage_gaps (exchange, underlying, trade_date DESC);

CREATE TABLE IF NOT EXISTS option_chain_health_daily (
    trade_date            DATE NOT NULL,
    exchange              TEXT NOT NULL CHECK (exchange IN ('NSE','BSE','MCX')),
    underlying            TEXT NOT NULL,
    expiry_date           DATE NOT NULL,
    expiry_bucket         TEXT NOT NULL CHECK (expiry_bucket IN ('NEAR','NEXT')),
    atm_wing_strikes      SMALLINT NOT NULL DEFAULT 10 CHECK (atm_wing_strikes BETWEEN 4 AND 16),
    expected_contracts    SMALLINT NOT NULL CHECK (expected_contracts > 0),
    present_contracts     SMALLINT NOT NULL CHECK (present_contracts >= 0 AND present_contracts <= expected_contracts),
    completeness_bps      INTEGER NOT NULL CHECK (completeness_bps BETWEEN 0 AND 10000),
    quoted_both_sides_bps INTEGER NOT NULL CHECK (quoted_both_sides_bps BETWEEN 0 AND 10000),
    iv_valid_bps          INTEGER NOT NULL CHECK (iv_valid_bps BETWEEN 0 AND 10000),
    greeks_valid_bps      INTEGER NOT NULL CHECK (greeks_valid_bps BETWEEN 0 AND 10000),
    svi_p95_residual_bps  INTEGER NOT NULL DEFAULT 0 CHECK (svi_p95_residual_bps >= 0),
    svi_max_residual_bps  INTEGER NOT NULL DEFAULT 0 CHECK (svi_max_residual_bps >= 0),
    oi_zero_strike_count  SMALLINT NOT NULL DEFAULT 0 CHECK (oi_zero_strike_count >= 0),
    health_status         TEXT NOT NULL CHECK (health_status IN ('PASS','WARN','BLOCKED')),
    scanned_at            TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (trade_date, exchange, underlying, expiry_date)
);

CREATE INDEX IF NOT EXISTS idx_analytics_opt_health_status
    ON option_chain_health_daily (trade_date DESC, health_status);

CREATE TABLE IF NOT EXISTS pipeline_readiness_gates (
    eval_id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    run_kind          TEXT NOT NULL CHECK (run_kind IN ('NIGHTLY_0245','PREMARKET_0840','MANUAL_RECOMPUTE','POST_BACKFILL')),
    stage             TEXT NOT NULL CHECK (stage IN ('BACKTESTING','MODEL_TRAINING','PAPER_TRADING','LIVE_TRADING')),
    status            TEXT NOT NULL CHECK (status IN ('PASS','WARN','BLOCKED')),
    gate_checks_json  JSONB NOT NULL,
    blocking_reasons  TEXT[] NOT NULL DEFAULT '{}',
    open_p0_gaps      INTEGER NOT NULL DEFAULT 0 CHECK (open_p0_gaps >= 0),
    float16_sat_clips INTEGER NOT NULL DEFAULT 0 CHECK (float16_sat_clips >= 0),
    snapshot_hash     BYTEA NOT NULL CHECK (octet_length(snapshot_hash) = 32),
    evaluated_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at        TIMESTAMPTZ NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_analytics_gates_stage_time
    ON pipeline_readiness_gates (stage, evaluated_at DESC);

CREATE TABLE IF NOT EXISTS feed_quality_anomalies_daily (
    trade_date             DATE NOT NULL,
    exchange               TEXT NOT NULL CHECK (exchange IN ('NSE','BSE','MCX')),
    underlying             TEXT NOT NULL,
    max_broker_diff_bps    INTEGER NOT NULL DEFAULT 0 CHECK (max_broker_diff_bps >= 0),
    p95_broker_diff_bps    INTEGER NOT NULL DEFAULT 0 CHECK (p95_broker_diff_bps >= 0),
    max_clock_skew_ms      INTEGER NOT NULL DEFAULT 0 CHECK (max_clock_skew_ms >= 0),
    crossed_book_count     INTEGER NOT NULL DEFAULT 0 CHECK (crossed_book_count >= 0),
    zero_price_count       INTEGER NOT NULL DEFAULT 0 CHECK (zero_price_count >= 0),
    duplicate_tick_count   INTEGER NOT NULL DEFAULT 0 CHECK (duplicate_tick_count >= 0),
    quarantined_rows_count INTEGER NOT NULL DEFAULT 0 CHECK (quarantined_rows_count >= 0),
    float16_inf_count      INTEGER NOT NULL DEFAULT 0 CHECK (float16_inf_count >= 0),
    float16_nan_count      INTEGER NOT NULL DEFAULT 0 CHECK (float16_nan_count >= 0),
    float16_sat_clips      INTEGER NOT NULL DEFAULT 0 CHECK (float16_sat_clips >= 0),
    anomaly_score_bps      INTEGER NOT NULL DEFAULT 0 CHECK (anomaly_score_bps BETWEEN 0 AND 10000),
    scanned_at             TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (trade_date, exchange, underlying)
);

CREATE INDEX IF NOT EXISTS idx_analytics_fq_f16_issues
    ON feed_quality_anomalies_daily (trade_date DESC)
    WHERE float16_inf_count > 0 OR float16_nan_count > 0 OR float16_sat_clips > 0;

GRANT SELECT, INSERT, UPDATE ON
    journal_period_rollups, trade_timing_counterfactuals, rl_learning_snapshots,
    data_coverage_daily, data_coverage_gaps, option_chain_health_daily,
    pipeline_readiness_gates, feed_quality_anomalies_daily
    TO tf_live_role;

GRANT SELECT ON
    journal_period_rollups, trade_timing_counterfactuals, rl_learning_snapshots,
    data_coverage_daily, data_coverage_gaps, option_chain_health_daily,
    pipeline_readiness_gates, feed_quality_anomalies_daily
    TO tf_paper_role, tf_autofactory_role;

REVOKE INSERT, UPDATE, DELETE ON
    data_coverage_daily, data_coverage_gaps, option_chain_health_daily,
    pipeline_readiness_gates, feed_quality_anomalies_daily
    FROM tf_paper_role, tf_autofactory_role;

REVOKE ALL ON
    data_coverage_daily, data_coverage_gaps, option_chain_health_daily,
    pipeline_readiness_gates, feed_quality_anomalies_daily
    FROM tf_tax_role;
                "#,
            )
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                r#"
REVOKE ALL ON
    feed_quality_anomalies_daily, pipeline_readiness_gates, option_chain_health_daily,
    data_coverage_gaps, data_coverage_daily, rl_learning_snapshots,
    trade_timing_counterfactuals, journal_period_rollups
    FROM tf_live_role, tf_paper_role, tf_autofactory_role, tf_tax_role;
DROP TABLE IF EXISTS feed_quality_anomalies_daily;
DROP TABLE IF EXISTS pipeline_readiness_gates;
DROP TABLE IF EXISTS option_chain_health_daily;
DROP TABLE IF EXISTS data_coverage_gaps;
DROP TABLE IF EXISTS data_coverage_daily;
DROP TABLE IF EXISTS rl_learning_snapshots;
DROP TABLE IF EXISTS trade_timing_counterfactuals;
DROP TABLE IF EXISTS journal_period_rollups;
                "#,
            )
            .await?;
        Ok(())
    }
}
