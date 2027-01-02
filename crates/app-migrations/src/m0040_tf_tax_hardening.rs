//! m0040: Indian ITR Tax & Accounting hardening — additive columns, snapshot immutability
//! trigger, 4 new statutory tables (`tax_advance_challans`, `tax_carry_forward_losses`,
//! `tax_ais_tis_reconciliations`, `tax_fy_settings`), and least-privilege RBAC grants/revokes.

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
-- 1. Additive columns on existing tax engine tables
ALTER TABLE tax_entities
    ADD COLUMN IF NOT EXISTS entity_code TEXT NOT NULL DEFAULT 'PRIMARY',
    ADD COLUMN IF NOT EXISTS masked_pan TEXT NOT NULL DEFAULT 'ABCDE****F',
    ADD COLUMN IF NOT EXISTS openbao_secret_ref TEXT NOT NULL DEFAULT 'secret/truefill/tax/primary_pan',
    ADD COLUMN IF NOT EXISTS opted_out_44ad_prior_5y BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN IF NOT EXISTS taxpayer_surcharge_slab_bps INT NOT NULL DEFAULT 0;

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint WHERE conname = 'chk_tax_entities_surcharge_bps'
    ) THEN
        ALTER TABLE tax_entities
            ADD CONSTRAINT chk_tax_entities_surcharge_bps
            CHECK (taxpayer_surcharge_slab_bps BETWEEN 0 AND 3700);
    END IF;
END $$;

CREATE UNIQUE INDEX IF NOT EXISTS idx_tax_entities_code
    ON tax_entities (entity_code);

ALTER TABLE tax_fy_snapshots
    ADD COLUMN IF NOT EXISTS itr_ack_number TEXT,
    ADD COLUMN IF NOT EXISTS amendment_reason TEXT,
    ADD COLUMN IF NOT EXISTS pack_size_bytes BIGINT NOT NULL DEFAULT 0;

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint WHERE conname = 'chk_tax_fy_snapshots_pack_size'
    ) THEN
        ALTER TABLE tax_fy_snapshots
            ADD CONSTRAINT chk_tax_fy_snapshots_pack_size
            CHECK (pack_size_bytes >= 0);
    END IF;
END $$;

ALTER TABLE tax_recon_diffs
    ADD COLUMN IF NOT EXISTS resolution_action TEXT,
    ADD COLUMN IF NOT EXISTS resolved_at TIMESTAMPTZ;

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint WHERE conname = 'chk_tax_recon_diffs_res_action'
    ) THEN
        ALTER TABLE tax_recon_diffs
            ADD CONSTRAINT chk_tax_recon_diffs_res_action
            CHECK (
                resolution_action IS NULL
                OR resolution_action IN (
                    'ACCEPT_BROKER',
                    'KEEP_TRUEFILL',
                    'MARK_REVIEWED',
                    'REIMPORTED',
                    'OPENING_LOT_ADDED'
                )
            );
    END IF;
END $$;

ALTER TABLE tax_business_expenses
    ADD COLUMN IF NOT EXISTS vendor_name TEXT NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS invoice_ref TEXT NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS status TEXT NOT NULL DEFAULT 'POSTED';

DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint WHERE conname = 'chk_tax_business_expenses_status'
    ) THEN
        ALTER TABLE tax_business_expenses
            ADD CONSTRAINT chk_tax_business_expenses_status
            CHECK (status IN ('DRAFT', 'POSTED'));
    END IF;
END $$;

