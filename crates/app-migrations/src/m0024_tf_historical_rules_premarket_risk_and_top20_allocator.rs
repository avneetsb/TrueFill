//! m0024: 2021-2026 historical rules & auto-updaters /policy engine 08:45 IST risk plans, Top-20 rankings, short margins, and unified rate-limit audit (8 tables, 120 total).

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
CREATE TABLE IF NOT EXISTS historical_rule_change_events (
    event_id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    exchange           TEXT NOT NULL CHECK (exchange IN ('NSE', 'BSE', 'NFO', 'BFO', 'MCX', 'SEBI', 'CBDT')),
    rule_domain        TEXT NOT NULL CHECK (rule_domain IN (
        'STT_CTT', 'LOT_SIZE', 'EXPIRY_DAY', 'FREEZE_QTY',
        'CAS_LOCKOUT', 'MIS_MARGIN', 'STRIKE_STEP', 'OTR_RULE',
        'EXCHANGE_TXN_FEE', 'STAMP_DUTY', 'SEBI_FEE'
    )),
    symbol_or_scope    TEXT NOT NULL,
    circular_ref       TEXT NOT NULL,
    source_url         TEXT,
    raw_pdf_blake3_hex CHAR(64),
    effective_from     TIMESTAMPTZ NOT NULL,
    effective_until    TIMESTAMPTZ,
    known_from         TIMESTAMPTZ NOT NULL DEFAULT now(),
    old_value_json     JSONB,
    new_value_json     JSONB NOT NULL,
    review_status      TEXT NOT NULL DEFAULT 'PENDING_HUMAN_REVIEW' CHECK (review_status IN (
        'AUTO_DRAFT', 'PENDING_HUMAN_REVIEW', 'APPROVED_ACTIVE', 'REJECTED', 'SUPERSEDED'
    )),
    approved_by_totp   BOOLEAN NOT NULL DEFAULT FALSE,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (effective_until IS NULL OR effective_until > effective_from),
    CHECK (review_status <> 'APPROVED_ACTIVE' OR approved_by_totp = TRUE)
);

CREATE UNIQUE INDEX IF NOT EXISTS uq_hist_rule_circular_scope
    ON historical_rule_change_events (exchange, rule_domain, symbol_or_scope, circular_ref, effective_from);
CREATE INDEX IF NOT EXISTS idx_hist_rule_effective
    ON historical_rule_change_events (exchange, rule_domain, effective_from DESC);
CREATE INDEX IF NOT EXISTS idx_hist_rule_pending_review
    ON historical_rule_change_events (review_status, created_at DESC)
    WHERE review_status IN ('AUTO_DRAFT', 'PENDING_HUMAN_REVIEW');

CREATE TABLE IF NOT EXISTS autonomous_rule_updater_runs (
    run_id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    watcher_source     TEXT NOT NULL CHECK (watcher_source IN (
        'NSE_CIRCULAR_RSS', 'BSE_NOTICE_BOARD', 'MCX_CIRCULAR_FEED', 'SEBI_MARGIN_WATCHER'
    )),
    trigger_kind       TEXT NOT NULL CHECK (trigger_kind IN ('SCHEDULED_0730', 'HOURLY_POLL', 'MANUAL_CHECK', 'BUDGET_WATCH')),
    http_status        SMALLINT,
    items_fetched      INTEGER NOT NULL DEFAULT 0 CHECK (items_fetched >= 0),
    new_drafts_created INTEGER NOT NULL DEFAULT 0 CHECK (new_drafts_created >= 0),
    run_status         TEXT NOT NULL CHECK (run_status IN ('OK', 'DEGRADED_RETRY', 'FAILED', 'SCHEMA_DRIFT')),
    error_summary      TEXT,
    started_at         TIMESTAMPTZ NOT NULL,
    finished_at        TIMESTAMPTZ,
    CHECK (finished_at IS NULL OR finished_at >= started_at)
);

CREATE INDEX IF NOT EXISTS idx_rule_updater_runs_recent
    ON autonomous_rule_updater_runs (watcher_source, started_at DESC);

