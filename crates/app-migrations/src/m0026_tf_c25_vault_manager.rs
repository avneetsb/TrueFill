//! m0026: C25 OpenBao Secret Vault Control Center non-secret metadata tables (3 tables, < 1.5 MB/yr).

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
CREATE TABLE IF NOT EXISTS vault_secret_catalog_meta (
    secret_id              TEXT PRIMARY KEY,
    domain                 TEXT NOT NULL CHECK (domain IN ('broker', 'alerting', 'backup', 'internal', 'tls')),
    display_name           TEXT NOT NULL,
    openbao_path           TEXT NOT NULL UNIQUE,
    kv_version             INT NOT NULL DEFAULT 0 CHECK (kv_version >= 0),
    masked_preview         TEXT NOT NULL DEFAULT '' CHECK (char_length(masked_preview) <= 16),
    fingerprint_hmac       TEXT NOT NULL DEFAULT '',
    rotation_interval_days INT NOT NULL DEFAULT 90 CHECK (rotation_interval_days BETWEEN 7 AND 365),
    last_rotated_at        TIMESTAMPTZ,
    last_tested_at         TIMESTAMPTZ,
    last_test_status       TEXT NOT NULL DEFAULT 'UNCONFIGURED',
    is_configured          BOOLEAN NOT NULL DEFAULT FALSE,
    updated_at             TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS vault_lifecycle_events (
    event_id         BIGSERIAL PRIMARY KEY,
    action           TEXT NOT NULL,
    secret_id        TEXT REFERENCES vault_secret_catalog_meta(secret_id) ON DELETE SET NULL,
    actor_session_id UUID,
    result_code      TEXT NOT NULL,
    detail_redacted  TEXT NOT NULL DEFAULT '',
    created_at       TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_vault_lifecycle_events_created_at
    ON vault_lifecycle_events (created_at DESC);

CREATE TABLE IF NOT EXISTS vault_snapshot_runs (
    snapshot_id    UUID PRIMARY KEY,
    storage_target TEXT NOT NULL CHECK (storage_target IN ('usb_vault', 'local_staging')),
    file_name      TEXT NOT NULL UNIQUE,
    size_bytes     BIGINT NOT NULL CHECK (size_bytes >= 0),
    blake3_hex     TEXT NOT NULL CHECK (char_length(blake3_hex) = 64),
    cipher_algo    TEXT NOT NULL DEFAULT 'xchacha20poly1305',
    verified_at    TIMESTAMPTZ,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    pruned_at      TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_vault_snapshot_runs_created_at
    ON vault_snapshot_runs (created_at DESC);

-- Pre-seed 5-domain secret checklist rows (zero secret material; Not Configured initially)
INSERT INTO vault_secret_catalog_meta
    (secret_id, domain, display_name, openbao_path, rotation_interval_days, last_test_status, is_configured)
VALUES
    ('broker_dhan', 'broker', 'Dhan F&O Primary API Credentials', 'secret/data/truefill/brokers/dhan', 90, 'UNCONFIGURED', FALSE),
    ('broker_zerodha', 'broker', 'Zerodha Kite Equity API Credentials', 'secret/data/truefill/brokers/zerodha', 90, 'UNCONFIGURED', FALSE),
    ('broker_fyers', 'broker', 'Fyers Failover & MCX API Credentials', 'secret/data/truefill/brokers/fyers', 90, 'UNCONFIGURED', FALSE),
    ('alert_telegram', 'alerting', 'Telegram Bot Notification Token', 'secret/data/truefill/alerting/telegram', 180, 'UNCONFIGURED', FALSE),
    ('alert_smtp', 'alerting', 'SMTP Email Relay Credentials', 'secret/data/truefill/alerting/smtp', 180, 'UNCONFIGURED', FALSE),
    ('backup_rclone', 'backup', 'rclone Crypt Offsite Passphrase', 'secret/data/truefill/backup/rclone_crypt', 180, 'UNCONFIGURED', FALSE),
    ('internal_auth_signing', 'internal', 'Operator Auth Signing Master Key', 'secret/data/truefill/internal/auth_signing', 180, 'UNCONFIGURED', FALSE),
    ('tls_transit_signer', 'tls', 'Ed25519 Promotion Transit & TLS Key', 'secret/data/truefill/tls/transit_signer', 180, 'UNCONFIGURED', FALSE)
ON CONFLICT (secret_id) DO NOTHING;

DO $$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_live_rw') THEN
        CREATE ROLE tf_live_rw NOLOGIN;
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_paper_rw') THEN
        CREATE ROLE tf_paper_rw NOLOGIN;
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_autofactory_ro') THEN
        CREATE ROLE tf_autofactory_ro NOLOGIN;
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'tf_research_ro') THEN
        CREATE ROLE tf_research_ro NOLOGIN;
    END IF;
END $$;

GRANT SELECT, INSERT, UPDATE ON vault_secret_catalog_meta, vault_snapshot_runs TO tf_live_rw, tf_live_role;
GRANT SELECT, INSERT ON vault_lifecycle_events TO tf_live_rw, tf_live_role;
REVOKE UPDATE, DELETE ON vault_lifecycle_events FROM PUBLIC, tf_live_rw, tf_live_role, tf_paper_rw, tf_paper_role;

GRANT SELECT ON vault_secret_catalog_meta TO tf_paper_rw, tf_paper_role;
REVOKE ALL ON vault_lifecycle_events, vault_snapshot_runs FROM tf_paper_rw, tf_paper_role;

REVOKE ALL ON vault_secret_catalog_meta, vault_lifecycle_events, vault_snapshot_runs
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
DROP TABLE IF EXISTS vault_snapshot_runs;
DROP TABLE IF EXISTS vault_lifecycle_events;
DROP TABLE IF EXISTS vault_secret_catalog_meta;
"#,
            )
            .await?;
        Ok(())
    }
}