-- 2. Immutability trigger on tax_fy_snapshots (only LOCKED -> SUPERSEDED_BY_AMENDMENT permitted)
CREATE OR REPLACE FUNCTION tf_guard_tax_fy_snapshots_immutable() RETURNS trigger AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        RAISE EXCEPTION 'tax_fy_snapshots is strictly immutable';
    END IF;

    IF OLD.state = 'LOCKED'
       AND NEW.state = 'SUPERSEDED_BY_AMENDMENT'
       AND NEW.snapshot_id = OLD.snapshot_id
       AND NEW.pan_entity_id = OLD.pan_entity_id
       AND NEW.fy_label = OLD.fy_label
       AND NEW.version_num = OLD.version_num
       AND NEW.summary_json = OLD.summary_json
       AND NEW.export_manifest_sha256 = OLD.export_manifest_sha256
       AND NEW.locked_by_totp_audit_id = OLD.locked_by_totp_audit_id
       AND NEW.locked_at = OLD.locked_at
    THEN
        RETURN NEW;
    END IF;

    RAISE EXCEPTION 'tax_fy_snapshots is strictly immutable';
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS trg_tax_fy_snapshots_immutable ON tax_fy_snapshots;
CREATE TRIGGER trg_tax_fy_snapshots_immutable
    BEFORE UPDATE OR DELETE ON tax_fy_snapshots
    FOR EACH ROW EXECUTE FUNCTION tf_guard_tax_fy_snapshots_immutable();

