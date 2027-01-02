//! m0032: Trade Journal & Decision Ledger hardening.
//!
//! Adds:
//! - `embedding_version` and `sealed_at` columns on `decision_ledger`
//! - `postmortem_reports`, `journal_exports`, and `journal_statement_reconciliations` tables (3 tables)
//! - Financial immutability triggers (`BEFORE UPDATE OR DELETE`) on `decision_ledger`,
//!   `trade_actions`, and `trade_timing_counterfactuals` (`ERRCODE = 'insufficient_privilege'`)
//! - Row-Level Security isolating `LIVE` vs `PAPER` rows on `decision_ledger`, `trade_actions`,
//!   `post_exit_outcomes`, `journal_period_rollups`, and `trade_timing_counterfactuals`
//! - Non-superuser sequence & role grants (`tf_live_role`, `tf_live_rw`, `tf_autofactory_ro` guarded).

use sea_orm_migration::prelude::*;

/// Forward DDL for Trade Journal hardening (additive & non-destructive).
pub const M0032_UP_SQL: &str = r#"
ALTER TABLE decision_ledger
    ADD COLUMN IF NOT EXISTS embedding_version SMALLINT NOT NULL DEFAULT 1;

ALTER TABLE decision_ledger
    ADD COLUMN IF NOT EXISTS sealed_at TIMESTAMPTZ;

CREATE TABLE IF NOT EXISTS postmortem_reports (
    report_id                    UUID PRIMARY KEY,
    cadence                      TEXT NOT NULL CHECK (cadence IN ('DAILY_NSE_BSE','DAILY_MCX','WEEKLY')),
    window_label                 TEXT NOT NULL,
    facts_json                   JSONB NOT NULL,
    facts_sha256                 CHAR(64) NOT NULL,
    markdown                     TEXT NOT NULL,
    hallucination_guard_passed   BOOLEAN NOT NULL,
    used_deterministic_fallback  BOOLEAN NOT NULL,
    taken_trades                 BIGINT NOT NULL DEFAULT 0 CHECK (taken_trades >= 0),
    total_net_pnl_paise          BIGINT NOT NULL DEFAULT 0,
    created_at                   TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (cadence, window_label)
);

CREATE INDEX IF NOT EXISTS idx_postmortem_reports_cadence_created
    ON postmortem_reports (cadence, created_at DESC);

CREATE TABLE IF NOT EXISTS journal_exports (
    export_id     UUID PRIMARY KEY,
    format        TEXT NOT NULL CHECK (format IN ('CSV','NDJSON','PARQUET')),
    mode_filter   TEXT NOT NULL CHECK (mode_filter IN ('ALL','LIVE','PAPER','SHADOW')),
    from_date     DATE,
    to_date       DATE,
    row_count     INTEGER NOT NULL DEFAULT 0 CHECK (row_count >= 0),
    sha256_hex    CHAR(64) NOT NULL,
    blob_key      TEXT NOT NULL,
    status        TEXT NOT NULL DEFAULT 'READY' CHECK (status IN ('QUEUED','READY','FAILED')),
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_journal_exports_created
    ON journal_exports (created_at DESC);

CREATE TABLE IF NOT EXISTS journal_statement_reconciliations (
    recon_id              UUID PRIMARY KEY,
    decision_id           UUID,
    broker_id             SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3)),
    symbol                TEXT NOT NULL,
    trade_date            DATE NOT NULL,
    truefill_net_paise    BIGINT NOT NULL,
    broker_note_net_paise BIGINT NOT NULL,
    diff_paise            BIGINT NOT NULL,
    likely_cause          TEXT NOT NULL DEFAULT '',
    status                TEXT NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN','RESOLVED','DISPUTED')),
    checked_at            TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_journal_stmt_recon_status_date
    ON journal_statement_reconciliations (status, trade_date DESC);

