//! m0017: permutation search registry with monotonic global-N trigger and compute parity runs (5 tables).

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
CREATE TABLE IF NOT EXISTS registry_global_counters (
    universe_key               TEXT NOT NULL,
    dataset_family             TEXT NOT NULL,
    cumulative_unique_trials_n BIGINT NOT NULL DEFAULT 0 CHECK (cumulative_unique_trials_n >= 0),
    holdout_touches_count      BIGINT NOT NULL DEFAULT 0 CHECK (holdout_touches_count >= 0),
    updated_at                 TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (universe_key, dataset_family)
);

CREATE OR REPLACE FUNCTION fn_prevent_counter_decrement() RETURNS TRIGGER AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'Search registry anti-reset invariant: deleting registry_global_counters rows is forbidden'
            USING ERRCODE = 'check_violation';
    END IF;
    IF NEW.cumulative_unique_trials_n < OLD.cumulative_unique_trials_n THEN
        RAISE EXCEPTION 'Search registry anti-reset invariant: cumulative_unique_trials_n cannot decrease (% -> %)',
            OLD.cumulative_unique_trials_n, NEW.cumulative_unique_trials_n
            USING ERRCODE = 'check_violation';
    END IF;
    IF NEW.holdout_touches_count < OLD.holdout_touches_count THEN
        RAISE EXCEPTION 'Search registry anti-reset invariant: holdout_touches_count cannot decrease (% -> %)',
            OLD.holdout_touches_count, NEW.holdout_touches_count
            USING ERRCODE = 'check_violation';
    END IF;
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_trigger
        WHERE tgname = 'trg_prevent_counter_decrement'
          AND tgrelid = 'registry_global_counters'::regclass
    ) THEN
        CREATE TRIGGER trg_prevent_counter_decrement
            BEFORE UPDATE OR DELETE ON registry_global_counters
            FOR EACH ROW EXECUTE FUNCTION fn_prevent_counter_decrement();
    END IF;
END $$;

CREATE TABLE IF NOT EXISTS registry_holdout_touches (
    candidate_family_id   TEXT NOT NULL,
    dataset_snapshot_hash BYTEA NOT NULL CHECK (octet_length(dataset_snapshot_hash) = 32),
    touches_used          INTEGER NOT NULL DEFAULT 1 CHECK (touches_used >= 1),
    max_touches_allowed   INTEGER NOT NULL DEFAULT 1 CHECK (touches_used <= max_touches_allowed),
    last_touched_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (candidate_family_id, dataset_snapshot_hash)
);