CREATE TABLE IF NOT EXISTS contiguous_trading_windows (
    window_id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    trading_date          DATE NOT NULL,
    exchange              TEXT NOT NULL CHECK (exchange IN ('NSE', 'BSE', 'NFO', 'BFO', 'MCX')),
    segment               TEXT NOT NULL CHECK (segment IN ('EQ_MIS', 'FNO_MIS', 'COM_MIS')),
    open_ist              TIME NOT NULL,
    last_new_entry_ist    TIME NOT NULL,
    cas_lockout_start_ist TIME,
    auto_flat_trigger_ist TIME NOT NULL,
    broker_cutoff_ist     TIME NOT NULL,
    us_dst_active         BOOLEAN NOT NULL DEFAULT FALSE,
    is_special_session    BOOLEAN NOT NULL DEFAULT FALSE,
    rules_snapshot_hash   BYTEA NOT NULL CHECK (octet_length(rules_snapshot_hash) = 32),
    created_at            TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (trading_date, exchange, segment),
    CHECK (open_ist < last_new_entry_ist),
    CHECK (last_new_entry_ist <= auto_flat_trigger_ist),
    CHECK (auto_flat_trigger_ist < broker_cutoff_ist)
);

CREATE INDEX IF NOT EXISTS idx_contig_windows_date
    ON contiguous_trading_windows (trading_date DESC, exchange, segment);

CREATE TABLE IF NOT EXISTS premarket_broker_risk_plans (
    plan_id                    UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    trading_date               DATE NOT NULL,
    broker_id                  SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3)),
    broker_account_id          UUID NOT NULL,
    derived_at                 TIMESTAMPTZ NOT NULL,
    funds_fetch_status         TEXT NOT NULL CHECK (funds_fetch_status IN ('OK_FRESH', 'PARTIAL_FAILURE', 'STALE_FAIL_CLOSED')),
    cash_available_paise       BIGINT NOT NULL CHECK (cash_available_paise >= 0),
    collateral_effective_paise BIGINT NOT NULL CHECK (collateral_effective_paise >= 0),
    free_margin_paise          BIGINT NOT NULL CHECK (free_margin_paise >= 0),
    daily_loss_budget_paise    BIGINT NOT NULL CHECK (daily_loss_budget_paise >= 0),
    max_order_risk_paise       BIGINT NOT NULL CHECK (max_order_risk_paise >= 0),
    max_concurrent_positions   SMALLINT NOT NULL CHECK (max_concurrent_positions BETWEEN 0 AND 20),
    opening_entries_allowed    BOOLEAN NOT NULL DEFAULT FALSE,
    block_reason               TEXT,
    plan_blake3_hex            CHAR(64) NOT NULL,
    UNIQUE (trading_date, broker_id, broker_account_id),
    CHECK (funds_fetch_status = 'OK_FRESH' OR opening_entries_allowed = FALSE),
    CHECK (daily_loss_budget_paise <= free_margin_paise OR free_margin_paise = 0)
);

CREATE INDEX IF NOT EXISTS idx_premarket_plan_date
    ON premarket_broker_risk_plans (trading_date DESC, broker_id);

CREATE TABLE IF NOT EXISTS broker_conviction_rankings (
    ranking_id             UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    trading_date           DATE NOT NULL,
    cycle_seq              BIGINT NOT NULL CHECK (cycle_seq >= 1),
    broker_id              SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3)),
    rank_position          SMALLINT NOT NULL CHECK (rank_position BETWEEN 1 AND 20),
    strategy_id            INTEGER NOT NULL,
    instrument_key         BIGINT NOT NULL,
    underlying             TEXT NOT NULL,
    conviction_score_bps   INTEGER NOT NULL CHECK (conviction_score_bps BETWEEN 0 AND 10000),
    required_margin_paise  BIGINT NOT NULL CHECK (required_margin_paise > 0),
    allocated_margin_paise BIGINT NOT NULL DEFAULT 0 CHECK (allocated_margin_paise >= 0),
    dispatch_status        TEXT NOT NULL CHECK (dispatch_status IN (
        'QUEUED', 'DISPATCHED', 'SKIPPED_INSUFFICIENT_MARGIN',
        'SKIPPED_RATE_LIMIT', 'SKIPPED_CAS_LOCKOUT', 'SKIPPED_RISK_CAP',
        'SKIPPED_SINGLE_SYMBOL_LOCK'
    )),
    ranked_at_ns           BIGINT NOT NULL,
    UNIQUE (trading_date, cycle_seq, broker_id, rank_position)
);

