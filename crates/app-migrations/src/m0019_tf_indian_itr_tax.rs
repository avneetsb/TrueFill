//! m0019: Tax engine live-only cross-broker Indian ITR FIFO tax ledger, expenses, recon diffs, and FY snapshots (8 tables).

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
CREATE TABLE IF NOT EXISTS tax_entities (
    pan_entity_id           UUID PRIMARY KEY,
    display_label           TEXT NOT NULL,
    pan_hash                BYTEA NOT NULL UNIQUE,
    entity_type             TEXT NOT NULL CHECK (entity_type IN ('INDIVIDUAL', 'HUF')),
    default_tax_regime      TEXT NOT NULL DEFAULT 'NEW_115BAC' CHECK (default_tax_regime IN ('NEW_115BAC', 'OLD')),
    ca_profile_confirmed_at TIMESTAMPTZ,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS tax_trade_fills (
    tax_fill_id        UUID PRIMARY KEY,
    fill_seq           BIGSERIAL NOT NULL,
    pan_entity_id      UUID NOT NULL REFERENCES tax_entities(pan_entity_id),
    mode               TEXT NOT NULL CONSTRAINT chk_tax_fills_live_only CHECK (mode = 'LIVE'),
    is_virtual_netting BOOLEAN NOT NULL DEFAULT FALSE CONSTRAINT chk_tax_fills_no_virtual_netting CHECK (is_virtual_netting = FALSE),
    source             TEXT NOT NULL CHECK (source IN ('LIVE_OMS', 'IMPORTED_CSV', 'OPENING_HOLDING', 'PHYSICAL_SETTLEMENT')),
    broker_id          SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3)),
    exchange           TEXT NOT NULL CHECK (exchange IN ('NSE', 'BSE', 'MCX')),
    segment            TEXT NOT NULL CHECK (segment IN ('EQ_DELIVERY', 'EQ_INTRADAY', 'FO_FUT', 'FO_OPT', 'MCX_FUT', 'MCX_OPT')),
    instrument_id      TEXT NOT NULL,
    isin               TEXT,
    entity_id          UUID NOT NULL,
    side               TEXT NOT NULL CHECK (side IN ('BUY', 'SELL')),
    qty                BIGINT NOT NULL CHECK (qty > 0),
    price_1e4          BIGINT NOT NULL CHECK (price_1e4 >= 0),
    gross_value_paise  BIGINT NOT NULL CHECK (gross_value_paise >= 0),
    brokerage_paise    BIGINT NOT NULL DEFAULT 0,
    stt_ctt_paise      BIGINT NOT NULL DEFAULT 0,
    exchange_txn_paise BIGINT NOT NULL DEFAULT 0,
    sebi_fee_paise     BIGINT NOT NULL DEFAULT 0,
    stamp_duty_paise   BIGINT NOT NULL DEFAULT 0,
    ipft_paise         BIGINT NOT NULL DEFAULT 0,
    dp_charges_paise   BIGINT NOT NULL DEFAULT 0,
    gst_paise          BIGINT NOT NULL DEFAULT 0,
    client_order_id    CHAR(22),
    broker_tag         CHAR(18),
    exchange_trade_id  TEXT NOT NULL,
    order_id           TEXT NOT NULL,
    trade_ts_utc       TIMESTAMPTZ NOT NULL,
    fy_label           TEXT NOT NULL,
    dedup_sha256       BYTEA NOT NULL UNIQUE,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (segment <> 'EQ_DELIVERY' OR (isin IS NOT NULL AND isin ~ '^IN[A-Z0-9]{10}$')),
    CHECK (source <> 'LIVE_OMS' OR (client_order_id IS NOT NULL AND broker_tag IS NOT NULL))
);

CREATE INDEX IF NOT EXISTS idx_tax_fills_pan_isin_ts
    ON tax_trade_fills (pan_entity_id, isin, trade_ts_utc ASC, fill_seq ASC);

CREATE INDEX IF NOT EXISTS idx_tax_fills_pan_fy
    ON tax_trade_fills (pan_entity_id, fy_label, segment);

