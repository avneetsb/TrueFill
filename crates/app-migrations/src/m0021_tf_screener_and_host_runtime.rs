//! m0021: dynamic universe screener, tier budgets, host runtime profiles, and singleton fenced session lock (6 tables).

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
CREATE TABLE IF NOT EXISTS screener_runs (
    run_id                 UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    run_kind               TEXT NOT NULL CHECK (run_kind IN ('DAILY_EOD','WEEKLY_REBALANCE','MANUAL_DRY_RUN','EMERGENCY_DISK_SQUEEZE')),
    as_of_date             DATE NOT NULL,
    rules_snapshot_hash    BYTEA NOT NULL CHECK (octet_length(rules_snapshot_hash) = 32),
    lakehouse_snapshot_hash      BYTEA NOT NULL CHECK (octet_length(lakehouse_snapshot_hash) = 32),
    policy_version     INTEGER NOT NULL CHECK (policy_version >= 1),
    deployable_cap_paise   BIGINT NOT NULL CHECK (deployable_cap_paise > 0),
    macro_regime       TEXT NOT NULL DEFAULT 'NEUTRAL_BOOTSTRAP',
    universe_snapshot_hash BYTEA NOT NULL UNIQUE CHECK (octet_length(universe_snapshot_hash) = 32),
    candidates_evaluated   INTEGER NOT NULL CHECK (candidates_evaluated >= 0),
    disqualified_count     INTEGER NOT NULL CHECK (disqualified_count >= 0),
    tier_a_count           INTEGER NOT NULL CHECK (tier_a_count >= 0),
    tier_b_count           INTEGER NOT NULL CHECK (tier_b_count >= 0),
    tier_c_count           INTEGER NOT NULL CHECK (tier_c_count >= 0),
    pinned_kept_count      INTEGER NOT NULL DEFAULT 0 CHECK (pinned_kept_count >= 0),
    est_daily_bytes        BIGINT NOT NULL CHECK (est_daily_bytes >= 0),
    status                 TEXT NOT NULL CHECK (status IN ('COMPLETED','FALLBACK_PRIOR','FAILED')),
    duration_ms            INTEGER NOT NULL CHECK (duration_ms >= 0),
    created_at             TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_screener_runs_date_kind
    ON screener_runs (as_of_date DESC, run_kind);

CREATE TABLE IF NOT EXISTS screener_scores (
    run_id                  UUID NOT NULL REFERENCES screener_runs(run_id) ON DELETE CASCADE,
    underlying              TEXT NOT NULL,
    exchange                TEXT NOT NULL CHECK (exchange IN ('NSE','BSE','MCX')),
    segment_class           TEXT NOT NULL CHECK (segment_class IN ('CORE_INDEX','NSE_STOCK_EQ_FNO','MCX_COMMODITY','CASH_EQUITY_ONLY')),
    sector_code             TEXT NOT NULL DEFAULT 'UNKNOWN',
    eligible                BOOLEAN NOT NULL,
    disqualify_reason       TEXT CHECK (disqualify_reason IS NULL OR disqualify_reason IN (
        'ASM_STAGE_ACTIVE','GSM_ACTIVE','ESM_ACTIVE','T2T_SEGMENT',
        'CHRONIC_MWPL_BAN_60D','SINGLE_LOT_MARGIN_CAP_EXCEEDED',
        'LOW_MEDIAN_TURNOVER_20D','WIDE_MEDIAN_SPREAD_20D',
        'THIN_L5_DEPTH_WITHIN_10BPS','UNRESOLVED_CORP_ACTION_GAP',
        'INSUFFICIENT_HISTORY','MANUAL_EXCLUDE'
    )),
    s_liq_bps               INTEGER NOT NULL DEFAULT 0 CHECK (s_liq_bps BETWEEN 0 AND 10000),
    s_spread_l5_bps         INTEGER NOT NULL DEFAULT 0 CHECK (s_spread_l5_bps BETWEEN 0 AND 10000),
    s_vol_trad_bps          INTEGER NOT NULL DEFAULT 0 CHECK (s_vol_trad_bps BETWEEN 0 AND 10000),
    s_opt_chain_bps         INTEGER NOT NULL DEFAULT 0 CHECK (s_opt_chain_bps BETWEEN 0 AND 10000),
    s_cap_fit_bps           INTEGER NOT NULL DEFAULT 0 CHECK (s_cap_fit_bps BETWEEN 0 AND 10000),
    s_regime_fit_bps        INTEGER NOT NULL DEFAULT 0 CHECK (s_regime_fit_bps BETWEEN 0 AND 10000),
    s_edge_probe_bps        INTEGER NOT NULL DEFAULT 0 CHECK (s_edge_probe_bps BETWEEN 0 AND 10000),
    total_score_bps         INTEGER NOT NULL DEFAULT 0 CHECK (total_score_bps BETWEEN 0 AND 10000),
    tiebreak_hash           BYTEA NOT NULL CHECK (octet_length(tiebreak_hash) = 32),
    rank_in_segment         INTEGER CHECK (rank_in_segment IS NULL OR rank_in_segment >= 1),
    median_turnover_paise   BIGINT NOT NULL DEFAULT 0 CHECK (median_turnover_paise >= 0),
    median_spread_bps       INTEGER NOT NULL DEFAULT 0 CHECK (median_spread_bps >= 0),
    single_lot_margin_paise BIGINT NOT NULL DEFAULT 0 CHECK (single_lot_margin_paise >= 0),
    mwpl_ban_days_60d       SMALLINT NOT NULL DEFAULT 0 CHECK (mwpl_ban_days_60d >= 0),
    assigned_tier           TEXT CHECK (assigned_tier IS NULL OR assigned_tier IN ('TIER_A_FULL_L5','TIER_B_1S_L1','TIER_C_1M_BARS')),
    PRIMARY KEY (run_id, exchange, underlying)
);

CREATE INDEX IF NOT EXISTS idx_screener_scores_rank
    ON screener_scores (run_id, eligible, total_score_bps DESC, tiebreak_hash ASC);

CREATE INDEX IF NOT EXISTS idx_screener_scores_sector
    ON screener_scores (run_id, sector_code) WHERE eligible = true;

CREATE TABLE IF NOT EXISTS active_universe_members (
    exchange                    TEXT NOT NULL CHECK (exchange IN ('NSE','BSE','MCX')),
    underlying                  TEXT NOT NULL,
    segment_class               TEXT NOT NULL CHECK (segment_class IN ('CORE_INDEX','NSE_STOCK_EQ_FNO','MCX_COMMODITY','CASH_EQUITY_ONLY')),
    tier                        TEXT NOT NULL CHECK (tier IN ('TIER_A_FULL_L5','TIER_B_1S_L1','TIER_C_1M_BARS')),
    atm_wings                   SMALLINT NOT NULL CHECK (atm_wings BETWEEN 0 AND 16),
    promoted_via                TEXT NOT NULL CHECK (promoted_via IN ('CORE_RESERVE','SCORE_PROMOTION','OPERATOR_PIN','INTRADAY_VOL_SHOCK')),
    latest_score_bps            INTEGER NOT NULL CHECK (latest_score_bps BETWEEN 0 AND 10000),
    consecutive_below_exit_days SMALLINT NOT NULL DEFAULT 0 CHECK (consecutive_below_exit_days >= 0),
    pinned_reason               TEXT CHECK (pinned_reason IS NULL OR pinned_reason IN ('OPEN_POSITION','ACTIVE_CERT','PAPER_SHADOW','OPERATOR_PIN')),
    pending_demotion            BOOLEAN NOT NULL DEFAULT false,
    manual_excluded             BOOLEAN NOT NULL DEFAULT false,
    override_actor              TEXT,
    override_reason             TEXT,
    est_daily_bytes             BIGINT NOT NULL DEFAULT 0 CHECK (est_daily_bytes >= 0),
    entered_tier_at             TIMESTAMPTZ NOT NULL DEFAULT now(),
    last_run_id                 UUID NOT NULL REFERENCES screener_runs(run_id),
    updated_at                  TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (exchange, underlying),
    CONSTRAINT chk_pin_cannot_silently_drop CHECK (
        NOT (pending_demotion = true AND pinned_reason IS NULL AND manual_excluded = false)
    )
);

CREATE INDEX IF NOT EXISTS idx_active_universe_tier
    ON active_universe_members (tier, pending_demotion);

CREATE TABLE IF NOT EXISTS screener_tier_budgets (
    budget_tier_code       TEXT PRIMARY KEY CHECK (budget_tier_code IN ('COMPACT_256G','STANDARD_512G','LARGE_1T_PLUS')),
    tier_a_max_underlyings SMALLINT NOT NULL CHECK (tier_a_max_underlyings BETWEEN 4 AND 50),
    tier_a_max_stocks      SMALLINT NOT NULL CHECK (tier_a_max_stocks BETWEEN 0 AND 35),
    tier_a_max_mcx         SMALLINT NOT NULL CHECK (tier_a_max_mcx BETWEEN 0 AND 12),
    tier_a_atm_wings       SMALLINT NOT NULL CHECK (tier_a_atm_wings BETWEEN 4 AND 16),
    tier_b_max_underlyings SMALLINT NOT NULL CHECK (tier_b_max_underlyings BETWEEN 10 AND 150),
    tier_b_atm_wings       SMALLINT NOT NULL CHECK (tier_b_atm_wings BETWEEN 2 AND 8),
    tier_c_max_symbols     SMALLINT NOT NULL CHECK (tier_c_max_symbols BETWEEN 100 AND 2500),
    daily_silver_cap_mb    INTEGER NOT NULL CHECK (daily_silver_cap_mb BETWEEN 60 AND 1000),
    local_bronze_days      SMALLINT NOT NULL CHECK (local_bronze_days BETWEEN 3 AND 90),
    pg_cold_offload_days   SMALLINT NOT NULL CHECK (pg_cold_offload_days BETWEEN 30 AND 730),
    max_total_disk_gb      INTEGER NOT NULL CHECK (max_total_disk_gb BETWEEN 80 AND 2000),
    updated_at             TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS host_runtime_profiles (
    host_fingerprint_hash  TEXT PRIMARY KEY,
    display_name           TEXT NOT NULL,
    os_name                TEXT NOT NULL,
    arch_name              TEXT NOT NULL,
    budget_tier_code       TEXT NOT NULL REFERENCES screener_tier_budgets(budget_tier_code),
    role_mode              TEXT NOT NULL CHECK (role_mode IN ('ACTIVE_LIVE','OFFLINE_STANDBY','RETIRED')),
    total_ram_gb           SMALLINT NOT NULL CHECK (total_ram_gb >= 8),
    p_cores                SMALLINT NOT NULL DEFAULT 0,
    e_cores                SMALLINT NOT NULL DEFAULT 0,
    vcpus                  SMALLINT NOT NULL CHECK (vcpus >= 1),
    usable_free_disk_gb    INTEGER NOT NULL CHECK (usable_free_disk_gb >= 64),
    active_disk_cap_gb     INTEGER NOT NULL CHECK (active_disk_cap_gb >= 32),
    docker_mem_cap_mb      INTEGER NOT NULL CHECK (docker_mem_cap_mb >= 3072),
    has_metal_gpu          BOOLEAN NOT NULL DEFAULT false,
    ollama_enabled         BOOLEAN NOT NULL DEFAULT false,
    is_battery_powered     BOOLEAN NOT NULL DEFAULT false,
    is_fanless_laptop      BOOLEAN NOT NULL DEFAULT false,
    thermal_duty_pct       SMALLINT NOT NULL CHECK (thermal_duty_pct BETWEEN 40 AND 100),
    metal_mem_cap_pct      SMALLINT NOT NULL CHECK (metal_mem_cap_pct BETWEEN 0 AND 70),
    registry_memo_cap_gib       SMALLINT NOT NULL CHECK (registry_memo_cap_gib BETWEEN 2 AND 16),
    egress_proxy_profile   TEXT NOT NULL DEFAULT 'ISP_STATIC_IP',
    archive_remote_profile TEXT NOT NULL DEFAULT 'usb_vault_crypt',
    last_free_ssd_gb       INTEGER,
    last_seen_at           TIMESTAMPTZ NOT NULL DEFAULT now(),
    created_at             TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS host_session_locks (
    lock_id               SMALLINT PRIMARY KEY CHECK (lock_id = 1),
    host_fingerprint_hash TEXT NOT NULL REFERENCES host_runtime_profiles(host_fingerprint_hash),
    lock_epoch            BIGINT NOT NULL CHECK (lock_epoch >= 1),
    lock_state            TEXT NOT NULL CHECK (lock_state IN ('ACTIVE','EXPORTING','RELEASED')),
    last_wal_seq          BIGINT NOT NULL DEFAULT 0 CHECK (last_wal_seq >= 0),
    last_wal_blake3       BYTEA NOT NULL CHECK (octet_length(last_wal_blake3) = 32),
    acquired_at           TIMESTAMPTZ NOT NULL DEFAULT now(),
    heartbeat_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at            TIMESTAMPTZ NOT NULL
);

GRANT SELECT, INSERT, UPDATE ON screener_runs, screener_scores, active_universe_members,
    screener_tier_budgets, host_runtime_profiles, host_session_locks TO tf_live_role;
GRANT SELECT ON screener_runs, screener_scores, active_universe_members,
    screener_tier_budgets, host_runtime_profiles, host_session_locks TO tf_paper_role;
GRANT SELECT ON screener_runs, screener_scores, active_universe_members,
    screener_tier_budgets, host_runtime_profiles TO tf_autofactory_role;
REVOKE INSERT, UPDATE, DELETE ON screener_runs, screener_scores, active_universe_members,
    host_session_locks FROM tf_autofactory_role;
REVOKE ALL ON screener_runs, screener_scores, active_universe_members,
    screener_tier_budgets, host_runtime_profiles, host_session_locks FROM tf_tax_role;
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
REVOKE ALL ON host_session_locks, host_runtime_profiles, screener_tier_budgets,
    active_universe_members, screener_scores, screener_runs
    FROM tf_live_role, tf_paper_role, tf_autofactory_role, tf_tax_role;
DROP TABLE IF EXISTS host_session_locks;
DROP TABLE IF EXISTS host_runtime_profiles;
DROP TABLE IF EXISTS screener_tier_budgets;
DROP TABLE IF EXISTS active_universe_members;
DROP TABLE IF EXISTS screener_scores;
DROP TABLE IF EXISTS screener_runs;
                "#,
            )
            .await?;
        Ok(())
    }
}