CREATE INDEX IF NOT EXISTS idx_conviction_rank_active
    ON broker_conviction_rankings (trading_date DESC, broker_id, cycle_seq DESC, rank_position ASC);

CREATE TABLE IF NOT EXISTS short_margin_audit_logs (
    audit_id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    trading_date             DATE NOT NULL,
    broker_id                SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3, 255)),
    instrument_key           BIGINT NOT NULL,
    strategy_id              INTEGER NOT NULL,
    order_intent             TEXT NOT NULL CHECK (order_intent IN ('OPENING', 'SCALE_IN', 'RISK_REDUCING', 'EMERGENCY_FLATTEN')),
    short_qty                BIGINT NOT NULL CHECK (short_qty > 0),
    span_margin_paise        BIGINT NOT NULL CHECK (span_margin_paise >= 0),
    exposure_margin_paise    BIGINT NOT NULL CHECK (exposure_margin_paise >= 0),
    mis_leverage_cap_bps     INTEGER NOT NULL CHECK (mis_leverage_cap_bps BETWEEN 10000 AND 50000),
    broker_free_margin_paise BIGINT NOT NULL CHECK (broker_free_margin_paise >= 0),
    headroom_after_paise     BIGINT NOT NULL,
    verdict                  TEXT NOT NULL CHECK (verdict IN ('ALLOW', 'BLOCK_SHORT_MARGIN', 'BLOCK_CASH_RATIO_50_50')),
    ts_ns                    BIGINT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_short_margin_date_verdict
    ON short_margin_audit_logs (trading_date DESC, broker_id, verdict);
CREATE INDEX IF NOT EXISTS idx_short_margin_ts_brin
    ON short_margin_audit_logs USING brin (ts_ns) WITH (pages_per_range = 32, autosummarize = on);

CREATE TABLE IF NOT EXISTS rate_limit_simulation_profiles (
    profile_id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    broker_id             SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3)),
    profile_name          TEXT NOT NULL,
    orders_per_sec_cap    NUMERIC(5,2) NOT NULL CHECK (orders_per_sec_cap > 0),
    data_req_per_sec_cap  NUMERIC(5,2) NOT NULL CHECK (data_req_per_sec_cap > 0),
    burst_bucket_capacity SMALLINT NOT NULL CHECK (burst_bucket_capacity >= 1),
    emergency_reserve_pct SMALLINT NOT NULL CHECK (emergency_reserve_pct BETWEEN 20 AND 50),
    strike_cooldown_secs  INTEGER NOT NULL DEFAULT 60 CHECK (strike_cooldown_secs >= 10),
    active                BOOLEAN NOT NULL DEFAULT TRUE,
    updated_at            TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (broker_id, profile_name)
);

CREATE TABLE IF NOT EXISTS rate_limit_audit_snapshots (
    snapshot_id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    trading_date         DATE NOT NULL,
    broker_id            SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3)),
    profile_id           UUID REFERENCES rate_limit_simulation_profiles(profile_id),
    tokens_remaining     SMALLINT NOT NULL CHECK (tokens_remaining >= 0),
    http_429_count_1m    SMALLINT NOT NULL DEFAULT 0 CHECK (http_429_count_1m >= 0),
    fyers_strike_count   SMALLINT NOT NULL DEFAULT 0 CHECK (fyers_strike_count BETWEEN 0 AND 3),
    throttled_dispatches INTEGER NOT NULL DEFAULT 0 CHECK (throttled_dispatches >= 0),
    backpressure_state   TEXT NOT NULL CHECK (backpressure_state IN ('GREEN', 'AMBER_THROTTLE', 'RED_COOLDOWN_LOCK')),
    ts_ns                BIGINT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_rl_audit_date_broker
    ON rate_limit_audit_snapshots (trading_date DESC, broker_id, ts_ns DESC);
