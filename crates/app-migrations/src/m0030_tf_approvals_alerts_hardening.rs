//! m0030: Approvals & Alerts hardening — additive notification/route columns plus durable
//! `oms_approval_queue`, append-only `approval_decision_audit` (immutable trigger), and
//! `inbound_webhook_receipts` tables (3 new tables, strictly integer money, least-privilege RBAC).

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
-- Additive columns on m0010 notifications
ALTER TABLE notifications
    ADD COLUMN IF NOT EXISTS muted BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN IF NOT EXISTS broker_channel TEXT NOT NULL DEFAULT 'All Brokers',
    ADD COLUMN IF NOT EXISTS plain_category TEXT NOT NULL DEFAULT 'HEADS_UP'
        CHECK (plain_category IN ('URGENT','ACTION_NEEDED','HEADS_UP','DAILY_SUMMARY'));

-- Additive columns on m0010 notification_routes
ALTER TABLE notification_routes
    ADD COLUMN IF NOT EXISTS rule_key TEXT,
    ADD COLUMN IF NOT EXISTS display_name TEXT NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS description TEXT NOT NULL DEFAULT '',
    ADD COLUMN IF NOT EXISTS bypass_quiet_hours BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN IF NOT EXISTS quiet_hours_start_ist TEXT NOT NULL DEFAULT '23:30',
    ADD COLUMN IF NOT EXISTS quiet_hours_end_ist TEXT NOT NULL DEFAULT '08:15';

