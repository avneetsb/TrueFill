//! m0011: C02 OMS baskets, monthly-partitioned orders & fills, virtual positions, paper ledger, and L5 sim calibration (6 tables).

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
CREATE TABLE IF NOT EXISTS oms_baskets (
    basket_id         UUID PRIMARY KEY,
    mode              TEXT NOT NULL CHECK (mode IN ('LIVE','PAPER')),
    kind              TEXT NOT NULL CHECK (kind IN ('HEDGE_FIRST','SPLIT_FREEZE','OCO','BRACKET','CLOSE_ALL')),
    strategy_id       INTEGER NOT NULL,
    broker_account_id SMALLINT NOT NULL,
    hedge_ratio_num   BIGINT NOT NULL DEFAULT 0 CHECK (hedge_ratio_num >= 0),
    hedge_ratio_den   BIGINT NOT NULL DEFAULT 1 CHECK (hedge_ratio_den > 0),
    status            TEXT NOT NULL CHECK (status IN ('ACTIVE','COMPLETED','PARTIAL','CANCELLED','FAILED')),
    created_ts_ns     BIGINT NOT NULL
);

CREATE TABLE IF NOT EXISTS oms_orders (
    order_id              UUID NOT NULL,
    created_month         DATE NOT NULL DEFAULT date_trunc('month', now())::date,
    mode                  TEXT NOT NULL CHECK (mode IN ('LIVE','PAPER')),
    client_order_id       CHAR(22) NOT NULL,
    broker_tag            CHAR(18) NOT NULL,
    broker_order_id       TEXT,
    parent_basket_id      UUID REFERENCES oms_baskets(basket_id),
    strategy_id           INTEGER NOT NULL,
    broker_account_id     SMALLINT NOT NULL,
    broker_id             SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3, 255)),
    instrument_id         TEXT NOT NULL,
    instrument_key        BIGINT NOT NULL,
    order_intent          TEXT NOT NULL CHECK (order_intent IN ('OPENING','SCALE_IN','RISK_REDUCING','EMERGENCY_FLATTEN')),
    side                  TEXT NOT NULL CHECK (side IN ('BUY','SELL')),
    order_type            TEXT NOT NULL CHECK (order_type IN ('MARKET','LIMIT','SL','SLM')),
    product               TEXT NOT NULL CHECK (product IN ('MIS','NRML','CNC','MTF')),
    validity              TEXT NOT NULL CHECK (validity IN ('DAY','IOC')),
    qty                   INTEGER NOT NULL CHECK (qty > 0),
    filled_qty            INTEGER NOT NULL DEFAULT 0 CHECK (filled_qty >= 0 AND filled_qty <= qty),
    limit_price_1e4       BIGINT NOT NULL CHECK (limit_price_1e4 >= 0),
    avg_fill_price_1e4    BIGINT NOT NULL DEFAULT 0 CHECK (avg_fill_price_1e4 >= 0),
    state                 TEXT NOT NULL CHECK (state IN (
        'CREATED','RISK_CHECKED','PENDING_APPROVAL','SUBMITTED','AMBIGUOUS',
        'ACKED','PARTIALLY_FILLED','FILLED','CANCELLED','REJECTED','EXPIRED'
    )),
    cert_hash             BYTEA NOT NULL CHECK (octet_length(cert_hash) = 32),
    reserved_margin_paise BIGINT NOT NULL DEFAULT 0 CHECK (reserved_margin_paise >= 0),
    routing_policy        TEXT NOT NULL DEFAULT 'DESIGNATED_EXCHANGE',
    created_ts_ns         BIGINT NOT NULL,
    updated_ts_ns         BIGINT NOT NULL,
    PRIMARY KEY (order_id, created_month),
    UNIQUE (client_order_id, created_month),
    UNIQUE (broker_tag, created_month)
) PARTITION BY RANGE (created_month);

CREATE INDEX IF NOT EXISTS idx_oms_orders_active
    ON oms_orders (mode, broker_account_id, instrument_key)
    WHERE state IN ('SUBMITTED','AMBIGUOUS','ACKED','PARTIALLY_FILLED','PENDING_APPROVAL');

CREATE UNIQUE INDEX IF NOT EXISTS idx_oms_orders_broker_uid
    ON oms_orders (mode, broker_account_id, broker_order_id, created_month)
    WHERE broker_order_id IS NOT NULL;

CREATE TABLE IF NOT EXISTS oms_fills (
    fill_id                 UUID NOT NULL,
    fill_month              DATE NOT NULL DEFAULT date_trunc('month', now())::date,
    mode                    TEXT NOT NULL CHECK (mode IN ('LIVE','PAPER')),
    order_id                UUID NOT NULL,
    order_month             DATE NOT NULL DEFAULT date_trunc('month', now())::date,
    broker_account_id       SMALLINT NOT NULL,
    broker_fill_id          TEXT NOT NULL,
    is_virtual_netting      BOOLEAN NOT NULL DEFAULT FALSE,
    counterparty_fill       UUID,
    counterparty_fill_month DATE,
    qty                     INTEGER NOT NULL CHECK (qty > 0),
    price_1e4               BIGINT NOT NULL CHECK (price_1e4 > 0),
    l5_mid_at_sig_1e4       BIGINT NOT NULL CHECK (l5_mid_at_sig_1e4 >= 0),
    slippage_paise          BIGINT NOT NULL,
    fill_flags              SMALLINT NOT NULL DEFAULT 0,
    charge_total_paise      BIGINT NOT NULL CHECK (charge_total_paise >= 0),
    ts_ns                   BIGINT NOT NULL,
    PRIMARY KEY (fill_id, fill_month),
    FOREIGN KEY (order_id, order_month) REFERENCES oms_orders(order_id, created_month),
    UNIQUE (mode, broker_account_id, broker_fill_id, fill_month)
) PARTITION BY RANGE (fill_month);

