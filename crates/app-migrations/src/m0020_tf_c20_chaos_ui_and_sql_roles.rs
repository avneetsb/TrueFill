//! m0020: C20 chaos scorecards, UI operator preferences/views, BRIN indexes, and 4-role RBAC isolation (4 tables).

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
CREATE TABLE IF NOT EXISTS chaos_scorecards (
    run_id         UUID PRIMARY KEY,
    kernel_version TEXT NOT NULL,
    git_sha        TEXT NOT NULL,
    master_seed    BIGINT NOT NULL,
    overall_status TEXT NOT NULL CHECK (overall_status IN ('PASS','FAIL')),
    ci_exit_code   SMALLINT NOT NULL CHECK (ci_exit_code BETWEEN 0 AND 5),
    drills_passed  SMALLINT NOT NULL,
    drills_total   SMALLINT NOT NULL,
    duration_ms    BIGINT NOT NULL,
    scorecard_json JSONB NOT NULL,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS ui_operator_preferences (
    operator_id            UUID PRIMARY KEY,
    default_mode           TEXT NOT NULL DEFAULT 'PAPER' CHECK (default_mode IN ('PAPER', 'LIVE')),
    ws_conflation_ms       INT NOT NULL DEFAULT 150 CHECK (ws_conflation_ms BETWEEN 50 AND 1000),
    p0_audio_siren_enabled BOOLEAN NOT NULL DEFAULT TRUE,
    colorblind_palette     BOOLEAN NOT NULL DEFAULT FALSE,
    pinned_underlyings     TEXT[] NOT NULL DEFAULT ARRAY['NIFTY', 'BANKNIFTY', 'FINNIFTY'],
    updated_at             TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS ui_push_subscriptions (
    subscription_id UUID PRIMARY KEY,
    operator_id     UUID NOT NULL REFERENCES ui_operator_preferences(operator_id) ON DELETE CASCADE,
    device_label    TEXT NOT NULL,
    endpoint_url    TEXT NOT NULL UNIQUE,
    p256dh_key      TEXT NOT NULL,
    auth_secret_enc BYTEA NOT NULL,
    active          BOOLEAN NOT NULL DEFAULT TRUE,
    last_success_at TIMESTAMPTZ,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS ui_saved_views (
    view_id     UUID PRIMARY KEY,
    operator_id UUID NOT NULL REFERENCES ui_operator_preferences(operator_id) ON DELETE CASCADE,
    route_path  TEXT NOT NULL,
    view_name   TEXT NOT NULL,
    filter_json JSONB NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (operator_id, route_path, view_name)
);

-- Monotonic BRIN indexes on append-only telemetry and trading logs
CREATE INDEX IF NOT EXISTS idx_brin_oms_orders_created_ts
    ON oms_orders USING brin (created_ts_ns) WITH (pages_per_range = 32, autosummarize = on);
CREATE INDEX IF NOT EXISTS idx_brin_oms_fills_ts
    ON oms_fills USING brin (ts_ns) WITH (pages_per_range = 32, autosummarize = on);
CREATE INDEX IF NOT EXISTS idx_brin_rms_margin_ts
    ON rms_broker_margin_snapshots USING brin (ts_ns) WITH (pages_per_range = 32, autosummarize = on);
CREATE INDEX IF NOT EXISTS idx_brin_rms_events_ts
    ON rms_risk_events USING brin (ts_ns) WITH (pages_per_range = 32, autosummarize = on);
CREATE INDEX IF NOT EXISTS idx_brin_regime_history_ts
    ON regime_history USING brin (ts_ns) WITH (pages_per_range = 32, autosummarize = on);
CREATE INDEX IF NOT EXISTS idx_brin_broker_health_recorded
    ON broker_health_events USING brin (recorded_at) WITH (pages_per_range = 32, autosummarize = on);
CREATE INDEX IF NOT EXISTS idx_brin_decision_ledger_ts
    ON decision_ledger USING brin (signal_ts_ns) WITH (pages_per_range = 32, autosummarize = on);
CREATE INDEX IF NOT EXISTS idx_brin_trade_actions_ts
    ON trade_actions USING brin (ts_ns) WITH (pages_per_range = 32, autosummarize = on);

-- Idempotent creation of the 4 least-privilege TrueFill SQL roles
DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_live_role') THEN
        CREATE ROLE tf_live_role NOLOGIN;
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_paper_role') THEN
        CREATE ROLE tf_paper_role NOLOGIN;
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_autofactory_role') THEN
        CREATE ROLE tf_autofactory_role NOLOGIN;
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_tax_role') THEN
        CREATE ROLE tf_tax_role NOLOGIN;
    END IF;
END $$;

-- Role grants and hard REVOKE walls (m0007..m0020)
GRANT SELECT, INSERT, UPDATE ON
    broker_accounts, instrument_master, broker_token_map, reconciliation_diffs, broker_health_events,
    oms_baskets, oms_orders, oms_fills, oms_virtual_positions, oms_paper_capital_ledger, oms_sim_calibration,
    rms_span_files, rms_limit_profiles, rms_broker_margin_snapshots, rms_risk_events,
    user_policies, policy_change_log, policy_runtime_state,
    kernel_wal_segments, kernel_checkpoints, kernel_reconciliation_runs,
    kill_switch_state, kill_switch_events, kill_rearm_challenges,
    regime_history, regime_affinity_matrix, regime_transitions,
    position_mgmt_specs, managed_positions, position_adjustment_events,
    decision_ledger, trade_actions, post_exit_outcomes,
    strategy_broker_deployments, promotion_dossiers, promotion_certificates, cert_revocations, retirement_postmortems,
    notifications, notification_deliveries, notification_routes, notification_nonces, notification_digest_buffer,
    chaos_scorecards, ui_operator_preferences, ui_push_subscriptions, ui_saved_views
    TO tf_live_role;

GRANT SELECT ON
    market_holidays, market_session_slots, broker_session_windows, bitemporal_contract_rules,
    bitemporal_fee_schedules, bitemporal_tax_rules, surveillance_lists, symbol_lineage,
    corporate_actions, grandfathered_fmv_20180131, circular_impact_reports,
    lakehouse_partitions, lakehouse_snapshots, lakehouse_snapshot_files, data_quality_issues, offsite_restore_drills,
    strategy_catalog, gauntlet_reports, feature_ic_stats, ml_models, ml_drift_metrics, ml_shadow_comparisons,
    registry_global_counters
    TO tf_live_role;

REVOKE DELETE ON decision_ledger, oms_fills, kill_switch_events, promotion_certificates FROM tf_live_role;
REVOKE UPDATE, DELETE ON registry_global_counters FROM tf_live_role;

GRANT SELECT, INSERT, UPDATE ON
    oms_baskets, oms_orders, oms_fills, oms_virtual_positions, oms_paper_capital_ledger,
    decision_ledger, trade_actions, post_exit_outcomes,
    kernel_wal_segments, kernel_checkpoints, kernel_reconciliation_runs,
    rms_broker_margin_snapshots, rms_risk_events
    TO tf_paper_role;

GRANT SELECT ON
    instrument_master, broker_token_map, broker_health_events,
    strategy_catalog, gauntlet_reports, feature_ic_stats, ml_models, ml_drift_metrics, ml_shadow_comparisons,
    regime_history, regime_affinity_matrix, regime_transitions,
    position_mgmt_specs, managed_positions, position_adjustment_events,
    market_holidays, market_session_slots, broker_session_windows, bitemporal_contract_rules,
    bitemporal_fee_schedules, bitemporal_tax_rules, surveillance_lists, symbol_lineage, corporate_actions,
    lakehouse_partitions, lakehouse_snapshots, lakehouse_snapshot_files,
    user_policies, policy_runtime_state, kill_switch_state
    TO tf_paper_role;

REVOKE ALL ON
    promotion_certificates, cert_revocations,
    tax_entities, tax_trade_fills, tax_fifo_lots, tax_matched_disposals,
    tax_business_pnl, tax_business_expenses, tax_recon_diffs, tax_fy_snapshots
    FROM tf_paper_role;

GRANT SELECT, INSERT, UPDATE ON
    strategy_catalog, gauntlet_reports, feature_ic_stats, ml_models, ml_drift_metrics, ml_shadow_comparisons,
    regime_history, regime_affinity_matrix, regime_transitions, position_mgmt_specs,
    registry_global_counters, registry_holdout_touches, registry_trials, registry_memo_cache, compute_parity_runs,
    autofactory_config, autofactory_campaigns, autofactory_funnel_events, autofactory_shadow_slots
    TO tf_autofactory_role;

GRANT SELECT ON
    decision_ledger, trade_actions, post_exit_outcomes,
    market_holidays, market_session_slots, bitemporal_contract_rules, bitemporal_fee_schedules, bitemporal_tax_rules,
    lakehouse_partitions, lakehouse_snapshots, lakehouse_snapshot_files,
    user_policies, strategy_broker_deployments
    TO tf_autofactory_role;

GRANT SELECT, INSERT ON promotion_dossiers TO tf_autofactory_role;

REVOKE ALL ON
    promotion_certificates, cert_revocations,
    oms_orders, oms_fills, oms_baskets,
    kill_switch_state, kill_rearm_challenges,
    tax_trade_fills, tax_fy_snapshots
    FROM tf_autofactory_role;

GRANT SELECT, INSERT, UPDATE ON
    tax_entities, tax_trade_fills, tax_fifo_lots, tax_matched_disposals,
    tax_business_pnl, tax_business_expenses, tax_recon_diffs, tax_fy_snapshots
    TO tf_tax_role;

GRANT SELECT ON
    oms_fills, bitemporal_tax_rules, corporate_actions, grandfathered_fmv_20180131, symbol_lineage, instrument_master
    TO tf_tax_role;

REVOKE ALL ON
    oms_orders, promotion_certificates, kill_switch_state, user_policies,
    autofactory_config, autofactory_campaigns, autofactory_funnel_events, autofactory_shadow_slots
    FROM tf_tax_role;
REVOKE DELETE ON tax_fy_snapshots FROM tf_tax_role;

ALTER TABLE oms_orders ENABLE ROW LEVEL SECURITY;

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_policies WHERE tablename = 'oms_orders' AND policyname = 'paper_role_only'
    ) THEN
        CREATE POLICY paper_role_only ON oms_orders FOR ALL TO tf_paper_role
            USING (mode = 'PAPER') WITH CHECK (mode = 'PAPER');
    END IF;
    IF NOT EXISTS (
        SELECT 1 FROM pg_policies WHERE tablename = 'oms_orders' AND policyname = 'live_role_all'
    ) THEN
        CREATE POLICY live_role_all ON oms_orders FOR ALL TO tf_live_role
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
DROP POLICY IF EXISTS paper_role_only ON oms_orders;
DROP POLICY IF EXISTS live_role_all ON oms_orders;
ALTER TABLE oms_orders DISABLE ROW LEVEL SECURITY;

REVOKE ALL ON ALL TABLES IN SCHEMA public FROM tf_live_role, tf_paper_role, tf_autofactory_role, tf_tax_role;

DROP INDEX IF EXISTS idx_brin_trade_actions_ts;
DROP INDEX IF EXISTS idx_brin_decision_ledger_ts;
DROP INDEX IF EXISTS idx_brin_broker_health_recorded;
DROP INDEX IF EXISTS idx_brin_regime_history_ts;
DROP INDEX IF EXISTS idx_brin_rms_events_ts;
DROP INDEX IF EXISTS idx_brin_rms_margin_ts;
DROP INDEX IF EXISTS idx_brin_oms_fills_ts;
DROP INDEX IF EXISTS idx_brin_oms_orders_created_ts;

DROP TABLE IF EXISTS ui_saved_views;
DROP TABLE IF EXISTS ui_push_subscriptions;
DROP TABLE IF EXISTS ui_operator_preferences;
DROP TABLE IF EXISTS chaos_scorecards;
                "#,
            )
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn m0020_chaos_scorecards() {
        let src = include_str!("m0020_tf_c20_chaos_ui_and_sql_roles.rs");
        assert!(src.contains("CREATE TABLE IF NOT EXISTS chaos_scorecards"));
        assert!(
            src.contains("overall_status TEXT NOT NULL CHECK (overall_status IN ('PASS','FAIL'))")
        );
        assert!(
            src.contains("ci_exit_code   SMALLINT NOT NULL CHECK (ci_exit_code BETWEEN 0 AND 5)")
        );
        assert!(src.contains("scorecard_json JSONB NOT NULL"));
        for role in [
            "tf_live_role",
            "tf_paper_role",
            "tf_autofactory_role",
            "tf_tax_role",
        ] {
            assert!(src.contains(role), "missing role {role}");
        }
        assert!(src.contains("DROP TABLE IF EXISTS chaos_scorecards;"));
    }
}
