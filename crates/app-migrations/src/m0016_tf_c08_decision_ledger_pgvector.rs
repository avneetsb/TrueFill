//! m0016: C08 monthly-partitioned decision ledger (pgvector HNSW + zero-paise waterfall), trade actions, and post-exit outcomes (3 tables).

use sea_orm_migration::prelude::*;

/// DDL statement creating m0016 C08 monthly-partitioned ledger tables and local HNSW indexes.
pub const M0016_UP_SQL: &str = r#"
DO $$
DECLARE
    has_vec BOOLEAN := EXISTS (SELECT 1 FROM pg_available_extensions WHERE name = 'vector');
    base_m DATE := date_trunc('month', CURRENT_DATE)::date;
    m_start DATE;
    m_end DATE;
    suffix TEXT;
    i INT;
BEGIN
    IF has_vec THEN
        CREATE EXTENSION IF NOT EXISTS vector;
        CREATE TABLE IF NOT EXISTS decision_ledger (
            decision_id             UUID NOT NULL,
            signal_month            DATE NOT NULL DEFAULT date_trunc('month', now())::date,
            created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
            signal_ts_ns            BIGINT NOT NULL,
            closed_ts_ns            BIGINT,
            mode                    TEXT NOT NULL CHECK (mode IN ('LIVE', 'PAPER', 'SHADOW')),
            lifecycle_state         TEXT NOT NULL CHECK (lifecycle_state IN (
                'CAPTURED_PRE','SKIPPED_TRACKING','OPEN_TRACKING',
                'CLOSED_ATTRIBUTING','POST_EXIT_PENDING','HORIZON_COMPLETE','PACKED_FOR_RL'
            )),
            taken                   BOOLEAN NOT NULL,
            block_reason            TEXT NOT NULL,
            skip_count              INTEGER NOT NULL DEFAULT 1 CHECK (skip_count >= 1),
            skip_coalesce_key       TEXT,
            last_seen_ts_ns         BIGINT NOT NULL,
            strategy_id             TEXT NOT NULL,
            strategy_ir_hash        BYTEA NOT NULL CHECK (octet_length(strategy_ir_hash) = 32),
            broker_account_id       TEXT NOT NULL,
            instrument_key          BIGINT NOT NULL,
            instrument_id           TEXT NOT NULL,
            ml_model_hash           BYTEA CHECK (ml_model_hash IS NULL OR octet_length(ml_model_hash) = 32),
            cert_hash               BYTEA CHECK (cert_hash IS NULL OR octet_length(cert_hash) = 32),
            provenance_code         SMALLINT NOT NULL CHECK (provenance_code IN (1, 2, 3, 4)),
            currency_code           CHAR(3) NOT NULL DEFAULT 'INR',
            pre_snapshot_json       JSONB NOT NULL,
            setup_embedding         vector(64) NOT NULL,
            attribution_json        JSONB,
            base_signal_paise       BIGINT,
            regime_routing_paise    BIGINT,
            ml_entry_exit_paise     BIGINT,
            position_mgmt_paise     BIGINT,
            l5_slippage_paise       BIGINT,
            statutory_charges_paise BIGINT CHECK (statutory_charges_paise IS NULL OR statutory_charges_paise >= 0),
            net_pnl_paise           BIGINT,
            mae_bps                 INTEGER,
            mfe_bps                 INTEGER,
            operator_tags           TEXT[] NOT NULL DEFAULT '{}',
            operator_notes          TEXT NOT NULL DEFAULT '',
            attachments_json        JSONB NOT NULL DEFAULT '[]',
            PRIMARY KEY (decision_id, signal_month),
            CONSTRAINT chk_live_cert_present CHECK (mode <> 'LIVE' OR taken = false OR cert_hash IS NOT NULL),
            CONSTRAINT chk_waterfall_exact_zero CHECK (
                net_pnl_paise IS NULL OR (
                    base_signal_paise + regime_routing_paise + ml_entry_exit_paise
                    + position_mgmt_paise - l5_slippage_paise - statutory_charges_paise = net_pnl_paise
                )
            )
        ) PARTITION BY RANGE (signal_month);
    ELSE
        CREATE TABLE IF NOT EXISTS decision_ledger (
            decision_id             UUID NOT NULL,
            signal_month            DATE NOT NULL DEFAULT date_trunc('month', now())::date,
            created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
            signal_ts_ns            BIGINT NOT NULL,
            closed_ts_ns            BIGINT,
            mode                    TEXT NOT NULL CHECK (mode IN ('LIVE', 'PAPER', 'SHADOW')),
            lifecycle_state         TEXT NOT NULL CHECK (lifecycle_state IN (
                'CAPTURED_PRE','SKIPPED_TRACKING','OPEN_TRACKING',
                'CLOSED_ATTRIBUTING','POST_EXIT_PENDING','HORIZON_COMPLETE','PACKED_FOR_RL'
            )),
            taken                   BOOLEAN NOT NULL,
            block_reason            TEXT NOT NULL,
            skip_count              INTEGER NOT NULL DEFAULT 1 CHECK (skip_count >= 1),
            skip_coalesce_key       TEXT,
            last_seen_ts_ns         BIGINT NOT NULL,
            strategy_id             TEXT NOT NULL,
            strategy_ir_hash        BYTEA NOT NULL CHECK (octet_length(strategy_ir_hash) = 32),
            broker_account_id       TEXT NOT NULL,
            instrument_key          BIGINT NOT NULL,
            instrument_id           TEXT NOT NULL,
            ml_model_hash           BYTEA CHECK (ml_model_hash IS NULL OR octet_length(ml_model_hash) = 32),
            cert_hash               BYTEA CHECK (cert_hash IS NULL OR octet_length(cert_hash) = 32),
            provenance_code         SMALLINT NOT NULL CHECK (provenance_code IN (1, 2, 3, 4)),
            currency_code           CHAR(3) NOT NULL DEFAULT 'INR',
            pre_snapshot_json       JSONB NOT NULL,
            setup_embedding         REAL[] NOT NULL,
            attribution_json        JSONB,
            base_signal_paise       BIGINT,
            regime_routing_paise    BIGINT,
            ml_entry_exit_paise     BIGINT,
            position_mgmt_paise     BIGINT,
            l5_slippage_paise       BIGINT,
            statutory_charges_paise BIGINT CHECK (statutory_charges_paise IS NULL OR statutory_charges_paise >= 0),
            net_pnl_paise           BIGINT,
            mae_bps                 INTEGER,
            mfe_bps                 INTEGER,
            operator_tags           TEXT[] NOT NULL DEFAULT '{}',
            operator_notes          TEXT NOT NULL DEFAULT '',
            attachments_json        JSONB NOT NULL DEFAULT '[]',
            PRIMARY KEY (decision_id, signal_month),
            CONSTRAINT chk_live_cert_present CHECK (mode <> 'LIVE' OR taken = false OR cert_hash IS NOT NULL),
            CONSTRAINT chk_waterfall_exact_zero CHECK (
                net_pnl_paise IS NULL OR (
                    base_signal_paise + regime_routing_paise + ml_entry_exit_paise
                    + position_mgmt_paise - l5_slippage_paise - statutory_charges_paise = net_pnl_paise
                )
            )
        ) PARTITION BY RANGE (signal_month);
    END IF;

    CREATE TABLE IF NOT EXISTS trade_actions (
        action_id             UUID NOT NULL,
        action_month          DATE NOT NULL DEFAULT date_trunc('month', now())::date,
        decision_id           UUID NOT NULL,
        decision_month        DATE NOT NULL DEFAULT date_trunc('month', now())::date,
        seq_no                INTEGER NOT NULL CHECK (seq_no >= 1),
        ts_ns                 BIGINT NOT NULL,
        action_kind           TEXT NOT NULL CHECK (action_kind IN (
            'ENTRY_FILL','ADD_TRANCHE','SCALE_OUT','MOVE_STOP',
            'ROLL_UNTESTED','ROLL_TESTED','ROLL_EXPIRY',
            'CONVERT_FREE_SPREAD','DELTA_HEDGE','REJECTED',
            'FINAL_EXIT_FILL','EXTERNAL_MANUAL_FILL'
        )),
        broker_id             SMALLINT NOT NULL CHECK (broker_id IN (1, 2, 3, 255)),
        is_virtual_netting    BOOLEAN NOT NULL DEFAULT false,
        broker_tag            CHAR(18),
        broker_order_id       TEXT,
        client_order_id       CHAR(22),
        exchange_trade_id     TEXT,
        isin                  TEXT CHECK (isin IS NULL OR isin ~ '^IN[A-Z0-9]{10}$'),
        side                  SMALLINT NOT NULL CHECK (side IN (-1, 0, 1)),
        qty                   BIGINT NOT NULL,
        signal_mid_price_1e4  BIGINT NOT NULL,
        fill_price_1e4        BIGINT,
        shortfall_paise       BIGINT NOT NULL DEFAULT 0,
        statutory_fee_paise   BIGINT NOT NULL DEFAULT 0 CHECK (statutory_fee_paise >= 0),
        charge_breakdown_json JSONB NOT NULL DEFAULT '{}',
        rtt_latency_us        INTEGER NOT NULL DEFAULT 0 CHECK (rtt_latency_us >= 0),
        payload_json          JSONB NOT NULL DEFAULT '{}',
        PRIMARY KEY (action_id, action_month),
        FOREIGN KEY (decision_id, decision_month) REFERENCES decision_ledger(decision_id, signal_month),
        UNIQUE (decision_id, seq_no, action_month)
    ) PARTITION BY RANGE (action_month);

    FOR i IN -1..3 LOOP
        m_start := (base_m + make_interval(months => i))::date;
        m_end := (base_m + make_interval(months => i + 1))::date;
        suffix := to_char(m_start, '"y"YYYY"m"MM');
        EXECUTE format(
            'CREATE TABLE IF NOT EXISTS %I PARTITION OF decision_ledger FOR VALUES FROM (%L) TO (%L)',
            'decision_ledger_' || suffix, m_start, m_end
        );
        EXECUTE format(
            'CREATE TABLE IF NOT EXISTS %I PARTITION OF trade_actions FOR VALUES FROM (%L) TO (%L)',
            'trade_actions_' || suffix, m_start, m_end
        );
        IF has_vec THEN
            EXECUTE format(
                'CREATE INDEX IF NOT EXISTS %I ON %I USING hnsw (setup_embedding vector_cosine_ops) WITH (m = 16, ef_construction = 64)',
                'idx_decision_ledger_setup_hnsw_' || suffix, 'decision_ledger_' || suffix
            );
        END IF;
    END LOOP;

    CREATE TABLE IF NOT EXISTS decision_ledger_default PARTITION OF decision_ledger DEFAULT;
    CREATE TABLE IF NOT EXISTS trade_actions_default PARTITION OF trade_actions DEFAULT;
    IF has_vec THEN
        CREATE INDEX IF NOT EXISTS idx_decision_ledger_setup_hnsw_default
            ON decision_ledger_default USING hnsw (setup_embedding vector_cosine_ops)
            WITH (m = 16, ef_construction = 64);
    END IF;