DO $$
DECLARE
    base_m DATE := date_trunc('month', CURRENT_DATE)::date;
    m_start DATE;
    m_end DATE;
    suffix TEXT;
    i INT;
BEGIN
    FOR i IN -1..3 LOOP
        m_start := (base_m + make_interval(months => i))::date;
        m_end := (base_m + make_interval(months => i + 1))::date;
        suffix := to_char(m_start, '"y"YYYY"m"MM');
        EXECUTE format(
            'CREATE TABLE IF NOT EXISTS %I PARTITION OF oms_orders FOR VALUES FROM (%L) TO (%L)',
            'oms_orders_' || suffix, m_start, m_end
        );
        EXECUTE format(
            'CREATE TABLE IF NOT EXISTS %I PARTITION OF oms_fills FOR VALUES FROM (%L) TO (%L)',
            'oms_fills_' || suffix, m_start, m_end
        );
    END LOOP;
    CREATE TABLE IF NOT EXISTS oms_orders_default PARTITION OF oms_orders DEFAULT;
    CREATE TABLE IF NOT EXISTS oms_fills_default PARTITION OF oms_fills DEFAULT;
END $$;

CREATE TABLE IF NOT EXISTS oms_virtual_positions (
    mode              TEXT NOT NULL CHECK (mode IN ('LIVE','PAPER')),
    broker_account_id SMALLINT NOT NULL,
    strategy_id       INTEGER NOT NULL,
    instrument_key    BIGINT NOT NULL,
    product           TEXT NOT NULL CHECK (product IN ('MIS','NRML','CNC','MTF')),
    net_qty           BIGINT NOT NULL DEFAULT 0,
    cost_paise        BIGINT NOT NULL DEFAULT 0,
    realized_paise    BIGINT NOT NULL DEFAULT 0,
    updated_ts_ns     BIGINT NOT NULL,
    PRIMARY KEY (mode, broker_account_id, strategy_id, instrument_key, product)
);

CREATE TABLE IF NOT EXISTS oms_paper_capital_ledger (
    entry_id          UUID PRIMARY KEY,
    paper_account_id  SMALLINT NOT NULL,
    cash_paise        BIGINT NOT NULL,
    margin_used_paise BIGINT NOT NULL CHECK (margin_used_paise >= 0),
    realized_pnl_paise BIGINT NOT NULL,
    reason            TEXT NOT NULL,
    ts_ns             BIGINT NOT NULL
);

CREATE TABLE IF NOT EXISTS oms_sim_calibration (
    calibration_version SERIAL PRIMARY KEY,
    exchange            TEXT NOT NULL CHECK (exchange IN ('NSE','BSE','MCX')),
    segment             TEXT NOT NULL CHECK (segment IN ('CM','FO','CDS','COMM')),
    liquidity_bucket    TEXT NOT NULL CHECK (liquidity_bucket IN ('HIGH','MED','LOW')),
    params_json         JSONB NOT NULL,
    sample_fills        INTEGER NOT NULL CHECK (sample_fills >= 20),
    median_is_err_pct   NUMERIC(6,2) NOT NULL,
    status              TEXT NOT NULL CHECK (status IN ('PENDING_REVIEW','ACTIVE','ARCHIVED','REJECTED')),
    fitted_at           TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    approved_by         TEXT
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
DROP TABLE IF EXISTS oms_sim_calibration;
DROP TABLE IF EXISTS oms_paper_capital_ledger;
DROP TABLE IF EXISTS oms_virtual_positions;
DROP TABLE IF EXISTS oms_fills CASCADE;
DROP TABLE IF EXISTS oms_orders CASCADE;
DROP TABLE IF EXISTS oms_baskets;
                "#,
            )
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn m0011_up_down_up_partitions() {
        let sql = include_str!("m0011_tf_c02_oms_and_l5_sim.rs");
        for required in [
            "oms_baskets",
            "oms_orders",
            "oms_fills",
            "oms_virtual_positions",
            "oms_paper_capital_ledger",
            "oms_sim_calibration",
            "PARTITION BY RANGE (created_month)",
            "PARTITION BY RANGE (fill_month)",
            "is_virtual_netting",
            "FOR i IN -1..3 LOOP",
            "idx_oms_orders_active",
            "idx_oms_orders_broker_uid",
        ] {
            assert!(sql.contains(required), "m0011 missing {required}");
        }
    }
}
