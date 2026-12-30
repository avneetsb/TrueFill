//! m0009: C13 Medallion lakehouse partitions, Merkle snapshots, DQ issues, and restore drills (5 tables).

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
CREATE TABLE IF NOT EXISTS lakehouse_partitions (
    partition_id        UUID PRIMARY KEY,
    layer               TEXT NOT NULL CHECK (layer IN ('BRONZE','SILVER','GOLD')),
    dataset_name        TEXT NOT NULL CHECK (dataset_name IN (
        'broker_ws','broker_rest','exchange_files','ticks_l5','bars_time_1s','bars_time_1m',
        'bars_time_5m','bars_time_15m','bars_time_1h','bars_vol_50k','bars_trade_tick_1000',
        'bars_range_50','exchange_ref','option_chains','features','regime_vectors','rl_trajectories'
    )),
    exchange            TEXT NOT NULL CHECK (exchange IN ('NSE','BSE','MCX','ALL')),
    underlying          TEXT NOT NULL,
    trading_date        DATE NOT NULL,
    segment             TEXT NOT NULL CHECK (segment IN ('EQ','FNO','COM','AGRI','ALL')),
    relative_path       TEXT NOT NULL UNIQUE,
    state               TEXT NOT NULL CHECK (state IN ('STREAMING','COMPACTING','SEALED','PRUNED_LOCAL')),
    row_count           BIGINT NOT NULL CHECK (row_count >= 0),
    byte_size           BIGINT NOT NULL CHECK (byte_size >= 0),
    min_ts_ns           BIGINT NOT NULL,
    max_ts_ns           BIGINT NOT NULL,
    real_tick_pct       REAL NOT NULL CHECK (real_tick_pct BETWEEN 0.0 AND 100.0),
    synth_tick_pct      REAL NOT NULL CHECK (synth_tick_pct BETWEEN 0.0 AND 100.0),
    file_blake3_hex     CHAR(64) NOT NULL,
    file_sha256_hex     CHAR(64) NOT NULL,
    offsite_verified_at TIMESTAMPTZ,
    sealed_at           TIMESTAMPTZ,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (min_ts_ns <= max_ts_ns)
);

CREATE INDEX IF NOT EXISTS idx_lh_part_lookup
    ON lakehouse_partitions (layer, dataset_name, exchange, underlying, trading_date);
CREATE INDEX IF NOT EXISTS idx_lh_part_backup
    ON lakehouse_partitions (state, offsite_verified_at) WHERE state = 'SEALED';

CREATE TABLE IF NOT EXISTS lakehouse_snapshots (
    dataset_snapshot_hash     BYTEA PRIMARY KEY CHECK (octet_length(dataset_snapshot_hash) = 32),
    dataset_snapshot_hash_hex CHAR(64) NOT NULL UNIQUE,
    rules_snapshot_hash       BYTEA NOT NULL CHECK (octet_length(rules_snapshot_hash) = 32),
    rules_snapshot_hash_hex   CHAR(64) NOT NULL,
    merkle_root               BYTEA NOT NULL CHECK (octet_length(merkle_root) = 32),
    scope_json                JSONB NOT NULL,
    partition_count           INTEGER NOT NULL CHECK (partition_count >= 1),
    total_rows                BIGINT NOT NULL CHECK (total_rows >= 0),
    coverage_pct              REAL NOT NULL CHECK (coverage_pct BETWEEN 0.0 AND 100.0),
    pit_leak_count            BIGINT NOT NULL DEFAULT 0 CHECK (pit_leak_count = 0),
    sla_certified             BOOLEAN NOT NULL DEFAULT FALSE,
    created_at                TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS lakehouse_snapshot_files (
    dataset_snapshot_hash BYTEA NOT NULL REFERENCES lakehouse_snapshots(dataset_snapshot_hash) ON DELETE CASCADE,
    partition_id          UUID NOT NULL REFERENCES lakehouse_partitions(partition_id),
    leaf_order            INTEGER NOT NULL CHECK (leaf_order >= 0),
    leaf_blake3_hex       CHAR(64) NOT NULL,
    PRIMARY KEY (dataset_snapshot_hash, leaf_order)
);

CREATE TABLE IF NOT EXISTS data_quality_issues (
    issue_id        BIGSERIAL PRIMARY KEY,
    detected_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    trading_date    DATE NOT NULL,
    instrument_key  BIGINT,
    rule_code       TEXT NOT NULL CHECK (rule_code IN ('DQ-01','DQ-02','DQ-03','DQ-04','DQ-05','DQ-06','DQ-07','PIT_LEAK','SCHEMA_DRIFT')),
    severity        TEXT NOT NULL CHECK (severity IN ('P0','P1','P2')),
    details_json    JSONB NOT NULL,
    backfill_job_id UUID,
    status          TEXT NOT NULL DEFAULT 'OPEN' CHECK (status IN ('OPEN','BACKFILLING','RESOLVED','WAIVED'))
);

CREATE INDEX IF NOT EXISTS idx_dq_date_status
    ON data_quality_issues (trading_date, status, rule_code);

CREATE TABLE IF NOT EXISTS offsite_restore_drills (
    drill_id            BIGSERIAL PRIMARY KEY,
    executed_at         TIMESTAMPTZ NOT NULL DEFAULT now(),
    partition_id        UUID NOT NULL REFERENCES lakehouse_partitions(partition_id),
    expected_blake3_hex CHAR(64) NOT NULL,
    actual_blake3_hex   CHAR(64) NOT NULL,
    row_count_matched   BOOLEAN NOT NULL,
    passed              BOOLEAN NOT NULL,
    duration_ms         INTEGER NOT NULL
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
DROP TABLE IF EXISTS offsite_restore_drills;
DROP TABLE IF EXISTS data_quality_issues;
DROP TABLE IF EXISTS lakehouse_snapshot_files;
DROP TABLE IF EXISTS lakehouse_snapshots;
DROP TABLE IF EXISTS lakehouse_partitions;
                "#,
            )
            .await?;
        Ok(())
    }
}