END $$;

CREATE INDEX IF NOT EXISTS idx_decision_ledger_strategy_ts
    ON decision_ledger (strategy_id, signal_ts_ns DESC);

CREATE INDEX IF NOT EXISTS idx_decision_ledger_mode_closed
    ON decision_ledger (mode, closed_ts_ns DESC) WHERE taken = true;

CREATE UNIQUE INDEX IF NOT EXISTS idx_decision_ledger_skip_coalesce
    ON decision_ledger (skip_coalesce_key, signal_month)
    WHERE taken = false AND skip_coalesce_key IS NOT NULL;

CREATE TABLE IF NOT EXISTS post_exit_outcomes (
    decision_id            UUID NOT NULL,
    decision_month         DATE NOT NULL DEFAULT date_trunc('month', now())::date,
    horizon                TEXT NOT NULL CHECK (horizon IN ('+5m','+15m','+1h','EOD','+1d','EXPIRY')),
    horizon_end_ts_ns      BIGINT NOT NULL,
    truncation_flag        TEXT NOT NULL DEFAULT 'NONE' CHECK (truncation_flag IN ('NONE','TRUNCATED_AT_EXPIRY','PERP_5D_CAP','SESSION_CLOSE_CAP')),
    coverage_pct           REAL NOT NULL CHECK (coverage_pct >= 0.0 AND coverage_pct <= 100.0),
    provenance_mask        SMALLINT NOT NULL,
    exit_regret_paise      BIGINT NOT NULL CHECK (exit_regret_paise >= 0),
    saved_dd_paise         BIGINT NOT NULL CHECK (saved_dd_paise >= 0),
    alt_action_scores_json JSONB NOT NULL,
    evaluated_at           TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (decision_id, horizon),
    FOREIGN KEY (decision_id, decision_month) REFERENCES decision_ledger(decision_id, signal_month)
);
"#;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(M0016_UP_SQL)
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(M0016_DOWN_SQL)
            .await?;
        Ok(())
    }
}