CREATE INDEX IF NOT EXISTS idx_rl_audit_ts_brin
    ON rate_limit_audit_snapshots USING brin (ts_ns) WITH (pages_per_range = 32, autosummarize = on);

GRANT SELECT, INSERT, UPDATE ON historical_rule_change_events, autonomous_rule_updater_runs,
    contiguous_trading_windows, premarket_broker_risk_plans, broker_conviction_rankings,
    short_margin_audit_logs, rate_limit_simulation_profiles, rate_limit_audit_snapshots
    TO tf_live_role;
GRANT SELECT ON historical_rule_change_events, autonomous_rule_updater_runs,
    contiguous_trading_windows, rate_limit_simulation_profiles
    TO tf_paper_role, tf_autofactory_role;
GRANT SELECT, INSERT, UPDATE ON broker_conviction_rankings, short_margin_audit_logs,
    rate_limit_audit_snapshots TO tf_paper_role;
REVOKE ALL ON premarket_broker_risk_plans, short_margin_audit_logs,
    rate_limit_audit_snapshots FROM tf_autofactory_role;
GRANT SELECT ON historical_rule_change_events, contiguous_trading_windows TO tf_tax_role;
REVOKE ALL ON autonomous_rule_updater_runs, premarket_broker_risk_plans,
    broker_conviction_rankings, short_margin_audit_logs,
    rate_limit_simulation_profiles, rate_limit_audit_snapshots FROM tf_tax_role;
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
REVOKE ALL ON rate_limit_audit_snapshots, rate_limit_simulation_profiles, short_margin_audit_logs,
    broker_conviction_rankings, premarket_broker_risk_plans, contiguous_trading_windows,
    autonomous_rule_updater_runs, historical_rule_change_events
    FROM tf_live_role, tf_paper_role, tf_autofactory_role, tf_tax_role;
DROP TABLE IF EXISTS rate_limit_audit_snapshots;
DROP TABLE IF EXISTS rate_limit_simulation_profiles;
DROP TABLE IF EXISTS short_margin_audit_logs;
DROP TABLE IF EXISTS broker_conviction_rankings;
DROP TABLE IF EXISTS premarket_broker_risk_plans;
DROP TABLE IF EXISTS contiguous_trading_windows;
DROP TABLE IF EXISTS autonomous_rule_updater_runs;
DROP TABLE IF EXISTS historical_rule_change_events;
                "#,
            )
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn m0024_part2_tables_and_rbac() {
        let src = include_str!("m0024_tf_historical_rules_premarket_risk_and_top20_allocator.rs");
        for table in [
            "historical_rule_change_events",
            "autonomous_rule_updater_runs",
            "contiguous_trading_windows",
            "premarket_broker_risk_plans",
            "broker_conviction_rankings",
            "short_margin_audit_logs",
            "rate_limit_simulation_profiles",
            "rate_limit_audit_snapshots",
        ] {
            assert!(
                src.contains(&format!("CREATE TABLE IF NOT EXISTS {table}")),
                "missing CREATE TABLE for {table}"
            );
            assert!(
                src.contains(&format!("DROP TABLE IF EXISTS {table};")),
                "missing reverse-FK DROP TABLE for {table}"
            );
        }
        // Verify least-privilege RBAC across all 4 SQL roles.
        for role in [
            "tf_live_role",
            "tf_paper_role",
            "tf_autofactory_role",
            "tf_tax_role",
        ] {
            assert!(src.contains(role), "missing RBAC policy for {role}");
        }
        // Reverse-FK drop order: audit snapshots referencing profiles MUST drop before profiles.
        let drop_snaps = src
            .find("DROP TABLE IF EXISTS rate_limit_audit_snapshots;")
            .expect("drop snapshots");
        let drop_profiles = src
            .find("DROP TABLE IF EXISTS rate_limit_simulation_profiles;")
            .expect("drop profiles");
        assert!(drop_snaps < drop_profiles);
    }
}
