//! m0014: strategy discovery catalog/gauntlet/IC and strategy-conditioned ML models/drift (6 tables).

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
CREATE TABLE IF NOT EXISTS strategy_catalog (
    strategy_id        UUID PRIMARY KEY,
    canonical_ast_hash BYTEA NOT NULL UNIQUE CHECK (octet_length(canonical_ast_hash) = 32),
    ir_version         SMALLINT NOT NULL,
    origin             TEXT NOT NULL CHECK (origin IN ('EVOLUTION', 'LLM', 'MANUAL')),
    payoff_template    TEXT NOT NULL,
    ast_node_count     SMALLINT NOT NULL CHECK (ast_node_count BETWEEN 1 AND 40),
    ir_json            JSONB NOT NULL,
    registry_trial_id       UUID NOT NULL,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS gauntlet_reports (
    report_id                  UUID PRIMARY KEY,
    strategy_id                UUID NOT NULL REFERENCES strategy_catalog(strategy_id),
    dataset_snapshot_hash      BYTEA NOT NULL CHECK (octet_length(dataset_snapshot_hash) = 32),
    cumulative_unique_trials_n BIGINT NOT NULL CHECK (cumulative_unique_trials_n >= 1),
    oos_trade_count            INTEGER NOT NULL,
    cpcv_median_sharpe         DOUBLE PRECISION NOT NULL,
    cpcv_positive_paths        SMALLINT NOT NULL,
    wfo_efficiency             DOUBLE PRECISION NOT NULL,
    dsr                        DOUBLE PRECISION NOT NULL,
    pbo                        DOUBLE PRECISION NOT NULL,
    plateau_retention          DOUBLE PRECISION NOT NULL,
    stress_2x_sharpe           DOUBLE PRECISION NOT NULL,
    real_only_sharpe           DOUBLE PRECISION NOT NULL,
    synth_shock_max_dd         DOUBLE PRECISION NOT NULL,
    holdout_sharpe             DOUBLE PRECISION,
    capital_spec_json          JSONB,
    verdict                    TEXT NOT NULL CHECK (verdict IN ('PASS', 'FAIL')),
    fail_reason                TEXT CHECK (fail_reason IS NULL OR fail_reason IN (
        'NEGATIVE_ALPHA', 'KILLED_BY_SLIPPAGE_FEES', 'FAILED_CPCV',
        'FAILED_DSR_OR_PBO', 'FRAGILE_PARAM_CLIFF', 'EXCESS_DRAWDOWN',
        'LOW_TRADE_COUNT', 'SYNTHETIC_SHOCK_FAIL', 'RETIRED_WITH_REASON'
    )),
    fail_detail                TEXT,
    evaluated_at               TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_gauntlet_verdict_dsr
    ON gauntlet_reports (verdict, dsr DESC);

CREATE TABLE IF NOT EXISTS feature_ic_stats (
    feature_id            TEXT NOT NULL,
    segment               TEXT NOT NULL,
    regime_key            TEXT NOT NULL,
    horizon_sec           INTEGER NOT NULL,
    dataset_snapshot_hash BYTEA NOT NULL,
    spearman_ic           DOUBLE PRECISION NOT NULL,
    t_stat                DOUBLE PRECISION NOT NULL,
    sign_stability        DOUBLE PRECISION NOT NULL,
    computed_at           TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (feature_id, segment, regime_key, horizon_sec, dataset_snapshot_hash)
);

CREATE TABLE IF NOT EXISTS ml_models (
    ml_model_hash         BYTEA PRIMARY KEY CHECK (octet_length(ml_model_hash) = 32),
    strategy_id           UUID NOT NULL REFERENCES strategy_catalog(strategy_id),
    model_family          TEXT NOT NULL CHECK (model_family IN ('META_GBDT', 'QUANTILE_MAE_MFE', 'EXEC_TIMING', 'SURVIVAL_CQL')),
    role                  TEXT NOT NULL CHECK (role IN ('TRAINING', 'CHALLENGER', 'CHAMPION', 'FALLBACK_DEGRADED', 'RETIRED')),
    feature_schema_hash   BYTEA NOT NULL CHECK (octet_length(feature_schema_hash) = 32),
    dataset_snapshot_hash BYTEA NOT NULL CHECK (octet_length(dataset_snapshot_hash) = 32),
    val_brier_baseline    DOUBLE PRECISION NOT NULL,
    val_pr_auc            DOUBLE PRECISION NOT NULL,
    oos_sharpe_lift       DOUBLE PRECISION NOT NULL,
    calibration_spec      JSONB NOT NULL,
    artifact_uri          TEXT NOT NULL,
    created_at            TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_one_champion_per_strat_family
    ON ml_models (strategy_id, model_family) WHERE role = 'CHAMPION';

CREATE TABLE IF NOT EXISTS ml_drift_metrics (
    ts            TIMESTAMPTZ NOT NULL,
    ml_model_hash BYTEA NOT NULL REFERENCES ml_models(ml_model_hash),
    window_signals INTEGER NOT NULL,
    psi           DOUBLE PRECISION NOT NULL,
    brier_live    DOUBLE PRECISION NOT NULL,
    brier_delta   DOUBLE PRECISION NOT NULL,
    health_state  TEXT NOT NULL CHECK (health_state IN ('HEALTHY', 'WARN_PSI', 'FALLBACK_DEGRADED')),
    PRIMARY KEY (ts, ml_model_hash)
);

CREATE TABLE IF NOT EXISTS ml_shadow_comparisons (
    comparison_id        UUID PRIMARY KEY,
    strategy_id          UUID NOT NULL,
    champion_hash        BYTEA NOT NULL REFERENCES ml_models(ml_model_hash),
    challenger_hash      BYTEA NOT NULL REFERENCES ml_models(ml_model_hash),
    shadow_days          INTEGER NOT NULL,
    shadow_trades        INTEGER NOT NULL,
    champion_net_paise   BIGINT NOT NULL,
    challenger_net_paise BIGINT NOT NULL,
    p_value_diff         DOUBLE PRECISION NOT NULL,
    updated_at           TIMESTAMPTZ NOT NULL DEFAULT now()
);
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
DROP TABLE IF EXISTS ml_shadow_comparisons;
DROP TABLE IF EXISTS ml_drift_metrics;
DROP TABLE IF EXISTS ml_models;
DROP TABLE IF EXISTS feature_ic_stats;
DROP TABLE IF EXISTS gauntlet_reports;
DROP TABLE IF EXISTS strategy_catalog;
                "#,
            )
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    const SRC: &str = include_str!("m0014_tf_discovery_strategy_and_ml.rs");

    #[test]
    fn m0014_discovery_tables() {
        let up_section = SRC.split("async fn down(").next().unwrap_or("");
        for required in [
            "CREATE TABLE IF NOT EXISTS strategy_catalog",
            "CHECK (octet_length(canonical_ast_hash) = 32)",
            "CHECK (origin IN ('EVOLUTION', 'LLM', 'MANUAL'))",
            "CHECK (ast_node_count BETWEEN 1 AND 40)",
            "CREATE TABLE IF NOT EXISTS gauntlet_reports",
            "REFERENCES strategy_catalog(strategy_id)",
            "CHECK (cumulative_unique_trials_n >= 1)",
            "CHECK (verdict IN ('PASS', 'FAIL'))",
            "'NEGATIVE_ALPHA'",
            "'KILLED_BY_SLIPPAGE_FEES'",
            "'FAILED_CPCV'",
            "'FAILED_DSR_OR_PBO'",
            "'FRAGILE_PARAM_CLIFF'",
            "'EXCESS_DRAWDOWN'",
            "'LOW_TRADE_COUNT'",
            "'SYNTHETIC_SHOCK_FAIL'",
            "'RETIRED_WITH_REASON'",
            "CREATE INDEX IF NOT EXISTS idx_gauntlet_verdict_dsr",
            "CREATE TABLE IF NOT EXISTS feature_ic_stats",
            "PRIMARY KEY (feature_id, segment, regime_key, horizon_sec, dataset_snapshot_hash)",
        ] {
            assert!(
                up_section.contains(required),
                "missing m0014 Strategy Discovery DDL: {required}"
            );
        }

        let down_section = SRC.split("async fn down(").nth(1).unwrap_or("");
        let ic_pos = down_section
            .find("DROP TABLE IF EXISTS feature_ic_stats;")
            .unwrap_or(usize::MAX);
        let gr_pos = down_section
            .find("DROP TABLE IF EXISTS gauntlet_reports;")
            .unwrap_or(usize::MAX);
        let sc_pos = down_section
            .find("DROP TABLE IF EXISTS strategy_catalog;")
            .unwrap_or(usize::MAX);
        assert!(ic_pos < sc_pos && gr_pos < sc_pos);
    }
}
