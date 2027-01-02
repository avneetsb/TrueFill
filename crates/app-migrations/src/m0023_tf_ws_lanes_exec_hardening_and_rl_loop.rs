//! m0023: 4-lane WS assignments/failovers, OMS Disaster SL-L/OTR/incident logs, and ML runtime/alpha loop closed-loop RL & DR-OPE (8 tables).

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
CREATE TABLE IF NOT EXISTS ws_lane_assignments (
    assignment_id       UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    broker_id           SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3)),
    broker_account_id   UUID NOT NULL,
    lane_kind           TEXT NOT NULL CHECK (lane_kind IN (
        'EXEC_HOT', 'QUORUM_PEER', 'ARCHIVE_BULK', 'HIST_BACKFILL'
    )),
    socket_shard_idx    SMALLINT NOT NULL CHECK (socket_shard_idx >= 0),
    plan_tier           TEXT NOT NULL DEFAULT 'DEFAULT' CHECK (plan_tier IN ('DEFAULT', 'STANDARD', 'PRIME')),
    os_qos_class        TEXT NOT NULL CHECK (os_qos_class IN (
        'USER_INTERACTIVE', 'USER_INITIATED', 'UTILITY', 'BACKGROUND'
    )),
    is_private_order_ws BOOLEAN NOT NULL DEFAULT FALSE,
    is_dhan_20depth_ws  BOOLEAN NOT NULL DEFAULT FALSE,
    instrument_key      BIGINT,
    tier_label          TEXT CHECK (tier_label IN ('PINNED_ACTIVE', 'TIER_A', 'TIER_B', 'REST_BUDGET')),
    max_rps_budget      NUMERIC(5,2) NOT NULL DEFAULT 0 CHECK (max_rps_budget >= 0),
    shed_priority       SMALLINT NOT NULL CHECK (shed_priority BETWEEN 0 AND 3),
    assigned_epoch      BIGINT NOT NULL CHECK (assigned_epoch >= 1),
    active              BOOLEAN NOT NULL DEFAULT TRUE,
    updated_at_ns       BIGINT NOT NULL
);

CREATE UNIQUE INDEX IF NOT EXISTS uq_ws_lane_assignment
    ON ws_lane_assignments (broker_account_id, lane_kind, socket_shard_idx, COALESCE(instrument_key, 0));
CREATE INDEX IF NOT EXISTS idx_ws_lane_active_broker
    ON ws_lane_assignments (broker_id, lane_kind, active) WHERE active = TRUE;

