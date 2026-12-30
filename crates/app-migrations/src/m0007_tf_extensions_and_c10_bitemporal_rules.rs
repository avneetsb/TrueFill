//! m0007: PostgreSQL extensions and C10 bi-temporal market rules ledger (11 tables, 6 EXCLUDE USING gist).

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
CREATE EXTENSION IF NOT EXISTS btree_gist;

DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_available_extensions WHERE name = 'vector') THEN
        CREATE EXTENSION IF NOT EXISTS vector;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_available_extensions WHERE name = 'pg_duckdb') THEN
        CREATE EXTENSION IF NOT EXISTS pg_duckdb;
    END IF;
END $$;

CREATE TABLE IF NOT EXISTS market_holidays (
    holiday_id      UUID PRIMARY KEY,
    exchange        TEXT NOT NULL CHECK (exchange IN ('NSE', 'BSE', 'MCX')),
    segment         TEXT NOT NULL CHECK (segment IN ('EQ', 'FNO', 'COM', 'AGRI')),
    trading_date    DATE NOT NULL,
    session_type    TEXT NOT NULL CHECK (session_type IN (
        'FULL_HOLIDAY','MORNING_CLOSED_EVENING_OPEN','HALF_DAY','MUHURAT','SPECIAL_OPEN','SETTLEMENT_HOLIDAY'
    )),
    source_ref      TEXT NOT NULL,
    known_range     TSTZRANGE NOT NULL DEFAULT tstzrange(now(), 'infinity', '[)'),
    CHECK (NOT isempty(known_range) AND lower_inc(known_range) AND NOT upper_inc(known_range)),
    CONSTRAINT ex_holidays_no_overlap EXCLUDE USING gist (
        exchange WITH =, segment WITH =, trading_date WITH =, known_range WITH &&
    )
);

CREATE TABLE IF NOT EXISTS market_session_slots (
    slot_id         UUID PRIMARY KEY,
    holiday_id      UUID NOT NULL REFERENCES market_holidays(holiday_id) ON DELETE CASCADE,
    slot_index      SMALLINT NOT NULL CHECK (slot_index >= 1),
    pre_open_ist    TIME,
    open_ist        TIME NOT NULL,
    mis_warn_ist    TIME NOT NULL,
    mis_cutoff_ist  TIME NOT NULL,
    close_ist       TIME NOT NULL,
    CHECK (open_ist < mis_warn_ist AND mis_warn_ist <= mis_cutoff_ist AND mis_cutoff_ist < close_ist),
    UNIQUE (holiday_id, slot_index)
);

CREATE TABLE IF NOT EXISTS broker_session_windows (
    window_id        UUID PRIMARY KEY,
    broker_id        SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3, 255)),
    exchange         TEXT NOT NULL CHECK (exchange IN ('NSE', 'BSE', 'MCX')),
    segment          TEXT NOT NULL CHECK (segment IN ('EQ', 'FNO', 'COM', 'AGRI')),
    amo_open_ist     TIME NOT NULL,
    amo_close_ist    TIME NOT NULL,
    mis_cutoff_ist   TIME NOT NULL,
    allow_settle_hol BOOLEAN NOT NULL DEFAULT FALSE,
    valid_range      TSTZRANGE NOT NULL,
    known_range      TSTZRANGE NOT NULL DEFAULT tstzrange(now(), 'infinity', '[)'),
    source_ref       TEXT NOT NULL,
    CHECK (NOT isempty(valid_range) AND lower_inc(valid_range) AND NOT upper_inc(valid_range)),
    CHECK (NOT isempty(known_range) AND lower_inc(known_range) AND NOT upper_inc(known_range)),
    CONSTRAINT ex_broker_win_no_overlap EXCLUDE USING gist (
        broker_id WITH =, exchange WITH =, segment WITH =, valid_range WITH &&, known_range WITH &&
    )
);