-- 3. Four new statutory tax engine tables
CREATE TABLE IF NOT EXISTS tax_advance_challans (
    challan_id        UUID PRIMARY KEY,
    pan_entity_id     UUID NOT NULL REFERENCES tax_entities(pan_entity_id),
    fy_label          TEXT NOT NULL,
    quarter           SMALLINT NOT NULL CHECK (quarter BETWEEN 1 AND 5),
    amount_paise      BIGINT NOT NULL CHECK (amount_paise > 0),
    paid_date_ist     DATE NOT NULL,
    bsr_code          TEXT NOT NULL DEFAULT '',
    challan_serial_no TEXT NOT NULL DEFAULT '',
    receipt_sha256    TEXT NOT NULL DEFAULT '',
    notes             TEXT NOT NULL DEFAULT '',
    created_at        TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_tax_advance_challans_pan_fy
    ON tax_advance_challans (pan_entity_id, fy_label, quarter);

CREATE TABLE IF NOT EXISTS tax_carry_forward_losses (
    loss_id                UUID PRIMARY KEY,
    pan_entity_id          UUID NOT NULL REFERENCES tax_entities(pan_entity_id),
    origin_fy_start_year   INT NOT NULL CHECK (origin_fy_start_year BETWEEN 2015 AND 2100),
    head                   TEXT NOT NULL CHECK (head IN ('STCL', 'LTCL', 'SPECULATIVE', 'NON_SPECULATIVE')),
    remaining_loss_paise   BIGINT NOT NULL CHECK (remaining_loss_paise >= 0),
    filed_within_sec_139_1 BOOLEAN NOT NULL DEFAULT TRUE,
    notes                  TEXT NOT NULL DEFAULT '',
    updated_at             TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (pan_entity_id, origin_fy_start_year, head)
);

CREATE TABLE IF NOT EXISTS tax_ais_tis_reconciliations (
    recon_id                  UUID PRIMARY KEY,
    pan_entity_id             UUID NOT NULL REFERENCES tax_entities(pan_entity_id),
    fy_label                  TEXT NOT NULL,
    schema_version            TEXT NOT NULL,
    dividend_entry_count      INT NOT NULL DEFAULT 0,
    ais_total_dividends_paise BIGINT NOT NULL DEFAULT 0,
    ais_dividend_tds_paise    BIGINT NOT NULL DEFAULT 0,
    reported_stcg_paise       BIGINT NOT NULL DEFAULT 0,
    reported_ltcg_paise       BIGINT NOT NULL DEFAULT 0,
    reported_tds_total_paise  BIGINT NOT NULL DEFAULT 0,
    reported_fno_turnover_paise BIGINT NOT NULL DEFAULT 0,
    reconciled_clean          BOOLEAN NOT NULL DEFAULT TRUE,
    report_json               JSONB NOT NULL,
    uploaded_at               TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (pan_entity_id, fy_label)
);

CREATE TABLE IF NOT EXISTS tax_fy_settings (
    pan_entity_id              UUID NOT NULL REFERENCES tax_entities(pan_entity_id),
    fy_label                   TEXT NOT NULL,
    icai_legacy_opt_prem       BOOLEAN NOT NULL DEFAULT FALSE,
    tax_regime_override        TEXT CHECK (tax_regime_override IS NULL OR tax_regime_override IN ('NEW_115BAC', 'OLD')),
    other_slab_income_paise    BIGINT NOT NULL DEFAULT 0 CHECK (other_slab_income_paise >= 0),
    filed_within_sec_139_1     BOOLEAN NOT NULL DEFAULT TRUE,
    digital_txn_pct_bps        INT NOT NULL DEFAULT 10000 CHECK (digital_txn_pct_bps BETWEEN 0 AND 10000),
    contract_notes_months_json JSONB NOT NULL DEFAULT '{}'::JSONB,
    updated_at                 TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (pan_entity_id, fy_label)
);

-- 4. Least-privilege RBAC grants and revokes (role-existence guarded)
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_tax_role') THEN
        GRANT SELECT, INSERT, UPDATE ON
            tax_advance_challans,
            tax_carry_forward_losses,
            tax_ais_tis_reconciliations,
            tax_fy_settings
            TO tf_tax_role;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_live_role') THEN
        GRANT SELECT, INSERT, UPDATE ON
            tax_advance_challans,
            tax_carry_forward_losses,
            tax_ais_tis_reconciliations,
            tax_fy_settings
            TO tf_live_role;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_paper_role') THEN
        REVOKE ALL ON
            tax_advance_challans,
            tax_carry_forward_losses,
            tax_ais_tis_reconciliations,
            tax_fy_settings
            FROM tf_paper_role;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_autofactory_role') THEN
        REVOKE ALL ON
            tax_advance_challans,
            tax_carry_forward_losses,
            tax_ais_tis_reconciliations,
            tax_fy_settings
            FROM tf_autofactory_role;
    END IF;
    IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_autofactory_ro') THEN
        REVOKE ALL ON
            tax_advance_challans,
            tax_carry_forward_losses,
            tax_ais_tis_reconciliations,
            tax_fy_settings
            FROM tf_autofactory_ro;
    END IF;
END $$;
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
DROP TABLE IF EXISTS tax_fy_settings;
DROP TABLE IF EXISTS tax_ais_tis_reconciliations;
DROP TABLE IF EXISTS tax_carry_forward_losses;
DROP TABLE IF EXISTS tax_advance_challans;

DROP TRIGGER IF EXISTS trg_tax_fy_snapshots_immutable ON tax_fy_snapshots;
DROP FUNCTION IF EXISTS tf_guard_tax_fy_snapshots_immutable();

ALTER TABLE tax_business_expenses DROP CONSTRAINT IF EXISTS chk_tax_business_expenses_status;
ALTER TABLE tax_business_expenses
    DROP COLUMN IF EXISTS status,
    DROP COLUMN IF EXISTS invoice_ref,
    DROP COLUMN IF EXISTS vendor_name;

ALTER TABLE tax_recon_diffs DROP CONSTRAINT IF EXISTS chk_tax_recon_diffs_res_action;
ALTER TABLE tax_recon_diffs
    DROP COLUMN IF EXISTS resolved_at,
    DROP COLUMN IF EXISTS resolution_action;

ALTER TABLE tax_fy_snapshots DROP CONSTRAINT IF EXISTS chk_tax_fy_snapshots_pack_size;
ALTER TABLE tax_fy_snapshots
    DROP COLUMN IF EXISTS pack_size_bytes,
    DROP COLUMN IF EXISTS amendment_reason,
    DROP COLUMN IF EXISTS itr_ack_number;

DROP INDEX IF EXISTS idx_tax_entities_code;
ALTER TABLE tax_entities DROP CONSTRAINT IF EXISTS chk_tax_entities_surcharge_bps;
ALTER TABLE tax_entities
    DROP COLUMN IF EXISTS taxpayer_surcharge_slab_bps,
    DROP COLUMN IF EXISTS opted_out_44ad_prior_5y,
    DROP COLUMN IF EXISTS openbao_secret_ref,
    DROP COLUMN IF EXISTS masked_pan,
    DROP COLUMN IF EXISTS entity_code;
                "#,
            )
            .await?;
        Ok(())
    }
}