-- Durable Semi-Auto OMS Approval Queue (strictly integer paise / 1e-4 INR / bps)
CREATE TABLE IF NOT EXISTS oms_approval_queue (
    order_id               TEXT PRIMARY KEY,
    mode                   TEXT NOT NULL CHECK (mode IN ('LIVE','PAPER')),
    strategy_id            INTEGER NOT NULL,
    strategy_name          TEXT NOT NULL,
    broker_id              SMALLINT NOT NULL CHECK (broker_id IN (1,2,3,255)),
    broker_label           TEXT NOT NULL,
    symbol                 TEXT NOT NULL,
    side                   TEXT NOT NULL CHECK (side IN ('BUY','SELL')),
    qty                    INTEGER NOT NULL CHECK (qty > 0),
    original_qty           INTEGER NOT NULL CHECK (original_qty >= qty),
    lot_size               INTEGER NOT NULL DEFAULT 1 CHECK (lot_size >= 1),
    limit_price_1e4        BIGINT NOT NULL CHECK (limit_price_1e4 >= 0),
    fresh_price_1e4        BIGINT NOT NULL DEFAULT 0,
    intent                 TEXT NOT NULL CHECK (intent IN ('OPENING','SCALE_IN','RISK_REDUCING','EMERGENCY_FLATTEN')),
    max_loss_paise         BIGINT NOT NULL DEFAULT 0,
    max_gain_paise         BIGINT NOT NULL DEFAULT 0,
    required_capital_paise BIGINT NOT NULL DEFAULT 0,
    auto_stop_loss_paise   BIGINT NOT NULL DEFAULT 0,
    est_fees_stt_paise     BIGINT NOT NULL DEFAULT 0,
    est_slippage_bps       INTEGER NOT NULL DEFAULT 0,
    breakeven_range        TEXT NOT NULL DEFAULT '',
    plain_explainer        TEXT NOT NULL DEFAULT '',
    safety_checks_passed   SMALLINT NOT NULL DEFAULT 11,
    safety_checks_total    SMALLINT NOT NULL DEFAULT 11,
    conviction_pct         SMALLINT NOT NULL DEFAULT 80 CHECK (conviction_pct BETWEEN 0 AND 100),
    ttl_secs               INTEGER NOT NULL DEFAULT 120 CHECK (ttl_secs > 0),
    status                 TEXT NOT NULL CHECK (status IN ('PENDING_APPROVAL','APPROVED','REDUCED','REJECTED','EXPIRED','DISMISSED')),
    decision_reason        TEXT,
    decided_at             TIMESTAMPTZ,
    created_ts_ns          BIGINT NOT NULL,
    updated_at             TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Tamper-evident append-only approval & governance decision audit log
CREATE TABLE IF NOT EXISTS approval_decision_audit (
    audit_id            UUID PRIMARY KEY,
    action_label        TEXT NOT NULL,
    target_label        TEXT NOT NULL,
    outcome             TEXT NOT NULL CHECK (outcome IN ('APPROVED','REDUCED','REJECTED','EXPIRED','APPLIED','RETIRED','LOCKED','BLOCKED')),
    verification_method TEXT NOT NULL,
    actor               TEXT NOT NULL,
    mode                TEXT NOT NULL DEFAULT 'LIVE',
    entity_id           TEXT NOT NULL,
    impact_paise        BIGINT,
    reason_redacted     TEXT NOT NULL DEFAULT '',
    prev_sha256         TEXT NOT NULL,
    entry_sha256        TEXT NOT NULL,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE OR REPLACE FUNCTION tf_forbid_approval_decision_audit_mutation() RETURNS trigger AS $$
BEGIN
    RAISE EXCEPTION 'approval_decision_audit is strictly append-only';
END;
$$ LANGUAGE plpgsql;

DROP TRIGGER IF EXISTS trg_approval_decision_audit_immutable ON approval_decision_audit;
CREATE TRIGGER trg_approval_decision_audit_immutable
    BEFORE UPDATE OR DELETE ON approval_decision_audit
    FOR EACH ROW EXECUTE FUNCTION tf_forbid_approval_decision_audit_mutation();

-- Durable HMAC-verified inbound webhook delivery receipt log
CREATE TABLE IF NOT EXISTS inbound_webhook_receipts (
    receipt_id       UUID PRIMARY KEY,
    source           TEXT NOT NULL,
    delivery_id      TEXT,
    hmac_verified    BOOLEAN NOT NULL,
    http_status      SMALLINT NOT NULL,
    outcome          TEXT NOT NULL CHECK (outcome IN ('HMAC_OK','AUTO_SKIPPED','BLOCKED_401','BLOCKED_SEGMENT','REPLAY_409','BLOCKED_POLICY')),
    payload_sha256   TEXT NOT NULL,
    summary_redacted TEXT NOT NULL,
    blocked_reason   TEXT,
    broker_rule_note TEXT,
    received_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- Targeted operational indexes
CREATE INDEX IF NOT EXISTS idx_oms_approval_queue_mode_status_created
    ON oms_approval_queue (mode, status, created_ts_ns DESC);
CREATE INDEX IF NOT EXISTS idx_approval_decision_audit_created
    ON approval_decision_audit (created_at DESC);
CREATE INDEX IF NOT EXISTS idx_inbound_webhook_receipts_received_source
    ON inbound_webhook_receipts (received_at DESC, source);
CREATE INDEX IF NOT EXISTS idx_notifications_muted_acked_emitted
    ON notifications (muted, acked_at, emitted_at DESC);

-- Idempotent least-privilege SQL roles (preserving m0020 & m0025 role naming)
DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_live_rw') THEN
        CREATE ROLE tf_live_rw NOLOGIN;
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_live_role') THEN
        CREATE ROLE tf_live_role NOLOGIN;
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_paper_rw') THEN
        CREATE ROLE tf_paper_rw NOLOGIN;
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_paper_role') THEN
        CREATE ROLE tf_paper_role NOLOGIN;
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_autofactory_ro') THEN
        CREATE ROLE tf_autofactory_ro NOLOGIN;
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_autofactory_role') THEN
        CREATE ROLE tf_autofactory_role NOLOGIN;
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_research_ro') THEN
        CREATE ROLE tf_research_ro NOLOGIN;
    END IF;
END $$;

GRANT SELECT, INSERT, UPDATE ON oms_approval_queue, inbound_webhook_receipts
    TO tf_live_rw, tf_live_role;
GRANT SELECT, INSERT ON approval_decision_audit
    TO tf_live_rw, tf_live_role;
REVOKE UPDATE, DELETE ON approval_decision_audit
    FROM tf_live_rw, tf_live_role, tf_paper_rw, tf_paper_role;
REVOKE ALL ON oms_approval_queue, approval_decision_audit, inbound_webhook_receipts
    FROM tf_autofactory_ro, tf_autofactory_role, tf_research_ro;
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
DROP TRIGGER IF EXISTS trg_approval_decision_audit_immutable ON approval_decision_audit;
DROP FUNCTION IF EXISTS tf_forbid_approval_decision_audit_mutation();

DROP INDEX IF EXISTS idx_notifications_muted_acked_emitted;
DROP INDEX IF EXISTS idx_inbound_webhook_receipts_received_source;
DROP INDEX IF EXISTS idx_approval_decision_audit_created;
DROP INDEX IF EXISTS idx_oms_approval_queue_mode_status_created;

DROP TABLE IF EXISTS inbound_webhook_receipts;
DROP TABLE IF EXISTS approval_decision_audit;
DROP TABLE IF EXISTS oms_approval_queue;

ALTER TABLE notification_routes
    DROP COLUMN IF EXISTS quiet_hours_end_ist,
    DROP COLUMN IF EXISTS quiet_hours_start_ist,
    DROP COLUMN IF EXISTS bypass_quiet_hours,
    DROP COLUMN IF EXISTS description,
    DROP COLUMN IF EXISTS display_name,
    DROP COLUMN IF EXISTS rule_key;

ALTER TABLE notifications
    DROP COLUMN IF EXISTS plain_category,
    DROP COLUMN IF EXISTS broker_channel,
    DROP COLUMN IF EXISTS muted;
                "#,
            )
            .await?;
        Ok(())
    }
}
