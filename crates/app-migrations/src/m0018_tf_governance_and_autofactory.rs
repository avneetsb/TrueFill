//! m0018: lifecycle/promotion certificates (283B Ed25519) and autonomous alpha loop tables (9 tables).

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
CREATE TABLE IF NOT EXISTS strategy_broker_deployments (
    strategy_id               UUID NOT NULL,
    broker_id                 SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3, 255)),
    broker_account_id         TEXT NOT NULL,
    stage                     TEXT NOT NULL CHECK (stage IN (
        'PAPER_SHADOW','PENDING_GATE','MICRO_LIVE','SCALED_LIVE',
        'FULL_LIVE','PROBATION','DRAIN_ONLY','DEMOTED_TO_SHADOW','RETIRED'
    )),
    prior_stage               TEXT,
    active_cert_id            UUID,
    dynamic_capital_cap_paise BIGINT NOT NULL DEFAULT 0,
    wind_down_started_at_ns   BIGINT,
    wind_down_deadline_secs   INTEGER NOT NULL DEFAULT 3600,
    cusum_state_json          JSONB NOT NULL DEFAULT '{}'::jsonb,
    migration_peer_account    TEXT,
    updated_at                TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (strategy_id, broker_account_id)
);

CREATE TABLE IF NOT EXISTS promotion_dossiers (
    dossier_id                 UUID PRIMARY KEY,
    strategy_id                UUID NOT NULL,
    broker_account_id          TEXT NOT NULL,
    from_stage                 TEXT NOT NULL,
    target_stage               TEXT NOT NULL,
    machine_checks_passed      BOOLEAN NOT NULL,
    checks_breakdown_json      JSONB NOT NULL,
    artifact_hashes_json       JSONB NOT NULL,
    strategy_capital_spec_json JSONB NOT NULL,
    status                     TEXT NOT NULL CHECK (status IN ('OPEN','APPROVED','REJECTED','EXPIRED')),
    rejection_reason_code      TEXT,
    operator_notes             TEXT,
    created_at                 TIMESTAMPTZ NOT NULL DEFAULT now(),
    decided_at                 TIMESTAMPTZ
);

