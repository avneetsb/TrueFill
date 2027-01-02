//! m0012: Indian RMS/SPAN profiles & snapshots and user constraints & anti-tilt audit (7 tables).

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
CREATE TABLE IF NOT EXISTS rms_span_files (
    span_file_id   UUID PRIMARY KEY,
    exchange       TEXT NOT NULL CHECK (exchange IN ('NSE', 'BSE', 'MCX')),
    effective_date DATE NOT NULL,
    session_slot   TEXT NOT NULL CHECK (session_slot IN ('BEGIN_DAY', 'INTRA_1', 'INTRA_2', 'INTRA_3', 'INTRA_4', 'INTRA_5', 'EOD')),
    storage_uri    TEXT NOT NULL,
    sha256_hex     CHAR(64) NOT NULL,
    contract_count INTEGER NOT NULL CHECK (contract_count > 0),
    ingested_at    TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (exchange, effective_date, session_slot)
);

CREATE TABLE IF NOT EXISTS rms_limit_profiles (
    profile_id               UUID PRIMARY KEY,
    level                    TEXT NOT NULL CHECK (level IN ('GLOBAL', 'BROKER_ACCOUNT', 'STRATEGY', 'UNDERLYING', 'ORDER')),
    target_key               TEXT NOT NULL,
    direction_policy         TEXT NOT NULL CHECK (direction_policy IN ('LONG_ONLY', 'HEDGED_SPREAD_ONLY', 'NAKED_SHORT_ALLOWED', 'LONG_SHORT_PAIR')),
    max_margin_paise         BIGINT NOT NULL CHECK (max_margin_paise >= 0),
    max_daily_loss_paise     BIGINT NOT NULL CHECK (max_daily_loss_paise >= 0),
    max_tail_loss_paise      BIGINT NOT NULL CHECK (max_tail_loss_paise >= 0),
    max_abs_delta_paise      BIGINT NOT NULL CHECK (max_abs_delta_paise >= 0),
    max_abs_vega_paise       BIGINT NOT NULL CHECK (max_abs_vega_paise >= 0),
    max_order_notional_paise BIGINT NOT NULL CHECK (max_order_notional_paise > 0),
    updated_at               TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (level, target_key)
);

CREATE TABLE IF NOT EXISTS rms_broker_margin_snapshots (
    snapshot_id          BIGSERIAL PRIMARY KEY,
    broker_account_id    SMALLINT NOT NULL,
    ts_ns                BIGINT NOT NULL,
    local_span_paise     BIGINT NOT NULL CHECK (local_span_paise >= 0),
    local_exposure_paise BIGINT NOT NULL CHECK (local_exposure_paise >= 0),
    local_delivery_paise BIGINT NOT NULL CHECK (local_delivery_paise >= 0),
    broker_used_paise    BIGINT NOT NULL CHECK (broker_used_paise >= 0),
    cash_available_paise BIGINT NOT NULL,
    pledged_collat_paise BIGINT NOT NULL CHECK (pledged_collat_paise >= 0),
    cash_shortfall_paise BIGINT NOT NULL CHECK (cash_shortfall_paise >= 0),
    drift_bps            INTEGER NOT NULL CHECK (drift_bps >= 0),
    anomaly_discarded    BOOLEAN NOT NULL DEFAULT FALSE
);

CREATE INDEX IF NOT EXISTS idx_rms_margin_acct_ts
    ON rms_broker_margin_snapshots (broker_account_id, ts_ns DESC);