CREATE TABLE IF NOT EXISTS tax_fifo_lots (
    lot_id                 UUID PRIMARY KEY,
    pan_entity_id          UUID NOT NULL REFERENCES tax_entities(pan_entity_id),
    isin                   TEXT NOT NULL,
    origin_fill_id         UUID NOT NULL REFERENCES tax_trade_fills(tax_fill_id),
    origin_broker_id       SMALLINT NOT NULL CHECK (origin_broker_id IN (1, 2, 3)),
    buy_date_ist           DATE NOT NULL,
    original_qty           BIGINT NOT NULL CHECK (original_qty > 0),
    remaining_qty          BIGINT NOT NULL CHECK (remaining_qty >= 0),
    adjusted_unit_cost_1e4 BIGINT NOT NULL CHECK (adjusted_unit_cost_1e4 >= 0),
    fmv_2018_01_31_1e4     BIGINT,
    corp_action_lineage    JSONB NOT NULL DEFAULT '[]'::JSONB,
    updated_at             TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_tax_fifo_open
    ON tax_fifo_lots (pan_entity_id, isin, buy_date_ist ASC) WHERE remaining_qty > 0;

CREATE TABLE IF NOT EXISTS tax_matched_disposals (
    disposal_id           UUID PRIMARY KEY,
    pan_entity_id         UUID NOT NULL REFERENCES tax_entities(pan_entity_id),
    fy_label              TEXT NOT NULL,
    sell_fill_id          UUID NOT NULL REFERENCES tax_trade_fills(tax_fill_id),
    buy_lot_id            UUID NOT NULL REFERENCES tax_fifo_lots(lot_id),
    isin                  TEXT NOT NULL,
    matched_qty           BIGINT NOT NULL CHECK (matched_qty > 0),
    buy_date_ist          DATE NOT NULL,
    sell_date_ist         DATE NOT NULL,
    holding_days          INT NOT NULL CHECK (holding_days >= 0),
    gain_class            TEXT NOT NULL CHECK (gain_class IN ('STCG_111A', 'LTCG_112A')),
    sale_value_paise      BIGINT NOT NULL,
    cost_basis_paise      BIGINT NOT NULL,
    grandfathered_applied BOOLEAN NOT NULL DEFAULT FALSE,
    transfer_exp_excl_stt BIGINT NOT NULL CHECK (transfer_exp_excl_stt >= 0),
    net_gain_paise        BIGINT NOT NULL,
    applied_rate_bps      INT NOT NULL
);

CREATE TABLE IF NOT EXISTS tax_business_pnl (
    bp_row_id              UUID PRIMARY KEY,
    pan_entity_id          UUID NOT NULL REFERENCES tax_entities(pan_entity_id),
    fy_label               TEXT NOT NULL,
    business_head          TEXT NOT NULL CHECK (business_head IN ('SPECULATIVE_INTRADAY', 'NON_SPECULATIVE_FNO_MCX')),
    instrument_id          TEXT NOT NULL,
    close_date_ist         DATE NOT NULL,
    gross_pnl_paise        BIGINT NOT NULL,
    stt_ctt_deducted_paise BIGINT NOT NULL CHECK (stt_ctt_deducted_paise >= 0),
    other_charges_paise    BIGINT NOT NULL CHECK (other_charges_paise >= 0),
    net_pnl_paise          BIGINT NOT NULL,
    icai_turnover_paise    BIGINT NOT NULL CHECK (icai_turnover_paise >= 0),
    icai_legacy_opt_prem   BOOLEAN NOT NULL DEFAULT FALSE
);

CREATE TABLE IF NOT EXISTS tax_business_expenses (
    expense_id        UUID PRIMARY KEY,
    pan_entity_id     UUID NOT NULL REFERENCES tax_entities(pan_entity_id),
    fy_label          TEXT NOT NULL,
    category          TEXT NOT NULL CHECK (category IN ('DATA_FEED','VPS_INTERNET','HARDWARE_DEPR','ADVISORY_CA','SOFTWARE','OTHER')),
    amount_paise      BIGINT NOT NULL CHECK (amount_paise > 0),
    incurred_date_ist DATE NOT NULL,
    receipt_sha256    TEXT NOT NULL,
    notes             TEXT NOT NULL,
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS tax_recon_diffs (
    diff_id          UUID PRIMARY KEY,
    pan_entity_id    UUID NOT NULL REFERENCES tax_entities(pan_entity_id),
    fy_label         TEXT NOT NULL,
    broker_id        SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3)),
    diff_kind        TEXT NOT NULL CHECK (diff_kind IN ('MISSING_IN_TRUEFILL','MISSING_IN_BROKER','AMOUNT_DIFF_GT_1INR','MISSING_OPENING_LOT','CORP_ACTION_MISMATCH')),
    delta_paise      BIGINT NOT NULL,
    details_json     JSONB NOT NULL,
    resolved         BOOLEAN NOT NULL DEFAULT FALSE,
    resolved_by_note TEXT,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS tax_fy_snapshots (
    snapshot_id             UUID PRIMARY KEY,
    pan_entity_id           UUID NOT NULL REFERENCES tax_entities(pan_entity_id),
    fy_label                TEXT NOT NULL,
    version_num             INT NOT NULL CHECK (version_num >= 1),
    state                   TEXT NOT NULL CHECK (state IN ('LOCKED', 'SUPERSEDED_BY_AMENDMENT')),
    summary_json            JSONB NOT NULL,
    export_manifest_sha256  TEXT NOT NULL,
    locked_by_totp_audit_id UUID NOT NULL,
    locked_at               TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (pan_entity_id, fy_label, version_num)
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
DROP TABLE IF EXISTS tax_fy_snapshots;
DROP TABLE IF EXISTS tax_recon_diffs;
DROP TABLE IF EXISTS tax_business_expenses;
DROP TABLE IF EXISTS tax_business_pnl;
DROP TABLE IF EXISTS tax_matched_disposals;
DROP TABLE IF EXISTS tax_fifo_lots;
DROP TABLE IF EXISTS tax_trade_fills;
DROP TABLE IF EXISTS tax_entities;
                "#,
            )
            .await?;
        Ok(())
    }
}