-- Financial immutability triggers
CREATE OR REPLACE FUNCTION tf_forbid_decision_ledger_financial_mutation() RETURNS trigger AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'decision_ledger rows are immutable and cannot be deleted'
            USING ERRCODE = 'insufficient_privilege';
    END IF;

    -- Identity / execution columns are always immutable.
    IF NEW.decision_id IS DISTINCT FROM OLD.decision_id
       OR NEW.signal_month IS DISTINCT FROM OLD.signal_month
       OR NEW.signal_ts_ns IS DISTINCT FROM OLD.signal_ts_ns
       OR NEW.mode IS DISTINCT FROM OLD.mode
       OR NEW.taken IS DISTINCT FROM OLD.taken
       OR NEW.strategy_id IS DISTINCT FROM OLD.strategy_id
       OR NEW.strategy_ir_hash IS DISTINCT FROM OLD.strategy_ir_hash
       OR NEW.broker_account_id IS DISTINCT FROM OLD.broker_account_id
       OR NEW.instrument_key IS DISTINCT FROM OLD.instrument_key
       OR NEW.instrument_id IS DISTINCT FROM OLD.instrument_id
       OR NEW.cert_hash IS DISTINCT FROM OLD.cert_hash
       OR NEW.provenance_code IS DISTINCT FROM OLD.provenance_code
       OR NEW.currency_code IS DISTINCT FROM OLD.currency_code
    THEN
        RAISE EXCEPTION 'decision_ledger identity columns are immutable'
            USING ERRCODE = 'insufficient_privilege';
    END IF;

    -- Once sealed, OR if a financial column already had a non-NULL value, forbid mutation.
    IF OLD.sealed_at IS NOT NULL THEN
        IF NEW.sealed_at IS DISTINCT FROM OLD.sealed_at
           OR NEW.base_signal_paise IS DISTINCT FROM OLD.base_signal_paise
           OR NEW.regime_routing_paise IS DISTINCT FROM OLD.regime_routing_paise
           OR NEW.ml_entry_exit_paise IS DISTINCT FROM OLD.ml_entry_exit_paise
           OR NEW.position_mgmt_paise IS DISTINCT FROM OLD.position_mgmt_paise
           OR NEW.l5_slippage_paise IS DISTINCT FROM OLD.l5_slippage_paise
           OR NEW.statutory_charges_paise IS DISTINCT FROM OLD.statutory_charges_paise
           OR NEW.net_pnl_paise IS DISTINCT FROM OLD.net_pnl_paise
           OR NEW.mae_bps IS DISTINCT FROM OLD.mae_bps
           OR NEW.mfe_bps IS DISTINCT FROM OLD.mfe_bps
        THEN
            RAISE EXCEPTION 'decision_ledger financial columns are immutable after sealing'
                USING ERRCODE = 'insufficient_privilege';
        END IF;
    ELSE
        IF (OLD.base_signal_paise IS NOT NULL AND NEW.base_signal_paise IS DISTINCT FROM OLD.base_signal_paise)
           OR (OLD.regime_routing_paise IS NOT NULL AND NEW.regime_routing_paise IS DISTINCT FROM OLD.regime_routing_paise)
           OR (OLD.ml_entry_exit_paise IS NOT NULL AND NEW.ml_entry_exit_paise IS DISTINCT FROM OLD.ml_entry_exit_paise)
           OR (OLD.position_mgmt_paise IS NOT NULL AND NEW.position_mgmt_paise IS DISTINCT FROM OLD.position_mgmt_paise)
           OR (OLD.l5_slippage_paise IS NOT NULL AND NEW.l5_slippage_paise IS DISTINCT FROM OLD.l5_slippage_paise)
           OR (OLD.statutory_charges_paise IS NOT NULL AND NEW.statutory_charges_paise IS DISTINCT FROM OLD.statutory_charges_paise)
           OR (OLD.net_pnl_paise IS NOT NULL AND NEW.net_pnl_paise IS DISTINCT FROM OLD.net_pnl_paise)
           OR (OLD.mae_bps IS NOT NULL AND NEW.mae_bps IS DISTINCT FROM OLD.mae_bps)
           OR (OLD.mfe_bps IS NOT NULL AND NEW.mfe_bps IS DISTINCT FROM OLD.mfe_bps)
        THEN
            RAISE EXCEPTION 'decision_ledger populated financial columns are immutable'
                USING ERRCODE = 'insufficient_privilege';
        END IF;
    END IF;

    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS trg_decision_ledger_financial_immutable ON decision_ledger;
CREATE TRIGGER trg_decision_ledger_financial_immutable
    BEFORE UPDATE OR DELETE ON decision_ledger
    FOR EACH ROW EXECUTE FUNCTION tf_forbid_decision_ledger_financial_mutation();