CREATE TABLE IF NOT EXISTS promotion_certificates (
    cert_id                    UUID PRIMARY KEY,
    dossier_id                 UUID NOT NULL REFERENCES promotion_dossiers(dossier_id),
    strategy_id                UUID NOT NULL,
    broker_id                  SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3, 255)),
    broker_account_id          TEXT NOT NULL,
    stage                      TEXT NOT NULL,
    strategy_capital_spec_json JSONB NOT NULL,
    canonical_payload          BYTEA NOT NULL CHECK (octet_length(canonical_payload) = 283),
    ed25519_sig                BYTEA NOT NULL CHECK (octet_length(ed25519_sig) = 64),
    key_version                INTEGER NOT NULL,
    issued_at_ns               BIGINT NOT NULL,
    expires_at_ns              BIGINT NOT NULL,
    created_at                 TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS cert_revocations (
    cert_id       UUID PRIMARY KEY REFERENCES promotion_certificates(cert_id),
    revoked_at_ns BIGINT NOT NULL,
    actor         TEXT NOT NULL,
    reason        TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS retirement_postmortems (
    postmortem_id           UUID PRIMARY KEY,
    strategy_id             UUID NOT NULL,
    canonical_ast_hash      BYTEA NOT NULL CHECK (octet_length(canonical_ast_hash) = 32),
    broker_account_id       TEXT NOT NULL,
    reason_code             TEXT NOT NULL CHECK (reason_code IN (
        'ALPHA_DECAY','SLIPPAGE_CROWDING','REGULATORY_CHANGE',
        'DRAWDOWN_BREACH','BROKER_INCOMPATIBILITY','OPERATOR_MANUAL'
    )),
    lifetime_pnl_paise      BIGINT NOT NULL,
    lifetime_trades         INTEGER NOT NULL,
    realized_sharpe_bps     INTEGER NOT NULL,
    max_dd_bps              INTEGER NOT NULL,
    registry_cooldown_until_date DATE NOT NULL,
    notes                   TEXT NOT NULL,
    sealed_at               TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS autofactory_config (
    singleton_id             SMALLINT PRIMARY KEY DEFAULT 1 CHECK (singleton_id = 1),
    autonomy_enabled         BOOLEAN NOT NULL DEFAULT false,
    max_trials_per_night     INTEGER NOT NULL DEFAULT 5000 CHECK (max_trials_per_night BETWEEN 100 AND 100000),
    max_gpu_hours            REAL NOT NULL DEFAULT 6.0 CHECK (max_gpu_hours BETWEEN 0.5 AND 18.0),
    max_llm_usd_per_day      DOUBLE PRECISION NOT NULL DEFAULT 0.0 CHECK (max_llm_usd_per_day BETWEEN 0.0 AND 50.0),
    preempt_before_open_ist  TEXT NOT NULL DEFAULT '08:40',
    max_shadow_slots         SMALLINT NOT NULL DEFAULT 10 CHECK (max_shadow_slots BETWEEN 2 AND 50),
    min_shadow_days          SMALLINT NOT NULL DEFAULT 10 CHECK (min_shadow_days BETWEEN 5 AND 90),
    min_shadow_trades        SMALLINT NOT NULL DEFAULT 30 CHECK (min_shadow_trades BETWEEN 10 AND 500),
    ablation_min_sharpe_lift REAL NOT NULL DEFAULT 0.10 CHECK (ablation_min_sharpe_lift BETWEEN 0.05 AND 0.50),
    updated_at               TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_by               TEXT NOT NULL
);

INSERT INTO autofactory_config (singleton_id, updated_by)
VALUES (1, 'system_bootstrap')
ON CONFLICT (singleton_id) DO NOTHING;

CREATE TABLE IF NOT EXISTS autofactory_campaigns (
    campaign_id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    date_ist               DATE NOT NULL,
    state                  TEXT NOT NULL CHECK (state IN (
        'IDLE','DIAGNOSING','RUNNING_CAMPAIGN','PAUSED_MARKET_HOURS',
        'PAUSED_OPERATOR','BUDGET_REACHED','ABORTED_DATA_SLA','COMPLETED'
    )),
    current_stage          SMALLINT NOT NULL CHECK (current_stage BETWEEN 1 AND 7),
    dataset_snapshot_hash  BYTEA NOT NULL CHECK (octet_length(dataset_snapshot_hash) = 32),
    objectives_json        JSONB NOT NULL,
    objective_weights_json JSONB NOT NULL DEFAULT '{}',
    budget_json            JSONB NOT NULL,
    spent_json             JSONB NOT NULL DEFAULT '{}',
    checkpoint_cursor_json JSONB NOT NULL DEFAULT '{}',
    started_at             TIMESTAMPTZ NOT NULL DEFAULT now(),
    ended_at               TIMESTAMPTZ
);

CREATE TABLE IF NOT EXISTS autofactory_funnel_events (
    event_id    BIGSERIAL PRIMARY KEY,
    campaign_id UUID NOT NULL REFERENCES autofactory_campaigns(campaign_id),
    recorded_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    stage       SMALLINT NOT NULL CHECK (stage BETWEEN 1 AND 7),
    event_kind  TEXT NOT NULL,
    trial_id    UUID,
    dossier_id  UUID,
    delta_count INTEGER NOT NULL DEFAULT 1,
    detail_json JSONB NOT NULL DEFAULT '{}'
);

CREATE TABLE IF NOT EXISTS autofactory_shadow_slots (
    slot_id               UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    trial_id              UUID NOT NULL UNIQUE,
    strategy_id           TEXT NOT NULL,
    strategy_ir_hash      BYTEA NOT NULL CHECK (octet_length(strategy_ir_hash) = 32),
    ml_model_hash         BYTEA,
    position_mgmt_hash    BYTEA NOT NULL CHECK (octet_length(position_mgmt_hash) = 32),
    status                TEXT NOT NULL CHECK (status IN ('ACTIVE','GRADUATED','EVICTED_LOW_RANK','SHADOW_FAILED')),
    entered_at            TIMESTAMPTZ NOT NULL DEFAULT now(),
    age_trading_days      INTEGER NOT NULL DEFAULT 0 CHECK (age_trading_days >= 0),
    shadow_trades         INTEGER NOT NULL DEFAULT 0 CHECK (shadow_trades >= 0),
    shadow_priority_score REAL NOT NULL CHECK (shadow_priority_score BETWEEN 0.0 AND 1.0),
    backtest_max_dd_bps   INTEGER NOT NULL,
    shadow_max_dd_bps     INTEGER NOT NULL DEFAULT 0,
    exited_at             TIMESTAMPTZ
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
DROP TABLE IF EXISTS autofactory_shadow_slots;
DROP TABLE IF EXISTS autofactory_funnel_events;
DROP TABLE IF EXISTS autofactory_campaigns;
DROP TABLE IF EXISTS autofactory_config;
DROP TABLE IF EXISTS retirement_postmortems;
DROP TABLE IF EXISTS cert_revocations;
DROP TABLE IF EXISTS promotion_certificates;
DROP TABLE IF EXISTS promotion_dossiers;
DROP TABLE IF EXISTS strategy_broker_deployments;
                "#,
            )
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    const MIGRATION_SRC: &str = include_str!("m0018_tf_governance_and_autofactory.rs");

    #[test]
    fn m0018_governance_cert_length_checks() {
        for table in [
            "strategy_broker_deployments",
            "promotion_dossiers",
            "promotion_certificates",
            "cert_revocations",
            "retirement_postmortems",
        ] {
            assert!(
                MIGRATION_SRC.contains(&format!("CREATE TABLE IF NOT EXISTS {table}")),
                "m0018 missing approval gates table {table}"
            );
            assert!(
                MIGRATION_SRC.contains(&format!("DROP TABLE IF EXISTS {table}")),
                "m0018 down() missing drop for {table}"
            );
        }
        assert!(MIGRATION_SRC.contains("CHECK (octet_length(canonical_payload) = 283)"));
        assert!(MIGRATION_SRC.contains("CHECK (octet_length(ed25519_sig) = 64)"));
        assert!(MIGRATION_SRC.contains("CHECK (octet_length(canonical_ast_hash) = 32)"));
        assert!(MIGRATION_SRC.contains("PRIMARY KEY (strategy_id, broker_account_id)"));
    }
}
