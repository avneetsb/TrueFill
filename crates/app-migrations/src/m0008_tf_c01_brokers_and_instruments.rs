//! m0008: C01 segment-locked broker accounts, instrument master, token map, reconciliation diffs, health events (5 tables).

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
CREATE TABLE IF NOT EXISTS broker_accounts (
    broker_account_id  UUID PRIMARY KEY,
    broker_id          SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3, 255)),
    account_label      TEXT NOT NULL UNIQUE,
    client_code        TEXT NOT NULL,
    vault_secret_path  TEXT NOT NULL CHECK (vault_secret_path LIKE 'secret/truefill/c01/brokers/%'),
    static_egress_ip   INET NOT NULL,
    algo_id            TEXT NOT NULL,
    ws_max_tokens_sock INTEGER NOT NULL CHECK (ws_max_tokens_sock BETWEEN 100 AND 10000),
    ws_max_sockets     SMALLINT NOT NULL CHECK (ws_max_sockets BETWEEN 1 AND 10),
    order_rps_cap      SMALLINT NOT NULL CHECK (order_rps_cap BETWEEN 1 AND 100),
    is_enabled         BOOLEAN NOT NULL DEFAULT TRUE,
    is_live_execution  BOOLEAN NOT NULL DEFAULT FALSE,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS instrument_master (
    instrument_key  BIGINT PRIMARY KEY,
    canonical_id    TEXT NOT NULL UNIQUE,
    exchange        TEXT NOT NULL CHECK (exchange IN ('NSE','BSE','MCX')),
    underlying      TEXT NOT NULL,
    segment         TEXT NOT NULL CHECK (segment IN ('EQ','FNO','COM')),
    instrument_type TEXT NOT NULL CHECK (instrument_type IN ('EQ','FUT','CE','PE')),
    expiry_date     DATE,
    strike_1e4      BIGINT NOT NULL DEFAULT 0 CHECK (strike_1e4 >= 0),
    isin            TEXT,
    lot_size        INTEGER NOT NULL CHECK (lot_size >= 1),
    tick_size_1e4   BIGINT NOT NULL CHECK (tick_size_1e4 >= 1),
    freeze_qty      INTEGER NOT NULL CHECK (freeze_qty >= 0),
    active_on_date  DATE NOT NULL,
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_inst_chain
    ON instrument_master (exchange, underlying, expiry_date, strike_1e4, instrument_type);

CREATE TABLE IF NOT EXISTS broker_token_map (
    broker_id          SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3)),
    trading_date       DATE NOT NULL,
    broker_token       TEXT NOT NULL,
    broker_trading_sym TEXT NOT NULL,
    instrument_key     BIGINT NOT NULL REFERENCES instrument_master(instrument_key),
    PRIMARY KEY (broker_id, trading_date, broker_token),
    UNIQUE (broker_id, trading_date, instrument_key)
);

CREATE TABLE IF NOT EXISTS reconciliation_diffs (
    diff_id           BIGSERIAL PRIMARY KEY,
    detected_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    broker_account_id UUID NOT NULL REFERENCES broker_accounts(broker_account_id),
    diff_kind         TEXT NOT NULL CHECK (diff_kind IN (
        'MISSED_WS_FILL','MISSED_WS_REJECT_OR_CANCEL','GHOST_LOCAL_ORDER',
        'EXTERNAL_MANUAL_ORDER','BROKER_AUTO_SQOFF','POSITION_QTY_DRIFT',
        'POSITION_AVG_PRICE_DRIFT','MARGIN_MISMATCH','HOLDINGS_CORPORATE_DRIFT'
    )),
    instrument_key    BIGINT REFERENCES instrument_master(instrument_key),
    broker_order_id   TEXT,
    client_order_id   CHAR(22),
    broker_tag        CHAR(18),
    local_state_json  JSONB NOT NULL,
    broker_state_json JSONB NOT NULL,
    severity          TEXT NOT NULL CHECK (severity IN ('P0','P1','P2')),
    resolution_state  TEXT NOT NULL DEFAULT 'OPEN' CHECK (resolution_state IN ('OPEN','AUTO_HEALED','OPERATOR_RESOLVED')),
    resolved_at       TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_recon_open
    ON reconciliation_diffs (broker_account_id, resolution_state, detected_at DESC);

CREATE TABLE IF NOT EXISTS broker_health_events (
    event_id          BIGSERIAL PRIMARY KEY,
    recorded_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    broker_account_id UUID NOT NULL REFERENCES broker_accounts(broker_account_id),
    auth_state        TEXT NOT NULL,
    feed_p95_us       INTEGER NOT NULL,
    order_rtt_p95_ms  INTEGER NOT NULL,
    bad_ticks_1m      INTEGER NOT NULL,
    active_sockets    SMALLINT NOT NULL,
    subscribed_tokens INTEGER NOT NULL,
    health_score      REAL NOT NULL CHECK (health_score BETWEEN 0.0 AND 100.0)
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
DROP TABLE IF EXISTS broker_health_events;
DROP TABLE IF EXISTS reconciliation_diffs;
DROP TABLE IF EXISTS broker_token_map;
DROP TABLE IF EXISTS instrument_master;
DROP TABLE IF EXISTS broker_accounts;
                "#,
            )
            .await?;
        Ok(())
    }
}
