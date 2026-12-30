//! m0013: C09 deterministic kernel WAL/checkpoints and C19 fail-safe kill switch state (6 tables).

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
CREATE TABLE IF NOT EXISTS kernel_wal_segments (
    segment_id          UUID PRIMARY KEY,
    mode                TEXT NOT NULL CHECK (mode IN ('LIVE', 'PAPER')),
    shard_id            SMALLINT NOT NULL CHECK (shard_id >= 0 AND shard_id <= 99),
    trading_date        DATE NOT NULL,
    kernel_version      CHAR(64) NOT NULL,
    run_id              UUID NOT NULL,
    rng_seed            BIGINT NOT NULL,
    seq_start           BIGINT NOT NULL CHECK (seq_start >= 0),
    seq_end             BIGINT NOT NULL CHECK (seq_end >= seq_start),
    final_state_hash    CHAR(64) NOT NULL,
    local_wal_path      TEXT NOT NULL,
    parquet_archive_uri TEXT,
    sealed              BOOLEAN NOT NULL DEFAULT FALSE,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_kernel_wal_shard_date
    ON kernel_wal_segments (mode, shard_id, trading_date DESC);

CREATE TABLE IF NOT EXISTS kernel_checkpoints (
    checkpoint_id      UUID PRIMARY KEY,
    mode               TEXT NOT NULL CHECK (mode IN ('LIVE', 'PAPER')),
    shard_id           SMALLINT NOT NULL CHECK (shard_id >= 0 AND shard_id <= 99),
    kernel_version     CHAR(64) NOT NULL,
    seq_id             BIGINT NOT NULL CHECK (seq_id >= 0),
    clock_ns           BIGINT NOT NULL,
    full_state_hash    CHAR(64) NOT NULL,
    rolling_state_hash CHAR(64) NOT NULL,
    storage_path       TEXT NOT NULL,
    sha256_hex         CHAR(64) NOT NULL,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_kernel_cp_latest
    ON kernel_checkpoints (mode, shard_id, seq_id DESC);

CREATE TABLE IF NOT EXISTS kernel_reconciliation_runs (
    recon_id            UUID PRIMARY KEY,
    shard_id            SMALLINT NOT NULL,
    boot_ts_ns          BIGINT NOT NULL,
    recovered_seq_id    BIGINT NOT NULL,
    wal_truncated_bytes BIGINT NOT NULL DEFAULT 0 CHECK (wal_truncated_bytes >= 0),
    orphan_orders_cnt   INTEGER NOT NULL DEFAULT 0 CHECK (orphan_orders_cnt >= 0),
    ghost_orders_cnt    INTEGER NOT NULL DEFAULT 0 CHECK (ghost_orders_cnt >= 0),
    pos_mismatch_cnt    INTEGER NOT NULL DEFAULT 0 CHECK (pos_mismatch_cnt >= 0),
    outcome             TEXT NOT NULL CHECK (outcome IN ('READY', 'HALTED_MISMATCH', 'HALTED_KILLED')),
    diff_json           JSONB NOT NULL
);

CREATE TABLE IF NOT EXISTS kill_switch_state (
    scope_key       TEXT PRIMARY KEY,
    scope_type      TEXT NOT NULL CHECK (scope_type IN ('GLOBAL','BROKER','SEGMENT','STRATEGY')),
    target_id       TEXT NOT NULL,
    mode            SMALLINT NOT NULL CHECK (mode BETWEEN 0 AND 3),
    latch_epoch     BIGINT NOT NULL,
    tripped_by      TEXT,
    trigger_channel TEXT,
    reason          TEXT,
    updated_at_ns   BIGINT NOT NULL
);

INSERT INTO kill_switch_state (
    scope_key, scope_type, target_id, mode, latch_epoch, tripped_by, trigger_channel, reason, updated_at_ns
) VALUES (
    'global:all', 'GLOBAL', 'all', 1, 1, 'system_bootstrap', 'BOOTSTRAP', 'Initial fail-closed HALT_NEW_ENTRIES baseline until quorum clears', 0
) ON CONFLICT (scope_key) DO NOTHING;

CREATE TABLE IF NOT EXISTS kill_switch_events (
    event_id            UUID PRIMARY KEY,
    action              TEXT NOT NULL CHECK (action IN ('TRIP','ESCALATE','FLATTEN_PHASE','WATCHDOG_TRIP','REARM_PREFLIGHT','REARM_CONFIRM')),
    scope_key           TEXT NOT NULL,
    from_mode           SMALLINT NOT NULL,
    to_mode             SMALLINT NOT NULL,
    latch_epoch         BIGINT NOT NULL,
    actor               TEXT NOT NULL,
    trigger_channel     TEXT NOT NULL,
    reason              TEXT NOT NULL,
    recon_snapshot_hash BYTEA,
    totp_verified       BOOLEAN NOT NULL DEFAULT FALSE,
    details_json        JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS kill_rearm_challenges (
    challenge_id        UUID PRIMARY KEY,
    scope_key           TEXT NOT NULL,
    recon_snapshot_hash BYTEA NOT NULL CHECK (octet_length(recon_snapshot_hash) = 32),
    expires_at_ns       BIGINT NOT NULL,
    consumed            BOOLEAN NOT NULL DEFAULT FALSE,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now()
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
DROP TABLE IF EXISTS kill_rearm_challenges;
DROP TABLE IF EXISTS kill_switch_events;
DROP TABLE IF EXISTS kill_switch_state;
DROP TABLE IF EXISTS kernel_reconciliation_runs;
DROP TABLE IF EXISTS kernel_checkpoints;
DROP TABLE IF EXISTS kernel_wal_segments;
                "#,
            )
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    const MIGRATION_SRC: &str = include_str!("m0013_tf_c09_kernel_and_c19_kill_switch.rs");

    #[test]
    fn m0013_c09_kernel_tables() {
        for table in [
            "kernel_wal_segments",
            "kernel_checkpoints",
            "kernel_reconciliation_runs",
        ] {
            assert!(
                MIGRATION_SRC.contains(&format!("CREATE TABLE IF NOT EXISTS {table}")),
                "m0013 missing C09 table {table}"
            );
            assert!(
                MIGRATION_SRC.contains(&format!("DROP TABLE IF EXISTS {table}")),
                "m0013 down() missing drop for {table}"
            );
        }
        assert!(MIGRATION_SRC.contains("idx_kernel_wal_shard_date"));
        assert!(MIGRATION_SRC.contains("idx_kernel_cp_latest"));
        assert!(
            MIGRATION_SRC
                .contains("CHECK (outcome IN ('READY', 'HALTED_MISMATCH', 'HALTED_KILLED'))")
        );
    }

    #[test]
    fn m0013_c19_kill_seed() {
        for table in [
            "kill_switch_state",
            "kill_switch_events",
            "kill_rearm_challenges",
        ] {
            assert!(
                MIGRATION_SRC.contains(&format!("CREATE TABLE IF NOT EXISTS {table}")),
                "m0013 missing C19 table {table}"
            );
            assert!(
                MIGRATION_SRC.contains(&format!("DROP TABLE IF EXISTS {table}")),
                "m0013 down() missing drop for {table}"
            );
        }
        assert!(MIGRATION_SRC.contains("'global:all', 'GLOBAL', 'all', 1, 1"));
        assert!(MIGRATION_SRC.contains("ON CONFLICT (scope_key) DO NOTHING"));
        assert!(MIGRATION_SRC.contains("CHECK (octet_length(recon_snapshot_hash) = 32)"));
    }
}