CREATE TABLE IF NOT EXISTS rms_risk_events (
    event_id          UUID PRIMARY KEY,
    mode              TEXT NOT NULL CHECK (mode IN ('LIVE', 'PAPER')),
    broker_account_id SMALLINT NOT NULL,
    strategy_id       INTEGER,
    instrument_key    BIGINT,
    severity          TEXT NOT NULL CHECK (severity IN ('INFO', 'WARN', 'BLOCK', 'FLATTEN')),
    code              TEXT NOT NULL,
    detail_json       JSONB NOT NULL,
    ts_ns             BIGINT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_rms_risk_events_ts
    ON rms_risk_events (ts_ns DESC);

CREATE TABLE IF NOT EXISTS user_policies (
    version           BIGINT PRIMARY KEY,
    schema_version    SMALLINT NOT NULL CHECK (schema_version = 1),
    status            TEXT NOT NULL CHECK (status IN ('ACTIVE','SUPERSEDED','SCHEDULED_NEXT_SESSION','DRAFT')),
    anti_tilt_enabled BOOLEAN NOT NULL,
    policy_json       JSONB NOT NULL,
    policy_hash       BYTEA NOT NULL CHECK (octet_length(policy_hash) = 32),
    effective_from_ns BIGINT NOT NULL,
    created_by        TEXT NOT NULL,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE UNIQUE INDEX IF NOT EXISTS uq_user_policies_single_active
    ON user_policies ((1)) WHERE status = 'ACTIVE';

CREATE TABLE IF NOT EXISTS policy_change_log (
    change_id          UUID PRIMARY KEY,
    from_version       BIGINT REFERENCES user_policies(version),
    to_version         BIGINT NOT NULL REFERENCES user_policies(version),
    is_loosening       BOOLEAN NOT NULL,
    violations_json    JSONB NOT NULL DEFAULT '[]'::jsonb,
    diff_json          JSONB NOT NULL,
    dry_run_report_id  UUID,
    reason             TEXT NOT NULL CHECK (length(trim(reason)) >= 8),
    market_open_at_req BOOLEAN NOT NULL,
    outcome            TEXT NOT NULL CHECK (outcome IN ('APPLIED_IMMEDIATE','SCHEDULED','REJECTED_ANTI_TILT')),
    approved_by        TEXT NOT NULL,
    totp_verified      BOOLEAN NOT NULL,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS policy_runtime_state (
    trading_date        DATE NOT NULL,
    scope_type          TEXT NOT NULL CHECK (scope_type IN ('GLOBAL','BROKER','STRATEGY')),
    scope_id            TEXT NOT NULL,
    realized_loss_paise BIGINT NOT NULL DEFAULT 0,
    mtm_loss_paise      BIGINT NOT NULL DEFAULT 0,
    weekly_loss_paise   BIGINT NOT NULL DEFAULT 0,
    monthly_loss_paise  BIGINT NOT NULL DEFAULT 0,
    peak_equity_paise   BIGINT NOT NULL DEFAULT 0,
    entries_today       INTEGER NOT NULL DEFAULT 0,
    total_orders_today  INTEGER NOT NULL DEFAULT 0,
    consec_losses       SMALLINT NOT NULL DEFAULT 0,
    cooloff_triggers    SMALLINT NOT NULL DEFAULT 0,
    cooloff_until_ns    BIGINT NOT NULL DEFAULT 0,
    locked_until_eod    BOOLEAN NOT NULL DEFAULT FALSE,
    last_wal_seq_id     BIGINT NOT NULL,
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (trading_date, scope_type, scope_id)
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
DROP TABLE IF EXISTS policy_runtime_state;
DROP TABLE IF EXISTS policy_change_log;
DROP TABLE IF EXISTS user_policies;
DROP TABLE IF EXISTS rms_risk_events;
DROP TABLE IF EXISTS rms_broker_margin_snapshots;
DROP TABLE IF EXISTS rms_limit_profiles;
DROP TABLE IF EXISTS rms_span_files;
                "#,
            )
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn m0012_rms_tables() {
        let sql = include_str!("m0012_tf_rms_and_policy_constraints.rs");
        for required in [
            "rms_span_files",
            "rms_limit_profiles",
            "rms_broker_margin_snapshots",
            "rms_risk_events",
            "idx_rms_margin_acct_ts",
            "idx_rms_risk_events_ts",
            "anomaly_discarded",
        ] {
            assert!(sql.contains(required), "m0012 missing RMS {required}");
        }
    }

    #[test]
    fn m0012_policy_single_active_unique() {
        let sql = include_str!("m0012_tf_rms_and_policy_constraints.rs");
        for required in [
            "user_policies",
            "policy_change_log",
            "policy_runtime_state",
            "uq_user_policies_single_active",
            "octet_length(policy_hash) = 32",
            "length(trim(reason)) >= 8",
        ] {
            assert!(
                sql.contains(required),
                "m0012 missing policy engine {required}"
            );
        }
    }
}