CREATE OR REPLACE FUNCTION tf_forbid_trade_actions_mutation() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'trade_actions is strictly append-only'
        USING ERRCODE = 'insufficient_privilege';
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS trg_trade_actions_immutable ON trade_actions;
CREATE TRIGGER trg_trade_actions_immutable
    BEFORE UPDATE OR DELETE ON trade_actions
    FOR EACH ROW EXECUTE FUNCTION tf_forbid_trade_actions_mutation();

CREATE OR REPLACE FUNCTION tf_forbid_ttc_financial_mutation() RETURNS trigger AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'trade_timing_counterfactuals rows cannot be deleted'
            USING ERRCODE = 'insufficient_privilege';
    END IF;

    IF NEW.decision_id IS DISTINCT FROM OLD.decision_id
       OR NEW.decision_month IS DISTINCT FROM OLD.decision_month
       OR NEW.mode IS DISTINCT FROM OLD.mode
       OR NEW.broker_id IS DISTINCT FROM OLD.broker_id
       OR NEW.strategy_id IS DISTINCT FROM OLD.strategy_id
       OR NEW.closed_date IS DISTINCT FROM OLD.closed_date
       OR NEW.hold_secs IS DISTINCT FROM OLD.hold_secs
       OR NEW.entry_efficiency_bps IS DISTINCT FROM OLD.entry_efficiency_bps
       OR NEW.entry_verdict IS DISTINCT FROM OLD.entry_verdict
       OR NEW.entry_offset_pnl_paise IS DISTINCT FROM OLD.entry_offset_pnl_paise
       OR NEW.entry_stop_out_mask IS DISTINCT FROM OLD.entry_stop_out_mask
       OR NEW.exit_efficiency_bps IS DISTINCT FROM OLD.exit_efficiency_bps
       OR NEW.exit_verdict IS DISTINCT FROM OLD.exit_verdict
       OR NEW.edge_ratio_bps IS DISTINCT FROM OLD.edge_ratio_bps
       OR NEW.giveback_bps IS DISTINCT FROM OLD.giveback_bps
       OR NEW.price_mae_bps IS DISTINCT FROM OLD.price_mae_bps
       OR NEW.price_mfe_bps IS DISTINCT FROM OLD.price_mfe_bps
       OR NEW.price_mae_paise IS DISTINCT FROM OLD.price_mae_paise
       OR NEW.price_mfe_paise IS DISTINCT FROM OLD.price_mfe_paise
       OR NEW.position_mae_bps IS DISTINCT FROM OLD.position_mae_bps
       OR NEW.position_mfe_bps IS DISTINCT FROM OLD.position_mfe_bps
       OR NEW.position_mae_paise IS DISTINCT FROM OLD.position_mae_paise
       OR NEW.position_mfe_paise IS DISTINCT FROM OLD.position_mfe_paise
       OR NEW.exit_offset_pnl_paise IS DISTINCT FROM OLD.exit_offset_pnl_paise
       OR NEW.offset_overflow_flag IS DISTINCT FROM OLD.offset_overflow_flag
       OR NEW.efficiency_quadrant IS DISTINCT FROM OLD.efficiency_quadrant
       OR NEW.gross_pnl_paise IS DISTINCT FROM OLD.gross_pnl_paise
       OR NEW.brokerage_paise IS DISTINCT FROM OLD.brokerage_paise
       OR NEW.stt_ctt_paise IS DISTINCT FROM OLD.stt_ctt_paise
       OR NEW.exchange_txn_paise IS DISTINCT FROM OLD.exchange_txn_paise
       OR NEW.sebi_fee_paise IS DISTINCT FROM OLD.sebi_fee_paise
       OR NEW.stamp_duty_paise IS DISTINCT FROM OLD.stamp_duty_paise
       OR NEW.ipft_paise IS DISTINCT FROM OLD.ipft_paise
       OR NEW.dp_charges_paise IS DISTINCT FROM OLD.dp_charges_paise
       OR NEW.gst_paise IS DISTINCT FROM OLD.gst_paise
       OR NEW.total_fees_paise IS DISTINCT FROM OLD.total_fees_paise
       OR NEW.decision_to_arrival_slip_paise IS DISTINCT FROM OLD.decision_to_arrival_slip_paise
       OR NEW.market_impact_slip_paise IS DISTINCT FROM OLD.market_impact_slip_paise
       OR NEW.spread_cost_paise IS DISTINCT FROM OLD.spread_cost_paise
       OR NEW.total_slippage_paise IS DISTINCT FROM OLD.total_slippage_paise
       OR NEW.net_pnl_paise IS DISTINCT FROM OLD.net_pnl_paise
       OR NEW.fee_drag_bps IS DISTINCT FROM OLD.fee_drag_bps
       OR NEW.waterfall_check_delta_paise IS DISTINCT FROM OLD.waterfall_check_delta_paise
       OR NEW.entry_reason_code IS DISTINCT FROM OLD.entry_reason_code
       OR NEW.exit_reason_code IS DISTINCT FROM OLD.exit_reason_code
    THEN
        RAISE EXCEPTION 'trade_timing_counterfactuals financial and timing columns are immutable'
            USING ERRCODE = 'insufficient_privilege';
    END IF;

    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS trg_ttc_financial_immutable ON trade_timing_counterfactuals;
