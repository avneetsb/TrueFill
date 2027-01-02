//! m0015: dual-horizon causal regime tables and house-money position management tables (6 tables).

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
CREATE TABLE IF NOT EXISTS regime_history (
    ts_ns               BIGINT NOT NULL,
    underlying_key      BIGINT NOT NULL,
    macro_probs         REAL[] NOT NULL CHECK (array_length(macro_probs, 1) = 6),
    intraday_probs      REAL[] NOT NULL CHECK (array_length(intraday_probs, 1) = 4),
    active_macro        TEXT NOT NULL,
    active_intraday     TEXT NOT NULL,
    gex_paise           BIGINT NOT NULL,
    gex_adv_ratio       REAL NOT NULL,
    changepoint_prob    REAL NOT NULL,
    shock_bypass_active BOOLEAN NOT NULL,
    unknown_tail_flag   BOOLEAN NOT NULL,
    calendar_flags      SMALLINT NOT NULL,
    PRIMARY KEY (ts_ns, underlying_key)
);

CREATE TABLE IF NOT EXISTS regime_affinity_matrix (
    strategy_id   UUID NOT NULL,
    ml_model_hash BYTEA NOT NULL CHECK (octet_length(ml_model_hash) = 32),
    regime_key    TEXT NOT NULL,
    n_oos         INTEGER NOT NULL DEFAULT 0,
    n_live        INTEGER NOT NULL DEFAULT 0,
    mu_n          DOUBLE PRECISION NOT NULL,
    kappa_n       DOUBLE PRECISION NOT NULL,
    alpha_n       DOUBLE PRECISION NOT NULL,
    beta_n        DOUBLE PRECISION NOT NULL,
    affinity_lcb  DOUBLE PRECISION NOT NULL,
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (strategy_id, ml_model_hash, regime_key)
);

CREATE TABLE IF NOT EXISTS regime_transitions (
    transition_id       UUID PRIMARY KEY,
    ts_ns               BIGINT NOT NULL,
    horizon             TEXT NOT NULL CHECK (horizon IN ('MACRO', 'INTRADAY')),
    from_state          TEXT NOT NULL,
    to_state            TEXT NOT NULL,
    trigger_prob        REAL NOT NULL,
    dwell_elapsed_sec   INTEGER NOT NULL,
    bocpd_bypass        BOOLEAN NOT NULL,
    affected_strategies JSONB NOT NULL
);