CREATE TABLE IF NOT EXISTS ws_lane_failover_events (
    failover_id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    trading_date          DATE NOT NULL,
    instrument_key        BIGINT NOT NULL,
    from_broker_id        SMALLINT NOT NULL CHECK (from_broker_id IN (1, 2, 3)),
    to_broker_id          SMALLINT NOT NULL CHECK (to_broker_id IN (1, 2, 3)),
    from_lane             TEXT NOT NULL CHECK (from_lane IN ('EXEC_HOT', 'QUORUM_PEER')),
    to_lane               TEXT NOT NULL CHECK (to_lane IN ('EXEC_HOT', 'QUORUM_PEER')),
    monotonic_lane_epoch  BIGINT NOT NULL CHECK (monotonic_lane_epoch >= 1),
    watermark_exchange_ns BIGINT NOT NULL,
    switchover_latency_us INTEGER NOT NULL CHECK (switchover_latency_us >= 0),
    stale_ticks_dropped   INTEGER NOT NULL DEFAULT 0 CHECK (stale_ticks_dropped >= 0),
    trigger_reason        TEXT NOT NULL CHECK (trigger_reason IN (
        'SOCKET_STALL_500MS', 'TCP_RST', 'OUTLIER_DEMOTION', 'FAILBACK_RECOVERED', 'MANUAL_OVERRIDE'
    )),
    ts_ns                 BIGINT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_ws_failover_date_inst
    ON ws_lane_failover_events (trading_date DESC, instrument_key, ts_ns DESC);
CREATE INDEX IF NOT EXISTS idx_ws_failover_ts_brin
    ON ws_lane_failover_events USING brin (ts_ns) WITH (pages_per_range = 32, autosummarize = on);

CREATE TABLE IF NOT EXISTS oms_disaster_sl_links (
    link_id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    mode               TEXT NOT NULL CHECK (mode IN ('LIVE', 'PAPER')),
    broker_id          SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3, 255)),
    broker_account_id  UUID NOT NULL,
    strategy_id        INTEGER NOT NULL,
    instrument_key     BIGINT NOT NULL,
    position_net_qty   BIGINT NOT NULL,
    sl_order_id        UUID NOT NULL,
    sl_broker_order_id TEXT,
    sl_qty             BIGINT NOT NULL CHECK (sl_qty >= 0),
    trigger_px_1e4     BIGINT NOT NULL CHECK (trigger_px_1e4 > 0),
    limit_px_1e4       BIGINT NOT NULL CHECK (limit_px_1e4 > 0),
    sl_resize_seq      BIGINT NOT NULL DEFAULT 1 CHECK (sl_resize_seq >= 1),
    state              TEXT NOT NULL CHECK (state IN (
        'ATTACH_PENDING', 'ACTIVE', 'MODIFY_PENDING',
        'CANCEL_PENDING_BEFORE_EXIT', 'FILLED_RACE', 'CONFIRMED_DEAD'
    )),
    updated_at_ns      BIGINT NOT NULL,
    UNIQUE (mode, broker_account_id, strategy_id, instrument_key, sl_order_id)
);

CREATE INDEX IF NOT EXISTS idx_disaster_sl_active
    ON oms_disaster_sl_links (mode, broker_account_id, instrument_key)
    WHERE state IN ('ATTACH_PENDING', 'ACTIVE', 'MODIFY_PENDING', 'CANCEL_PENDING_BEFORE_EXIT');

CREATE TABLE IF NOT EXISTS oms_otr_and_slippage_guards (
    guard_id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    trading_date          DATE NOT NULL,
    broker_id             SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3, 255)),
    exchange              TEXT NOT NULL CHECK (exchange IN ('NSE', 'BSE', 'MCX')),
    segment               TEXT NOT NULL CHECK (segment IN ('EQ', 'FNO', 'COM')),
    underlying            TEXT NOT NULL,
    strategy_id           INTEGER NOT NULL,
    total_orders_modifies BIGINT NOT NULL DEFAULT 0 CHECK (total_orders_modifies >= 0),
    otr_exempt_orders     BIGINT NOT NULL DEFAULT 0 CHECK (otr_exempt_orders >= 0),
    total_trades          BIGINT NOT NULL DEFAULT 0 CHECK (total_trades >= 0),
    effective_otr         NUMERIC(10,2) NOT NULL DEFAULT 0,
    raw_otr               NUMERIC(10,2) NOT NULL DEFAULT 0,
    otr_brake_tripped     BOOLEAN NOT NULL DEFAULT FALSE,
    baseline_slip_bps     NUMERIC(8,2) NOT NULL DEFAULT 0,
    rolling_5_slip_bps    NUMERIC(8,2) NOT NULL DEFAULT 0,
    consecutive_rejects   SMALLINT NOT NULL DEFAULT 0 CHECK (consecutive_rejects >= 0),
    slip_circuit_tripped  BOOLEAN NOT NULL DEFAULT FALSE,
    updated_at_ns         BIGINT NOT NULL,
    UNIQUE (trading_date, broker_id, exchange, underlying, strategy_id)
);

CREATE INDEX IF NOT EXISTS idx_otr_guards_tripped
    ON oms_otr_and_slippage_guards (trading_date DESC, broker_id)
    WHERE otr_brake_tripped = TRUE OR slip_circuit_tripped = TRUE;