CREATE TABLE IF NOT EXISTS bitemporal_contract_rules (
    rule_id         UUID PRIMARY KEY,
    exchange        TEXT NOT NULL CHECK (exchange IN ('NSE', 'BSE', 'MCX')),
    segment         TEXT NOT NULL CHECK (segment IN ('EQ', 'FNO', 'COM', 'AGRI')),
    underlying      TEXT NOT NULL,
    rule_kind       TEXT NOT NULL CHECK (rule_kind IN (
        'LOT_SIZE','TICK_SIZE','STRIKE_STEP','FREEZE_QTY','EXPIRY_RULE',
        'PHYSICAL_DELIVERY_RAMP','STOCK_FNO_ROLL_CUTOFF_IST','MCX_TENDER_SCHEDULE',
        'RISK_FREE_RATE','EXTRA_DIV_PCT'
    )),
    value_json      JSONB NOT NULL,
    valid_range     TSTZRANGE NOT NULL,
    known_range     TSTZRANGE NOT NULL DEFAULT tstzrange(now(), 'infinity', '[)'),
    source_ref      TEXT NOT NULL,
    override_by     TEXT,
    override_reason TEXT,
    CHECK (NOT isempty(valid_range) AND lower_inc(valid_range) AND NOT upper_inc(valid_range)),
    CHECK (NOT isempty(known_range) AND lower_inc(known_range) AND NOT upper_inc(known_range)),
    CONSTRAINT ex_contract_rules_no_overlap EXCLUDE USING gist (
        exchange WITH =, segment WITH =, underlying WITH =, rule_kind WITH =,
        valid_range WITH &&, known_range WITH &&
    )
);

CREATE TABLE IF NOT EXISTS bitemporal_fee_schedules (
    fee_id            UUID PRIMARY KEY,
    exchange          TEXT NOT NULL CHECK (exchange IN ('NSE', 'BSE', 'MCX')),
    segment           TEXT NOT NULL CHECK (segment IN ('EQ', 'FNO', 'COM', 'AGRI')),
    instrument_kind   TEXT NOT NULL CHECK (instrument_kind IN ('EQ_CNC','EQ_MIS','FUT','OPT','OPT_EXERCISE','ALL')),
    side              TEXT NOT NULL CHECK (side IN ('BUY','SELL','BOTH')),
    fee_kind          TEXT NOT NULL CHECK (fee_kind IN ('STT','CTT','EXCHANGE_TXN','SEBI_FEE','STAMP_DUTY','IPFT','GST')),
    rate_1e8          BIGINT NOT NULL CHECK (rate_1e8 >= 0),
    stt_exercise_base TEXT CHECK (stt_exercise_base IN ('INTRINSIC_VALUE', 'CONTRACT_VALUE')),
    gst_taxable       BOOLEAN NOT NULL,
    valid_range       TSTZRANGE NOT NULL,
    known_range       TSTZRANGE NOT NULL DEFAULT tstzrange(now(), 'infinity', '[)'),
    source_ref        TEXT NOT NULL,
    CHECK (NOT isempty(valid_range) AND lower_inc(valid_range) AND NOT upper_inc(valid_range)),
    CHECK (NOT isempty(known_range) AND lower_inc(known_range) AND NOT upper_inc(known_range)),
    CONSTRAINT ex_fee_sched_no_overlap EXCLUDE USING gist (
        exchange WITH =, segment WITH =, instrument_kind WITH =, side WITH =, fee_kind WITH =,
        valid_range WITH &&, known_range WITH &&
    )
);

CREATE TABLE IF NOT EXISTS bitemporal_tax_rules (
    tax_rule_id     UUID PRIMARY KEY,
    rule_scope      TEXT NOT NULL CHECK (rule_scope IN ('INDIVIDUAL', 'HUF', 'ALL')),
    tax_rule_kind   TEXT NOT NULL CHECK (tax_rule_kind IN (
        'STCG_111A_RATE_BPS','LTCG_112A_RATE_BPS','LTCG_112A_EXEMPTION_PAISE',
        'CG_SURCHARGE_CAP_BPS','HEALTH_ED_CESS_BPS',
        'SEC_44AB_DIGITAL_LIMIT_PAISE','SEC_44AB_NON_DIGITAL_LIMIT_PAISE',
        'SEC_44AD_STANDARD_LIMIT_PAISE','SEC_44AD_CASH_LTE5PCT_LIMIT_PAISE'
    )),
    value_i64       BIGINT NOT NULL CHECK (value_i64 >= 0),
    valid_range     TSTZRANGE NOT NULL,
    known_range     TSTZRANGE NOT NULL DEFAULT tstzrange(now(), 'infinity', '[)'),
    source_ref      TEXT NOT NULL,
    CHECK (NOT isempty(valid_range) AND lower_inc(valid_range) AND NOT upper_inc(valid_range)),
    CHECK (NOT isempty(known_range) AND lower_inc(known_range) AND NOT upper_inc(known_range)),
    CONSTRAINT ex_tax_rules_no_overlap EXCLUDE USING gist (
        rule_scope WITH =, tax_rule_kind WITH =, valid_range WITH &&, known_range WITH &&
    )
);