CREATE TRIGGER trg_ttc_financial_immutable
    BEFORE UPDATE OR DELETE ON trade_timing_counterfactuals
    FOR EACH ROW EXECUTE FUNCTION tf_forbid_ttc_financial_mutation();

-- Row-Level Security isolating LIVE vs PAPER across decision & journal tables
ALTER TABLE decision_ledger ENABLE ROW LEVEL SECURITY;
ALTER TABLE trade_actions ENABLE ROW LEVEL SECURITY;
ALTER TABLE post_exit_outcomes ENABLE ROW LEVEL SECURITY;
ALTER TABLE journal_period_rollups ENABLE ROW LEVEL SECURITY;
ALTER TABLE trade_timing_counterfactuals ENABLE ROW LEVEL SECURITY;

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_policies WHERE tablename = 'decision_ledger' AND policyname = 'paper_role_decision_ledger_only') THEN
        CREATE POLICY paper_role_decision_ledger_only ON decision_ledger FOR ALL TO tf_paper_role
            USING (mode = 'PAPER') WITH CHECK (mode = 'PAPER');
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_policies WHERE tablename = 'decision_ledger' AND policyname = 'live_role_decision_ledger_all') THEN
        CREATE POLICY live_role_decision_ledger_all ON decision_ledger FOR ALL TO tf_live_role
            USING (true) WITH CHECK (true);
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_live_rw') THEN
        IF NOT EXISTS (SELECT 1 FROM pg_policies WHERE tablename = 'decision_ledger' AND policyname = 'live_rw_decision_ledger_all') THEN
            CREATE POLICY live_rw_decision_ledger_all ON decision_ledger FOR ALL TO tf_live_rw
                USING (true) WITH CHECK (true);
        END IF;
        GRANT SELECT, INSERT, UPDATE ON decision_ledger, trade_actions, post_exit_outcomes,
            journal_period_rollups, trade_timing_counterfactuals, rl_learning_snapshots,
            postmortem_reports, journal_exports, journal_statement_reconciliations TO tf_live_rw;
        GRANT USAGE, SELECT ON SEQUENCE journal_period_rollups_rollup_id_seq TO tf_live_rw;
    END IF;

    IF NOT EXISTS (SELECT 1 FROM pg_policies WHERE tablename = 'journal_period_rollups' AND policyname = 'paper_role_jpr_only') THEN
        CREATE POLICY paper_role_jpr_only ON journal_period_rollups FOR ALL TO tf_paper_role
            USING (mode = 'PAPER') WITH CHECK (mode = 'PAPER');
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_policies WHERE tablename = 'journal_period_rollups' AND policyname = 'live_role_jpr_all') THEN
        CREATE POLICY live_role_jpr_all ON journal_period_rollups FOR ALL TO tf_live_role
            USING (true) WITH CHECK (true);
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_live_rw') THEN
        IF NOT EXISTS (SELECT 1 FROM pg_policies WHERE tablename = 'journal_period_rollups' AND policyname = 'live_rw_jpr_all') THEN
            CREATE POLICY live_rw_jpr_all ON journal_period_rollups FOR ALL TO tf_live_rw
                USING (true) WITH CHECK (true);
        END IF;
    END IF;

    IF NOT EXISTS (SELECT 1 FROM pg_policies WHERE tablename = 'trade_timing_counterfactuals' AND policyname = 'paper_role_ttc_only') THEN
        CREATE POLICY paper_role_ttc_only ON trade_timing_counterfactuals FOR ALL TO tf_paper_role
            USING (mode = 'PAPER') WITH CHECK (mode = 'PAPER');
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_policies WHERE tablename = 'trade_timing_counterfactuals' AND policyname = 'live_role_ttc_all') THEN
        CREATE POLICY live_role_ttc_all ON trade_timing_counterfactuals FOR ALL TO tf_live_role
            USING (true) WITH CHECK (true);
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_live_rw') THEN
        IF NOT EXISTS (SELECT 1 FROM pg_policies WHERE tablename = 'trade_timing_counterfactuals' AND policyname = 'live_rw_ttc_all') THEN
            CREATE POLICY live_rw_ttc_all ON trade_timing_counterfactuals FOR ALL TO tf_live_rw
                USING (true) WITH CHECK (true);
        END IF;
    END IF;

    IF NOT EXISTS (SELECT 1 FROM pg_policies WHERE tablename = 'trade_actions' AND policyname = 'paper_role_trade_actions_only') THEN
        CREATE POLICY paper_role_trade_actions_only ON trade_actions FOR ALL TO tf_paper_role
            USING (EXISTS (
                SELECT 1 FROM decision_ledger d
                WHERE d.decision_id = trade_actions.decision_id
                  AND d.signal_month = trade_actions.decision_month
                  AND d.mode = 'PAPER'
            ))
            WITH CHECK (EXISTS (
                SELECT 1 FROM decision_ledger d
                WHERE d.decision_id = trade_actions.decision_id
                  AND d.signal_month = trade_actions.decision_month
                  AND d.mode = 'PAPER'
            ));
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_policies WHERE tablename = 'trade_actions' AND policyname = 'live_role_trade_actions_all') THEN
        CREATE POLICY live_role_trade_actions_all ON trade_actions FOR ALL TO tf_live_role
            USING (true) WITH CHECK (true);
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_live_rw') THEN
        IF NOT EXISTS (SELECT 1 FROM pg_policies WHERE tablename = 'trade_actions' AND policyname = 'live_rw_trade_actions_all') THEN
            CREATE POLICY live_rw_trade_actions_all ON trade_actions FOR ALL TO tf_live_rw
                USING (true) WITH CHECK (true);
        END IF;
    END IF;

    IF NOT EXISTS (SELECT 1 FROM pg_policies WHERE tablename = 'post_exit_outcomes' AND policyname = 'paper_role_peo_only') THEN
        CREATE POLICY paper_role_peo_only ON post_exit_outcomes FOR ALL TO tf_paper_role
            USING (EXISTS (
                SELECT 1 FROM decision_ledger d
                WHERE d.decision_id = post_exit_outcomes.decision_id
                  AND d.signal_month = post_exit_outcomes.decision_month
                  AND d.mode = 'PAPER'
            ))
            WITH CHECK (EXISTS (
                SELECT 1 FROM decision_ledger d
                WHERE d.decision_id = post_exit_outcomes.decision_id
                  AND d.signal_month = post_exit_outcomes.decision_month
                  AND d.mode = 'PAPER'
            ));
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_policies WHERE tablename = 'post_exit_outcomes' AND policyname = 'live_role_peo_all') THEN
        CREATE POLICY live_role_peo_all ON post_exit_outcomes FOR ALL TO tf_live_role
            USING (true) WITH CHECK (true);
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_live_rw') THEN
        IF NOT EXISTS (SELECT 1 FROM pg_policies WHERE tablename = 'post_exit_outcomes' AND policyname = 'live_rw_peo_all') THEN
            CREATE POLICY live_rw_peo_all ON post_exit_outcomes FOR ALL TO tf_live_rw
                USING (true) WITH CHECK (true);
        END IF;
    END IF;

    IF NOT EXISTS (SELECT 1 FROM pg_policies WHERE tablename = 'decision_ledger' AND policyname = 'autofactory_decision_ledger_ro') THEN
        CREATE POLICY autofactory_decision_ledger_ro ON decision_ledger FOR SELECT TO tf_autofactory_role
            USING (true);
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_policies WHERE tablename = 'journal_period_rollups' AND policyname = 'autofactory_jpr_ro') THEN
        CREATE POLICY autofactory_jpr_ro ON journal_period_rollups FOR SELECT TO tf_autofactory_role
            USING (true);
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_policies WHERE tablename = 'trade_timing_counterfactuals' AND policyname = 'autofactory_ttc_ro') THEN
        CREATE POLICY autofactory_ttc_ro ON trade_timing_counterfactuals FOR SELECT TO tf_autofactory_role
            USING (true);
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_autofactory_ro') THEN
        REVOKE ALL ON postmortem_reports, journal_exports, journal_statement_reconciliations FROM tf_autofactory_ro;
    END IF;