CREATE TABLE IF NOT EXISTS registry_trials (
    trial_id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    fingerprint           BYTEA NOT NULL UNIQUE CHECK (octet_length(fingerprint) = 32),
    canonical_ast_hash    BYTEA NOT NULL CHECK (octet_length(canonical_ast_hash) = 32),
    ast_skeleton_hash     BYTEA NOT NULL CHECK (octet_length(ast_skeleton_hash) = 32),
    universe_key          TEXT NOT NULL,
    dataset_family        TEXT NOT NULL,
    dataset_snapshot_hash BYTEA NOT NULL CHECK (octet_length(dataset_snapshot_hash) = 32),
    rules_snapshot_hash   BYTEA NOT NULL CHECK (octet_length(rules_snapshot_hash) = 32),
    kernel_version        TEXT NOT NULL,
    underlying            TEXT NOT NULL,
    timeframe_sec         INTEGER NOT NULL CHECK (timeframe_sec > 0),
    strategy_family       TEXT NOT NULL,
    feature_set_id        TEXT NOT NULL,
    ml_model_family       TEXT NOT NULL,
    regime_profile_id     TEXT NOT NULL,
    pos_mgmt_family       TEXT NOT NULL,
    verdict               TEXT NOT NULL CHECK (verdict IN ('IN_FLIGHT','PASSED','FAILED','RETIRED_WITH_REASON')),
    fail_reason           TEXT CHECK (fail_reason IS NULL OR fail_reason IN (
        'NEGATIVE_ALPHA','KILLED_BY_SLIPPAGE_FEES','FAILED_CPCV',
        'FAILED_DSR_OR_PBO','FRAGILE_PARAM_CLIFF','EXCESS_DRAWDOWN',
        'LOW_TRADE_COUNT','SYNTHETIC_SHOCK_FAIL','RETIRED_WITH_REASON'
    )),
    counted_in_global_n   BOOLEAN NOT NULL DEFAULT false,
    is_stale              BOOLEAN NOT NULL DEFAULT false,
    governance_reason_code       TEXT,
    zombie_cooldown_until DATE,
    lease_owner           TEXT,
    lease_expires_at      TIMESTAMPTZ,
    attempt_count         INTEGER NOT NULL DEFAULT 1 CHECK (attempt_count >= 1),
    dsr_score             REAL,
    oos_sharpe            REAL,
    max_dd_bps            INTEGER,
    trade_count           INTEGER,
    params_json           JSONB NOT NULL,
    metrics_json          JSONB NOT NULL DEFAULT '{}',
    return_sketch         BYTEA,
    created_at            TIMESTAMPTZ NOT NULL DEFAULT now(),
    finalized_at          TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_registry_trials_ast_verdict
    ON registry_trials (canonical_ast_hash, verdict);

CREATE INDEX IF NOT EXISTS idx_registry_trials_coverage
    ON registry_trials (
        underlying, timeframe_sec, strategy_family, feature_set_id, ml_model_family, regime_profile_id, pos_mgmt_family
    ) WHERE is_stale = false;

CREATE INDEX IF NOT EXISTS idx_registry_trials_stale_lease
    ON registry_trials (lease_expires_at) WHERE verdict = 'IN_FLIGHT';

CREATE TABLE IF NOT EXISTS registry_memo_cache (
    memo_key              BYTEA PRIMARY KEY CHECK (octet_length(memo_key) = 32),
    dataset_snapshot_hash BYTEA NOT NULL CHECK (octet_length(dataset_snapshot_hash) = 32),
    layer_kind            TEXT NOT NULL CHECK (layer_kind IN ('RESAMPLED_BARS','FEATURE_TENSOR','BASE_SIGNAL_STREAM','REGIME_TRAJECTORY')),
    layer_spec_hash       BYTEA NOT NULL CHECK (octet_length(layer_spec_hash) = 32),
    rules_snapshot_hash   BYTEA NOT NULL CHECK (octet_length(rules_snapshot_hash) = 32),
    host_id               TEXT NOT NULL DEFAULT 'local',
    parquet_path          TEXT NOT NULL,
    blake3_file_checksum  BYTEA NOT NULL CHECK (octet_length(blake3_file_checksum) = 32),
    byte_size             BIGINT NOT NULL CHECK (byte_size > 0),
    last_accessed_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    evicted_at            TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_registry_memo_lru
    ON registry_memo_cache (last_accessed_at ASC) WHERE evicted_at IS NULL;

CREATE TABLE IF NOT EXISTS compute_parity_runs (
    run_id                UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    recorded_at           TIMESTAMPTZ NOT NULL DEFAULT now(),
    service_name          TEXT NOT NULL,
    chip_id               TEXT NOT NULL,
    backend_active        TEXT NOT NULL CHECK (backend_active IN ('METAL','CPU_SIMD')),
    black76_max_rel_err   DOUBLE PRECISION NOT NULL,
    indicator_max_rel_err DOUBLE PRECISION NOT NULL,
    bootstrap_ks_pvalue   DOUBLE PRECISION NOT NULL,
    amx_cov_max_abs_err   DOUBLE PRECISION NOT NULL,
    infer_max_abs_err     DOUBLE PRECISION NOT NULL,
    passed                BOOLEAN NOT NULL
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
DROP TRIGGER IF EXISTS trg_prevent_counter_decrement ON registry_global_counters;
DROP FUNCTION IF EXISTS fn_prevent_counter_decrement();
DROP TABLE IF EXISTS compute_parity_runs;
DROP TABLE IF EXISTS registry_memo_cache;
DROP TABLE IF EXISTS registry_trials;
DROP TABLE IF EXISTS registry_holdout_touches;
DROP TABLE IF EXISTS registry_global_counters;
                "#,
            )
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    const SRC: &str = include_str!("m0017_tf_registry_and_compute.rs");

    #[test]
    fn m0017_compute_parity_runs() {
        let up_section = SRC.split("async fn down(").next().unwrap_or("");
        assert!(up_section.contains("CREATE TABLE IF NOT EXISTS compute_parity_runs"));
        assert!(up_section.contains("CHECK (backend_active IN ('METAL','CPU_SIMD'))"));
        assert!(up_section.contains("black76_max_rel_err"));
        assert!(up_section.contains("indicator_max_rel_err"));
        assert!(up_section.contains("bootstrap_ks_pvalue"));
        assert!(up_section.contains("amx_cov_max_abs_err"));
        assert!(up_section.contains("infer_max_abs_err"));
        let down_section = SRC.split("async fn down(").nth(1).unwrap_or("");
        assert!(down_section.contains("DROP TABLE IF EXISTS compute_parity_runs;"));
    }

    #[test]
    fn m0017_anti_reset_trigger() {
        let up_section = SRC.split("async fn down(").next().unwrap_or("");
        for required in [
            "CREATE TABLE IF NOT EXISTS registry_global_counters",
            "CREATE OR REPLACE FUNCTION fn_prevent_counter_decrement()",
            "CREATE TRIGGER trg_prevent_counter_decrement",
            "USING ERRCODE = 'check_violation'",
            "CREATE TABLE IF NOT EXISTS registry_holdout_touches",
            "CHECK (touches_used <= max_touches_allowed)",
            "CREATE TABLE IF NOT EXISTS registry_trials",
            "idx_registry_trials_coverage",
            "idx_registry_trials_stale_lease",
            "idx_registry_trials_ast_verdict",
            "CREATE TABLE IF NOT EXISTS registry_memo_cache",
            "idx_registry_memo_lru",
        ] {
            assert!(
                up_section.contains(required),
                "missing m0017 DDL: {required}"
            );
        }
        let down_section = SRC.split("async fn down(").nth(1).unwrap_or("");
        let trig_pos = down_section
            .find("DROP TRIGGER IF EXISTS trg_prevent_counter_decrement")
            .unwrap_or(usize::MAX);
        let fn_pos = down_section
            .find("DROP FUNCTION IF EXISTS fn_prevent_counter_decrement()")
            .unwrap_or(usize::MAX);
        let tbl_pos = down_section
            .find("DROP TABLE IF EXISTS registry_global_counters;")
            .unwrap_or(usize::MAX);
        assert!(trig_pos < fn_pos && fn_pos < tbl_pos);
    }
}