/// Reversible down DDL dropping m0016 child tables before partitioned parents.
pub const M0016_DOWN_SQL: &str = r#"
DROP TABLE IF EXISTS post_exit_outcomes;
DROP TABLE IF EXISTS trade_actions CASCADE;
DROP TABLE IF EXISTS decision_ledger CASCADE;
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn m0016_partitions_and_hnsw() {
        for required in [
            "CREATE EXTENSION IF NOT EXISTS vector",
            "CREATE TABLE IF NOT EXISTS decision_ledger",
            "PARTITION BY RANGE (signal_month)",
            "setup_embedding         vector(64) NOT NULL",
            "chk_live_cert_present",
            "chk_waterfall_exact_zero",
            "CREATE TABLE IF NOT EXISTS trade_actions",
            "PARTITION BY RANGE (action_month)",
            "decision_ledger_default PARTITION OF decision_ledger DEFAULT",
            "trade_actions_default PARTITION OF trade_actions DEFAULT",
            "USING hnsw (setup_embedding vector_cosine_ops) WITH (m = 16, ef_construction = 64)",
            "idx_decision_ledger_skip_coalesce",
            "CREATE TABLE IF NOT EXISTS post_exit_outcomes",
        ] {
            assert!(
                M0016_UP_SQL.contains(required),
                "m0016 UP SQL missing required clause: {required}"
            );
        }

        let peo_pos = M0016_DOWN_SQL
            .find("DROP TABLE IF EXISTS post_exit_outcomes")
            .unwrap_or(usize::MAX);
        let ta_pos = M0016_DOWN_SQL
            .find("DROP TABLE IF EXISTS trade_actions")
            .unwrap_or(usize::MAX);
        let dl_pos = M0016_DOWN_SQL
            .find("DROP TABLE IF EXISTS decision_ledger")
            .unwrap_or(usize::MAX);
        assert!(peo_pos < ta_pos && ta_pos < dl_pos);
    }
}