END $$;

GRANT USAGE, SELECT ON SEQUENCE journal_period_rollups_rollup_id_seq TO tf_live_role;
GRANT SELECT, INSERT, UPDATE ON postmortem_reports, journal_exports, journal_statement_reconciliations TO tf_live_role;
REVOKE DELETE ON decision_ledger, trade_actions, post_exit_outcomes, trade_timing_counterfactuals,
    postmortem_reports, journal_exports FROM tf_live_role, tf_paper_role;
REVOKE ALL ON postmortem_reports, journal_exports, journal_statement_reconciliations FROM tf_tax_role;
"#;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(M0032_UP_SQL)
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        /// Reversible rollback DDL for m0032.
        const M0032_DOWN_SQL: &str = r#"
DROP POLICY IF EXISTS autofactory_ttc_ro ON trade_timing_counterfactuals;
DROP POLICY IF EXISTS autofactory_jpr_ro ON journal_period_rollups;
DROP POLICY IF EXISTS autofactory_decision_ledger_ro ON decision_ledger;
DROP POLICY IF EXISTS live_rw_peo_all ON post_exit_outcomes;
DROP POLICY IF EXISTS live_role_peo_all ON post_exit_outcomes;
DROP POLICY IF EXISTS paper_role_peo_only ON post_exit_outcomes;
DROP POLICY IF EXISTS live_rw_trade_actions_all ON trade_actions;
DROP POLICY IF EXISTS live_role_trade_actions_all ON trade_actions;
DROP POLICY IF EXISTS paper_role_trade_actions_only ON trade_actions;
DROP POLICY IF EXISTS live_rw_ttc_all ON trade_timing_counterfactuals;
DROP POLICY IF EXISTS live_role_ttc_all ON trade_timing_counterfactuals;
DROP POLICY IF EXISTS paper_role_ttc_only ON trade_timing_counterfactuals;
DROP POLICY IF EXISTS live_rw_jpr_all ON journal_period_rollups;
DROP POLICY IF EXISTS live_role_jpr_all ON journal_period_rollups;
DROP POLICY IF EXISTS paper_role_jpr_only ON journal_period_rollups;
DROP POLICY IF EXISTS live_rw_decision_ledger_all ON decision_ledger;
DROP POLICY IF EXISTS live_role_decision_ledger_all ON decision_ledger;
DROP POLICY IF EXISTS paper_role_decision_ledger_only ON decision_ledger;