CREATE TABLE IF NOT EXISTS surveillance_lists (
    trading_date   DATE NOT NULL,
    exchange       TEXT NOT NULL CHECK (exchange IN ('NSE','BSE','MCX')),
    symbol         TEXT NOT NULL,
    flag           TEXT NOT NULL CHECK (flag IN ('FNO_BAN','ASM_1','ASM_2','GSM_1','GSM_2','ESM_1','ESM_2','CIRCUIT_BAND')),
    mwpl_pct       REAL CHECK (mwpl_pct >= 0.0),
    lower_band_1e4 BIGINT,
    upper_band_1e4 BIGINT,
    synced_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (trading_date, exchange, symbol, flag)
);

CREATE TABLE IF NOT EXISTS symbol_lineage (
    lineage_id  UUID PRIMARY KEY,
    entity_id   UUID NOT NULL,
    exchange    TEXT NOT NULL CHECK (exchange IN ('NSE','BSE','MCX')),
    symbol      TEXT NOT NULL,
    isin        TEXT NOT NULL,
    valid_range TSTZRANGE NOT NULL,
    known_range TSTZRANGE NOT NULL DEFAULT tstzrange(now(), 'infinity', '[)'),
    CHECK (NOT isempty(valid_range) AND lower_inc(valid_range) AND NOT upper_inc(valid_range)),
    CHECK (NOT isempty(known_range) AND lower_inc(known_range) AND NOT upper_inc(known_range)),
    CONSTRAINT ex_symbol_lineage_no_overlap EXCLUDE USING gist (
        exchange WITH =, symbol WITH =, valid_range WITH &&, known_range WITH &&
    )
);

CREATE TABLE IF NOT EXISTS corporate_actions (
    action_id         UUID PRIMARY KEY,
    entity_id         UUID NOT NULL,
    exchange          TEXT NOT NULL CHECK (exchange IN ('NSE','BSE')),
    symbol_old        TEXT NOT NULL,
    symbol_new        TEXT NOT NULL,
    isin              TEXT NOT NULL,
    target_isin       TEXT,
    ex_date           DATE NOT NULL,
    action_type       TEXT NOT NULL CHECK (action_type IN ('SPLIT','BONUS','EXTRA_DIV','ORDINARY_DIV','RENAME','MERGER','DEMERGER')),
    ratio_num         BIGINT NOT NULL DEFAULT 1 CHECK (ratio_num > 0),
    ratio_den         BIGINT NOT NULL DEFAULT 1 CHECK (ratio_den > 0),
    dividend_1e4      BIGINT NOT NULL DEFAULT 0 CHECK (dividend_1e4 >= 0),
    decl_close_1e4    BIGINT NOT NULL DEFAULT 0 CHECK (decl_close_1e4 >= 0),
    demerged_cost_bps INTEGER CHECK (demerged_cost_bps BETWEEN 0 AND 10000),
    fno_adjusted      BOOLEAN NOT NULL DEFAULT FALSE,
    known_range       TSTZRANGE NOT NULL DEFAULT tstzrange(now(), 'infinity', '[)'),
    source_ref        TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS grandfathered_fmv_20180131 (
    isin           TEXT PRIMARY KEY CHECK (isin ~ '^IN[A-Z0-9]{10}$'),
    entity_id      UUID NOT NULL,
    exchange       TEXT NOT NULL CHECK (exchange IN ('NSE','BSE')),
    symbol_on_date TEXT NOT NULL,
    fmv_high_1e4   BIGINT NOT NULL CHECK (fmv_high_1e4 > 0),
    source_ref     TEXT NOT NULL,
    verified_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS circular_impact_reports (
    report_id      UUID PRIMARY KEY,
    rule_id        UUID NOT NULL,
    milestone      TEXT NOT NULL CHECK (milestone IN ('T-7d','T-3d','T-1d')),
    effective_from TIMESTAMPTZ NOT NULL,
    impact_json    JSONB NOT NULL,
    emitted_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (rule_id, milestone)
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
DROP TABLE IF EXISTS circular_impact_reports;
DROP TABLE IF EXISTS grandfathered_fmv_20180131;
DROP TABLE IF EXISTS corporate_actions;
DROP TABLE IF EXISTS symbol_lineage;
DROP TABLE IF EXISTS surveillance_lists;
DROP TABLE IF EXISTS bitemporal_tax_rules;
DROP TABLE IF EXISTS bitemporal_fee_schedules;
DROP TABLE IF EXISTS bitemporal_contract_rules;
DROP TABLE IF EXISTS broker_session_windows;
DROP TABLE IF EXISTS market_session_slots;
DROP TABLE IF EXISTS market_holidays;
                "#,
            )
            .await?;
        Ok(())
    }
}