CREATE TABLE IF NOT EXISTS position_mgmt_specs (
    spec_hash            BYTEA PRIMARY KEY CHECK (octet_length(spec_hash) = 32),
    name                 TEXT NOT NULL,
    allow_averaging_down BOOLEAN NOT NULL DEFAULT FALSE,
    spec_json            JSONB NOT NULL,
    created_at           TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS managed_positions (
    position_id                UUID PRIMARY KEY,
    strategy_id                UUID NOT NULL,
    spec_hash                  BYTEA NOT NULL REFERENCES position_mgmt_specs(spec_hash),
    state                      TEXT NOT NULL CHECK (state IN ('OPEN', 'SCALING_OUT', 'CONVERTED_FREE', 'CLOSED')),
    initial_1r_paise           BIGINT NOT NULL CHECK (initial_1r_paise > 0),
    combined_stop_1e4          BIGINT NOT NULL,
    locked_risk_paise          BIGINT NOT NULL,
    realized_partial_pnl_paise BIGINT NOT NULL DEFAULT 0,
    tranche_count              SMALLINT NOT NULL DEFAULT 1,
    roll_count                 SMALLINT NOT NULL DEFAULT 0,
    opened_at                  TIMESTAMPTZ NOT NULL,
    closed_at                  TIMESTAMPTZ
);

CREATE TABLE IF NOT EXISTS position_adjustment_events (
    event_id        UUID PRIMARY KEY,
    position_id     UUID NOT NULL REFERENCES managed_positions(position_id),
    ts_ns           BIGINT NOT NULL,
    action_type     TEXT NOT NULL CHECK (action_type IN (
        'ADD_TRANCHE', 'SCALE_OUT', 'MOVE_STOP', 'ROLL_UNTESTED',
        'ROLL_TESTED', 'ROLL_EXPIRY', 'CONVERT_FREE_SPREAD', 'DELTA_HEDGE', 'REJECTED'
    )),
    order_intent    TEXT NOT NULL CHECK (order_intent IN ('OPENING', 'SCALE_IN', 'RISK_REDUCING', 'EMERGENCY_FLATTEN')),
    outcome         TEXT NOT NULL CHECK (outcome IN ('EXECUTED', 'BLOCKED_RMS', 'BLOCKED_POLICY', 'BLOCKED_GUARD')),
    reject_reason   TEXT,
    est_cost_paise  BIGINT NOT NULL,
    delta_pnl_paise BIGINT NOT NULL DEFAULT 0,
    payload_json    JSONB NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_pos_adj_position_ts
    ON position_adjustment_events (position_id, ts_ns);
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
DROP TABLE IF EXISTS position_adjustment_events;
DROP TABLE IF EXISTS managed_positions;
DROP TABLE IF EXISTS position_mgmt_specs;
DROP TABLE IF EXISTS regime_transitions;
DROP TABLE IF EXISTS regime_affinity_matrix;
DROP TABLE IF EXISTS regime_history;
                "#,
            )
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    const SRC: &str = include_str!("m0015_tf_regime_and_position_mgmt.rs");

    #[test]
    fn m0015_position_tables() {
        let up_section = SRC.split("async fn down(").next().unwrap_or("");
        for required in [
            "CREATE TABLE IF NOT EXISTS position_mgmt_specs",
            "CHECK (octet_length(spec_hash) = 32)",
            "allow_averaging_down BOOLEAN NOT NULL DEFAULT FALSE",
            "CREATE TABLE IF NOT EXISTS managed_positions",
            "REFERENCES position_mgmt_specs(spec_hash)",
            "CHECK (state IN ('OPEN', 'SCALING_OUT', 'CONVERTED_FREE', 'CLOSED'))",
            "CHECK (initial_1r_paise > 0)",
            "CREATE TABLE IF NOT EXISTS position_adjustment_events",
            "REFERENCES managed_positions(position_id)",
            "'ADD_TRANCHE'",
            "'SCALE_OUT'",
            "'MOVE_STOP'",
            "'ROLL_UNTESTED'",
            "'ROLL_TESTED'",
            "'ROLL_EXPIRY'",
            "'CONVERT_FREE_SPREAD'",
            "'DELTA_HEDGE'",
            "'REJECTED'",
            "CHECK (order_intent IN ('OPENING', 'SCALE_IN', 'RISK_REDUCING', 'EMERGENCY_FLATTEN'))",
            "CHECK (outcome IN ('EXECUTED', 'BLOCKED_RMS', 'BLOCKED_POLICY', 'BLOCKED_GUARD'))",
            "CREATE INDEX IF NOT EXISTS idx_pos_adj_position_ts",
        ] {
            assert!(
                up_section.contains(required),
                "missing m0015 Position Manager DDL: {required}"
            );
        }

        let down_section = SRC.split("async fn down(").nth(1).unwrap_or("");
        let adj_pos = down_section
            .find("DROP TABLE IF EXISTS position_adjustment_events;")
            .unwrap_or(usize::MAX);
        let pos_pos = down_section
            .find("DROP TABLE IF EXISTS managed_positions;")
            .unwrap_or(usize::MAX);
        let spec_pos = down_section
            .find("DROP TABLE IF EXISTS position_mgmt_specs;")
            .unwrap_or(usize::MAX);
        assert!(adj_pos < pos_pos && pos_pos < spec_pos);
    }
}