ALTER TABLE trade_timing_counterfactuals DISABLE ROW LEVEL SECURITY;
ALTER TABLE journal_period_rollups DISABLE ROW LEVEL SECURITY;
ALTER TABLE post_exit_outcomes DISABLE ROW LEVEL SECURITY;
ALTER TABLE trade_actions DISABLE ROW LEVEL SECURITY;
ALTER TABLE decision_ledger DISABLE ROW LEVEL SECURITY;

DROP TRIGGER IF EXISTS trg_ttc_financial_immutable ON trade_timing_counterfactuals;
DROP FUNCTION IF EXISTS tf_forbid_ttc_financial_mutation();
DROP TRIGGER IF EXISTS trg_trade_actions_immutable ON trade_actions;
DROP FUNCTION IF EXISTS tf_forbid_trade_actions_mutation();
DROP TRIGGER IF EXISTS trg_decision_ledger_financial_immutable ON decision_ledger;
DROP FUNCTION IF EXISTS tf_forbid_decision_ledger_financial_mutation();

REVOKE ALL ON journal_statement_reconciliations, journal_exports, postmortem_reports
    FROM tf_live_role, tf_paper_role, tf_tax_role;
DROP TABLE IF EXISTS journal_statement_reconciliations;
DROP TABLE IF EXISTS journal_exports;
DROP TABLE IF EXISTS postmortem_reports;

ALTER TABLE decision_ledger DROP COLUMN IF EXISTS sealed_at;
ALTER TABLE decision_ledger DROP COLUMN IF EXISTS embedding_version;
"#;
        manager
            .get_connection()
            .execute_unprepared(M0032_DOWN_SQL)
            .await?;
        Ok(())
    }
}