CREATE TABLE IF NOT EXISTS oms_execution_incident_log (
    incident_id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    trading_date        DATE NOT NULL,
    severity            TEXT NOT NULL CHECK (severity IN ('P0', 'P1', 'P2')),
    incident_kind       TEXT NOT NULL CHECK (incident_kind IN (
        'SLIPPAGE_CIRCUIT', 'CONSECUTIVE_REJECTS', 'OTR_BRAKE',
        'ORPHAN_HEDGE_UNWIND', 'DISASTER_SL_RACE', 'CLOCK_SKEW_BLOCK',
        'ISP_BLACKOUT_RECOVERY', 'EMPTY_BOOK_BLOCK'
    )),
    broker_id           SMALLINT CHECK (broker_id IN (1, 2, 3, 255)),
    strategy_id         INTEGER,
    instrument_key      BIGINT,
    wal_segment_ref     TEXT,
    sanitized_drill_ref TEXT,
    details_json        JSONB NOT NULL,
    resolved_at         TIMESTAMPTZ,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_exec_incident_date
    ON oms_execution_incident_log (trading_date DESC, severity);
CREATE INDEX IF NOT EXISTS idx_exec_incident_unresolved
    ON oms_execution_incident_log (severity, created_at DESC)
    WHERE resolved_at IS NULL;

CREATE TABLE IF NOT EXISTS rl_replay_manifests (
    manifest_id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    dataset_snapshot_hash  BYTEA NOT NULL CHECK (octet_length(dataset_snapshot_hash) = 32),
    feature_schema_hash    BYTEA NOT NULL CHECK (octet_length(feature_schema_hash) = 32),
    live_rows              BIGINT NOT NULL CHECK (live_rows >= 0),
    paper_rows             BIGINT NOT NULL CHECK (paper_rows >= 0),
    counterfactual_rows    BIGINT NOT NULL CHECK (counterfactual_rows >= 0),
    skipped_rows           BIGINT NOT NULL CHECK (skipped_rows >= 0),
    skipped_fraction_bps   INTEGER NOT NULL CHECK (skipped_fraction_bps >= 500),
    weight_live            NUMERIC(4,2) NOT NULL DEFAULT 1.00 CHECK (weight_live = 1.00),
    weight_paper           NUMERIC(4,2) NOT NULL DEFAULT 0.65 CHECK (weight_paper = 0.65),
    weight_counterfactual  NUMERIC(4,2) NOT NULL DEFAULT 0.40 CHECK (weight_counterfactual = 0.40),
    reward_formula_version TEXT NOT NULL DEFAULT 'V1_CVAR_MAE_REGRET',
    manifest_blake3_hex    CHAR(64) NOT NULL UNIQUE,
    created_at             TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS rl_ope_evaluations (
    eval_id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    manifest_id          UUID NOT NULL REFERENCES rl_replay_manifests(manifest_id),
    algorithm            TEXT NOT NULL CHECK (algorithm IN ('CQL', 'IQL', 'LINUCB', 'THOMPSON')),
    candidate_model_hash BYTEA NOT NULL CHECK (octet_length(candidate_model_hash) = 32),
    incumbent_model_hash BYTEA NOT NULL CHECK (octet_length(incumbent_model_hash) = 32),
    dr_ope_estimate_bps  NUMERIC(10,3) NOT NULL,
    dr_ope_lcb95_bps     NUMERIC(10,3) NOT NULL,
    incumbent_ope_bps    NUMERIC(10,3) NOT NULL,
    regime_deltas_json   JSONB NOT NULL,
    min_regime_delta_pct NUMERIC(6,2) NOT NULL,
    ece_score            NUMERIC(6,4) NOT NULL,
    brier_score          NUMERIC(6,4) NOT NULL,
    passed_all_gates     BOOLEAN NOT NULL,
    paper_probation_days SMALLINT NOT NULL DEFAULT 0 CHECK (paper_probation_days >= 0),
    totp_cert_hash       BYTEA CHECK (totp_cert_hash IS NULL OR octet_length(totp_cert_hash) = 32),
    created_at           TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_rl_ope_passed
    ON rl_ope_evaluations (algorithm, passed_all_gates, created_at DESC);

CREATE TABLE IF NOT EXISTS rl_feedback_directives (
    directive_id     UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    source_eval_id   UUID REFERENCES rl_ope_evaluations(eval_id),
    trading_week_end DATE NOT NULL,
    target_component TEXT NOT NULL CHECK (target_component IN ('STRATEGY_DISCOVERY', 'ML_RUNTIME', 'OMS_SIM_CAL')),
    global_n_before  BIGINT NOT NULL CHECK (global_n_before >= 0),
    global_n_after   BIGINT NOT NULL CHECK (global_n_after >= global_n_before),
    brief_json       JSONB NOT NULL,
    applied_at       TIMESTAMPTZ,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_rl_directives_week
    ON rl_feedback_directives (trading_week_end DESC, target_component);

GRANT SELECT, INSERT, UPDATE ON ws_lane_assignments, ws_lane_failover_events,
    oms_disaster_sl_links, oms_otr_and_slippage_guards, oms_execution_incident_log,
    rl_replay_manifests, rl_ope_evaluations, rl_feedback_directives TO tf_live_role;
GRANT SELECT, INSERT, UPDATE ON rl_replay_manifests, rl_ope_evaluations, rl_feedback_directives
    TO tf_autofactory_role;
REVOKE ALL ON oms_disaster_sl_links, oms_otr_and_slippage_guards, oms_execution_incident_log
    FROM tf_autofactory_role;
GRANT SELECT, INSERT, UPDATE ON oms_disaster_sl_links TO tf_paper_role;
GRANT SELECT ON ws_lane_assignments, ws_lane_failover_events, rl_ope_evaluations TO tf_paper_role;
REVOKE ALL ON ws_lane_assignments, ws_lane_failover_events, oms_disaster_sl_links,
    oms_otr_and_slippage_guards, oms_execution_incident_log,
    rl_replay_manifests, rl_ope_evaluations, rl_feedback_directives FROM tf_tax_role;

ALTER TABLE oms_disaster_sl_links ENABLE ROW LEVEL SECURITY;

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_policies WHERE tablename = 'oms_disaster_sl_links' AND policyname = 'paper_role_sl_only'
    ) THEN
        CREATE POLICY paper_role_sl_only ON oms_disaster_sl_links FOR ALL TO tf_paper_role
            USING (mode = 'PAPER') WITH CHECK (mode = 'PAPER');
    END IF;
    IF NOT EXISTS (
        SELECT 1 FROM pg_policies WHERE tablename = 'oms_disaster_sl_links' AND policyname = 'live_role_sl_all'
    ) THEN
        CREATE POLICY live_role_sl_all ON oms_disaster_sl_links FOR ALL TO tf_live_role
            USING (true) WITH CHECK (true);
    END IF;
END $$;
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
DROP POLICY IF EXISTS paper_role_sl_only ON oms_disaster_sl_links;
DROP POLICY IF EXISTS live_role_sl_all ON oms_disaster_sl_links;
ALTER TABLE oms_disaster_sl_links DISABLE ROW LEVEL SECURITY;
REVOKE ALL ON rl_feedback_directives, rl_ope_evaluations, rl_replay_manifests,
    oms_execution_incident_log, oms_otr_and_slippage_guards, oms_disaster_sl_links,
    ws_lane_failover_events, ws_lane_assignments
    FROM tf_live_role, tf_paper_role, tf_autofactory_role, tf_tax_role;
DROP TABLE IF EXISTS rl_feedback_directives;
DROP TABLE IF EXISTS rl_ope_evaluations;
DROP TABLE IF EXISTS rl_replay_manifests;
DROP TABLE IF EXISTS oms_execution_incident_log;
DROP TABLE IF EXISTS oms_otr_and_slippage_guards;
DROP TABLE IF EXISTS oms_disaster_sl_links;
DROP TABLE IF EXISTS ws_lane_failover_events;
DROP TABLE IF EXISTS ws_lane_assignments;
                "#,
            )
            .await?;
        Ok(())
    }
}
