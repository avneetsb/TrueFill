//! Durable PostgreSQL 17 repository backing Broker Integration Hub (`m0008` + `m0025` + `m0033`).
//!
//! Zero plaintext secrets, TOTP seeds, or OAuth tokens are ever stored or returned by this module.
//! All queries use strictly parameterized `app_pools::sea_orm::Statement::from_sql_and_values`.

use std::collections::BTreeMap;

use app_core::{AppError, AppResult};
use app_pools::DbPool;
use app_pools::sea_orm::{ConnectionTrait, Statement, Value};
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::hub::types::{
    BrokerAuditEventDto, BrokerExecutionMode, BrokerProbeReportDto, EgressIpCheckDto,
    ProbeCheckItem,
};

/// Canonical deterministic UUIDs for TrueFill's 3 segment-locked Indian brokers.
pub const DHAN_ACCOUNT_ID: &str = "01960000-0000-7000-8000-000000000101";
/// Canonical Zerodha Kite account UUID.
pub const ZERODHA_ACCOUNT_ID: &str = "01960000-0000-7000-8000-000000000102";
/// Canonical Fyers account UUID.
pub const FYERS_ACCOUNT_ID: &str = "01960000-0000-7000-8000-000000000103";

/// Non-secret persisted row mirroring `broker_accounts` (`m0008` + `m0025` + `m0033`).
#[derive(Clone, Debug)]
pub struct PersistedBrokerAccount {
    /// Account UUID.
    pub broker_account_id: Uuid,
    /// Numeric broker id (`1`=Dhan, `2`=Zerodha, `3`=Fyers).
    pub broker_id: i16,
    /// Canonical lowercase slug (`dhan`, `zerodha`, `fyers`).
    pub provider_slug: String,
    /// Plain-English display name.
    pub display_name: String,
    /// SEBI registered algo id (non-secret).
    pub algo_id: String,
    /// Current execution mode (`PAPER`, `LIVE_DISABLED`, `LIVE_ARMED`).
    pub execution_mode: BrokerExecutionMode,
    /// Current OpenBao KV v2 version (`0` when unconfigured).
    pub vault_kv_version: u32,
    /// Masked credential previews (`field -> ••••last4`).
    pub credentials_masked: BTreeMap<String, String>,
    /// Masked client id (`••••last4`).
    pub client_id_masked: String,
    /// Auth state (`UNCONFIGURED`, `CONNECTED`, `EXPIRING_SOON`, `MANUAL_REQUIRED`, `WIPED`).
    pub auth_state: String,
    /// Token issued timestamp.
    pub token_issued_at: Option<DateTime<Utc>>,
    /// Token expiry timestamp.
    pub token_expires_at: Option<DateTime<Utc>>,
    /// Last 8-point read-only probe outcome (`PASS`, `WARN`, `FAIL`, `UNKNOWN`).
    pub last_probe_status: String,
    /// Last probe timestamp.
    pub last_probe_at: Option<DateTime<Utc>>,
    /// Whether SEBI static egress IPv4 currently matches.
    pub static_ip_verified: bool,
    /// Cached available cash in exact integer paise (`ARCH-09`).
    pub available_cash_paise: i64,
    /// Cached collateral margin in exact integer paise (`ARCH-09`).
    pub collateral_margin_paise: i64,
    /// Timestamp of last funds/margins read.
    pub funds_updated_at: Option<DateTime<Utc>>,
    /// Count of synced daily contracts/symbols.
    pub symbols_synced_count: u32,
    /// Timestamp of last contract master sync.
    pub symbols_synced_at: Option<DateTime<Utc>>,
    /// Last measured REST round-trip latency in ms.
    pub last_latency_ms: u32,
    /// Rolling 60s API quota utilization percent (`0..=100`).
    pub rate_limit_used_pct: u8,
    /// Rate-limit strike count (`0..=3`).
    pub rate_limit_strikes: u8,
    /// Whether historical backfill is paused to preserve order headroom.
    pub backfill_paused: bool,
    /// Non-secret capability flags (`order_tag_echo_ok`, `live_depth_label`, etc.).
    pub capabilities_json: serde_json::Value,
}

/// Parameterized PostgreSQL repository for Broker Hub metadata & audit logs.
#[derive(Clone)]
pub struct BrokerHubPgRepository {
    db: DbPool,
}

impl BrokerHubPgRepository {
    /// Wrap a workspace [`DbPool`] (`ARCH-05`).
    #[must_use]
    pub fn new(db: DbPool) -> Self {
        Self { db }
    }

    fn mode_to_str(mode: BrokerExecutionMode) -> &'static str {
        match mode {
            BrokerExecutionMode::Paper => "PAPER",
            BrokerExecutionMode::LiveDisabled => "LIVE_DISABLED",
            BrokerExecutionMode::LiveArmed => "LIVE_ARMED",
        }
    }

    fn str_to_mode(raw: &str) -> BrokerExecutionMode {
        match raw.trim().to_ascii_uppercase().as_str() {
            "LIVE_DISABLED" => BrokerExecutionMode::LiveDisabled,
            "LIVE_ARMED" => BrokerExecutionMode::LiveArmed,
            _ => BrokerExecutionMode::Paper,
        }
    }

    /// Idempotently seed canonical 3 Indian broker rows (`broker_id` 1, 2, 3) as `UNCONFIGURED`
    /// if absent, then load all configured accounts ordered by `broker_id ASC`.
    pub async fn ensure_default_accounts(
        &self,
        default_static_ip: &str,
    ) -> AppResult<Vec<PersistedBrokerAccount>> {
        let backend = self.db.conn().get_database_backend();
        let ip_val = if default_static_ip
            .trim()
            .parse::<std::net::Ipv4Addr>()
            .is_ok()
        {
            default_static_ip.trim().to_string()
        } else {
            "203.0.113.10".to_string()
        };

        type BrokerSeed<'a> = (
            &'a str,
            i16,
            &'a str,
            &'a str,
            &'a str,
            &'a str,
            i32,
            i16,
            i16,
        );
        let seeds: [BrokerSeed<'_>; 3] = [
            (
                DHAN_ACCOUNT_ID,
                1,
                "dhan-fo-primary",
                "dhan",
                "Dhan",
                "secret/truefill/brokers/dhan",
                5000,
                5,
                10,
            ),
            (
                ZERODHA_ACCOUNT_ID,
                2,
                "zerodha-eq-primary",
                "zerodha",
                "Zerodha Kite",
                "secret/truefill/brokers/zerodha",
                3000,
                3,
                10,
            ),
            (
                FYERS_ACCOUNT_ID,
                3,
                "fyers-mcx-failover",
                "fyers",
                "Fyers",
                "secret/truefill/brokers/fyers",
                5000,
                3,
                10,
            ),
        ];

        for (uuid_str, broker_id, label, slug, display_name, vault_path, max_tok, max_sock, rps) in
            seeds
        {
            let Ok(acct_uuid) = Uuid::parse_str(uuid_str) else {
                continue;
            };
            let sql = r#"
                INSERT INTO broker_accounts (
                    broker_account_id, broker_id, account_label, client_code, vault_secret_path,
                    static_egress_ip, algo_id, ws_max_tokens_sock, ws_max_sockets, order_rps_cap,
                    is_enabled, is_live_execution, provider_slug, display_name, execution_mode,
                    vault_kv_version, credentials_masked_json, client_id_masked, auth_state,
                    last_probe_status, static_ip_verified
                )
                VALUES (
                    $1, $2, $3, '', $4,
                    $5::inet, '', $6, $7, $8,
                    TRUE, FALSE, $9, $10, 'PAPER',
                    0, '{}'::jsonb, '', 'UNCONFIGURED',
                    'UNKNOWN', FALSE
                )
                ON CONFLICT (broker_account_id) DO NOTHING
            "#;
            let stmt = Statement::from_sql_and_values(
                backend,
                sql,
                vec![
                    Value::from(acct_uuid),
                    Value::from(broker_id),
                    Value::from(label.to_string()),
                    Value::from(vault_path.to_string()),
                    Value::from(ip_val.clone()),
                    Value::from(max_tok),
                    Value::from(max_sock),
                    Value::from(rps),
                    Value::from(slug.to_string()),
                    Value::from(display_name.to_string()),
                ],
            );
            let _ = self.db.conn().execute_raw(stmt).await;
        }

        self.list_accounts().await
    }

    /// Load all broker accounts (`dhan`, `zerodha`, `fyers`) ordered by `broker_id ASC`.
    pub async fn list_accounts(&self) -> AppResult<Vec<PersistedBrokerAccount>> {
        let backend = self.db.conn().get_database_backend();
        let sql = r#"
            SELECT
                broker_account_id, broker_id, provider_slug, display_name, algo_id,
                execution_mode, vault_kv_version, credentials_masked_json, client_id_masked,
                auth_state, token_issued_at, token_expires_at, last_probe_status, last_probe_at,
                static_ip_verified, available_cash_paise, collateral_margin_paise, funds_updated_at,
                symbols_synced_count, symbols_synced_at, last_latency_ms, rate_limit_used_pct,
                rate_limit_strikes, backfill_paused, capabilities_json
            FROM broker_accounts
            WHERE provider_slug IN ('dhan', 'zerodha', 'fyers')
            ORDER BY broker_id ASC
        "#;
        let rows = self
            .db
            .conn()
            .query_all_raw(Statement::from_string(backend, sql.to_string()))
            .await
            .map_err(|e| AppError::Database(format!("list broker_accounts failed: {e}")))?;

        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let acct_id: Uuid = row
                .try_get("", "broker_account_id")
                .map_err(|e| AppError::Database(format!("decode broker_account_id: {e}")))?;
            let broker_id: i16 = row.try_get("", "broker_id").unwrap_or(1);
            let provider_slug: String = row.try_get("", "provider_slug").unwrap_or_default();
            let display_name: String = row.try_get("", "display_name").unwrap_or_default();
            let algo_id: String = row.try_get("", "algo_id").unwrap_or_default();
            let mode_str: String = row
                .try_get("", "execution_mode")
                .unwrap_or_else(|_| "PAPER".to_string());
            let vault_kv_version: i32 = row.try_get("", "vault_kv_version").unwrap_or(0);
            let masked_val: serde_json::Value = row
                .try_get("", "credentials_masked_json")
                .unwrap_or_else(|_| serde_json::json!({}));
            let mut credentials_masked = BTreeMap::new();
            if let Some(obj) = masked_val.as_object() {
                for (k, v) in obj {
                    if let Some(s) = v.as_str() {
                        credentials_masked.insert(k.clone(), s.to_string());
                    }
                }
            }
            let client_id_masked: String = row.try_get("", "client_id_masked").unwrap_or_default();
            let auth_state: String = row
                .try_get("", "auth_state")
                .unwrap_or_else(|_| "UNCONFIGURED".to_string());
            let token_issued_at: Option<DateTime<Utc>> =
                row.try_get("", "token_issued_at").ok().flatten();
            let token_expires_at: Option<DateTime<Utc>> =
                row.try_get("", "token_expires_at").ok().flatten();
            let last_probe_status: String = row
                .try_get("", "last_probe_status")
                .unwrap_or_else(|_| "UNKNOWN".to_string());
            let last_probe_at: Option<DateTime<Utc>> =
                row.try_get("", "last_probe_at").ok().flatten();
            let static_ip_verified: bool = row.try_get("", "static_ip_verified").unwrap_or(false);
            let available_cash_paise: i64 = row.try_get("", "available_cash_paise").unwrap_or(0);
            let collateral_margin_paise: i64 =
                row.try_get("", "collateral_margin_paise").unwrap_or(0);
            let funds_updated_at: Option<DateTime<Utc>> =
                row.try_get("", "funds_updated_at").ok().flatten();
            let symbols_synced_count: i32 = row.try_get("", "symbols_synced_count").unwrap_or(0);
            let symbols_synced_at: Option<DateTime<Utc>> =
                row.try_get("", "symbols_synced_at").ok().flatten();
            let last_latency_ms: i32 = row.try_get("", "last_latency_ms").unwrap_or(0);
            let rate_limit_used_pct: i16 = row.try_get("", "rate_limit_used_pct").unwrap_or(0);
            let rate_limit_strikes: i16 = row.try_get("", "rate_limit_strikes").unwrap_or(0);
            let backfill_paused: bool = row.try_get("", "backfill_paused").unwrap_or(false);
            let capabilities_json: serde_json::Value = row
                .try_get("", "capabilities_json")
                .unwrap_or_else(|_| serde_json::json!({}));

            out.push(PersistedBrokerAccount {
                broker_account_id: acct_id,
                broker_id,
                provider_slug,
                display_name,
                algo_id,
                execution_mode: Self::str_to_mode(&mode_str),
                vault_kv_version: vault_kv_version.max(0) as u32,
                credentials_masked,
                client_id_masked,
                auth_state,
                token_issued_at,
                token_expires_at,
                last_probe_status,
                last_probe_at,
                static_ip_verified,
                available_cash_paise,
                collateral_margin_paise,
                funds_updated_at,
                symbols_synced_count: symbols_synced_count.max(0) as u32,
                symbols_synced_at,
                last_latency_ms: last_latency_ms.max(0) as u32,
                rate_limit_used_pct: rate_limit_used_pct.clamp(0, 100) as u8,
                rate_limit_strikes: rate_limit_strikes.max(0) as u8,
                backfill_paused,
                capabilities_json,
            });
        }
        Ok(out)
    }

    /// Persist non-secret operational state updates for a single broker account.
    pub async fn update_account_state(&self, rec: &PersistedBrokerAccount) -> AppResult<()> {
        let backend = self.db.conn().get_database_backend();
        let masked_json = serde_json::to_value(&rec.credentials_masked)
            .map_err(|e| AppError::Internal(format!("serialize masked creds: {e}")))?;
        let is_live = rec.execution_mode == BrokerExecutionMode::LiveArmed;
        let sql = r#"
            UPDATE broker_accounts SET
                algo_id                 = $2,
                execution_mode          = $3,
                is_live_execution       = $4,
                vault_kv_version        = $5,
                credentials_masked_json = $6,
                client_id_masked        = $7,
                auth_state              = $8,
                token_issued_at         = $9,
                token_expires_at        = $10,
                last_probe_status       = $11,
                last_probe_at           = $12,
                static_ip_verified      = $13,
                available_cash_paise    = $14,
                collateral_margin_paise = $15,
                funds_updated_at        = $16,
                symbols_synced_count    = $17,
                symbols_synced_at       = $18,
                last_latency_ms         = $19,
                rate_limit_used_pct     = $20,
                rate_limit_strikes      = $21,
                backfill_paused         = $22,
                capabilities_json       = $23
            WHERE broker_account_id = $1
        "#;
        let stmt = Statement::from_sql_and_values(
            backend,
            sql,
            vec![
                Value::from(rec.broker_account_id),
                Value::from(rec.algo_id.clone()),
                Value::from(Self::mode_to_str(rec.execution_mode).to_string()),
                Value::from(is_live),
                Value::from(rec.vault_kv_version as i32),
                Value::from(masked_json),
                Value::from(rec.client_id_masked.clone()),
                Value::from(rec.auth_state.clone()),
                Value::from(rec.token_issued_at),
                Value::from(rec.token_expires_at),
                Value::from(rec.last_probe_status.clone()),
                Value::from(rec.last_probe_at),
                Value::from(rec.static_ip_verified),
                Value::from(rec.available_cash_paise),
                Value::from(rec.collateral_margin_paise),
                Value::from(rec.funds_updated_at),
                Value::from(rec.symbols_synced_count as i32),
                Value::from(rec.symbols_synced_at),
                Value::from(rec.last_latency_ms as i32),
                Value::from(i16::from(rec.rate_limit_used_pct)),
                Value::from(i16::from(rec.rate_limit_strikes)),
                Value::from(rec.backfill_paused),
                Value::from(rec.capabilities_json.clone()),
            ],
        );
        self.db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("update broker_accounts failed: {e}")))?;
        Ok(())
    }

    /// Store a 300s single-use hashed OAuth state + AEAD-encrypted PKCE verifier.
    pub async fn insert_oauth_state(
        &self,
        state_sha256: &[u8; 32],
        broker_account_id: Uuid,
        pkce_verifier_enc: &[u8],
        operator_session_id: Uuid,
        expires_at: DateTime<Utc>,
    ) -> AppResult<()> {
        let backend = self.db.conn().get_database_backend();
        let sql = r#"
            INSERT INTO broker_oauth_states (
                state_sha256, broker_account_id, pkce_verifier_enc, operator_session_id, expires_at
            ) VALUES ($1, $2, $3, $4, $5)
        "#;
        let stmt = Statement::from_sql_and_values(
            backend,
            sql,
            vec![
                Value::from(state_sha256.to_vec()),
                Value::from(broker_account_id),
                Value::from(pkce_verifier_enc.to_vec()),
                Value::from(operator_session_id),
                Value::from(expires_at),
            ],
        );
        self.db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("insert broker_oauth_states failed: {e}")))?;
        Ok(())
    }

    /// Atomically consume a single-use unexpired OAuth state and prune expired rows older than 1h.
    pub async fn consume_oauth_state(
        &self,
        state_sha256: &[u8; 32],
        now: DateTime<Utc>,
    ) -> AppResult<Option<(Uuid, Vec<u8>, Uuid)>> {
        let backend = self.db.conn().get_database_backend();
        let sql = r#"
            UPDATE broker_oauth_states
            SET consumed_at = $2
            WHERE state_sha256 = $1
              AND consumed_at IS NULL
              AND expires_at > $2
            RETURNING broker_account_id, pkce_verifier_enc, operator_session_id
        "#;
        let stmt = Statement::from_sql_and_values(
            backend,
            sql,
            vec![Value::from(state_sha256.to_vec()), Value::from(now)],
        );
        let row_opt =
            self.db.conn().query_one_raw(stmt).await.map_err(|e| {
                AppError::Database(format!("consume broker_oauth_states failed: {e}"))
            })?;

        // Best-effort prune of expired states > 1 hour old
        let _ = self
            .db
            .conn()
            .execute_raw(Statement::from_string(
                backend,
                "DELETE FROM broker_oauth_states WHERE expires_at < NOW() - INTERVAL '1 hour'"
                    .to_string(),
            ))
            .await;

        let Some(row) = row_opt else {
            return Ok(None);
        };
        let acct_id: Uuid = row
            .try_get("", "broker_account_id")
            .map_err(|e| AppError::Database(format!("decode oauth account id: {e}")))?;
        let pkce_enc: Vec<u8> = row
            .try_get("", "pkce_verifier_enc")
            .map_err(|e| AppError::Database(format!("decode pkce verifier: {e}")))?;
        let sess_id: Uuid = row
            .try_get("", "operator_session_id")
            .map_err(|e| AppError::Database(format!("decode oauth session id: {e}")))?;
        Ok(Some((acct_id, pkce_enc, sess_id)))
    }

    /// Persist a strictly read-only 8-point capability probe report (`m0025` + `m0033`).
    pub async fn insert_probe_report(&self, report: &BrokerProbeReportDto) -> AppResult<()> {
        let backend = self.db.conn().get_database_backend();
        let checks_json = serde_json::to_value(&report.checks)
            .map_err(|e| AppError::Internal(format!("serialize probe checks: {e}")))?;
        let segments_json = serde_json::to_value(&report.verified_segments)
            .map_err(|e| AppError::Internal(format!("serialize probe segments: {e}")))?;
        let sql = r#"
            INSERT INTO broker_capability_probes (
                probe_id, broker_account_id, overall_status, checks_json, latency_ms,
                available_cash_paise, collateral_margin_paise, verified_segments, created_at
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        "#;
        let stmt = Statement::from_sql_and_values(
            backend,
            sql,
            vec![
                Value::from(report.probe_id),
                Value::from(report.broker_account_id),
                Value::from(report.overall_status.clone()),
                Value::from(checks_json),
                Value::from(report.latency_ms as i32),
                Value::from(report.available_cash_paise),
                Value::from(report.collateral_margin_paise),
                Value::from(segments_json),
                Value::from(report.created_at),
            ],
        );
        self.db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("insert probe report failed: {e}")))?;
        Ok(())
    }

    /// Load paginated historical 8-point probe snapshots for one broker account.
    pub async fn list_probe_history(
        &self,
        broker_account_id: Uuid,
        provider_slug: &str,
        limit: usize,
        offset: usize,
    ) -> AppResult<Vec<BrokerProbeReportDto>> {
        let backend = self.db.conn().get_database_backend();
        let sql = r#"
            SELECT probe_id, broker_account_id, overall_status, checks_json, latency_ms,
                   available_cash_paise, collateral_margin_paise, verified_segments, created_at
            FROM broker_capability_probes
            WHERE broker_account_id = $1
            ORDER BY created_at DESC
            LIMIT $2 OFFSET $3
        "#;
        let stmt = Statement::from_sql_and_values(
            backend,
            sql,
            vec![
                Value::from(broker_account_id),
                Value::from(limit.clamp(1, 100) as i64),
                Value::from(offset as i64),
            ],
        );
        let rows = self
            .db
            .conn()
            .query_all_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("list probe history failed: {e}")))?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let checks_val: serde_json::Value = row
                .try_get("", "checks_json")
                .unwrap_or_else(|_| serde_json::json!([]));
            let checks: Vec<ProbeCheckItem> =
                serde_json::from_value(checks_val).unwrap_or_default();
            let segs_val: serde_json::Value = row
                .try_get("", "verified_segments")
                .unwrap_or_else(|_| serde_json::json!([]));
            let verified_segments: Vec<String> =
                serde_json::from_value(segs_val).unwrap_or_default();
            out.push(BrokerProbeReportDto {
                probe_id: row
                    .try_get("", "probe_id")
                    .map_err(|e| AppError::Database(format!("decode probe_id: {e}")))?,
                broker_account_id: row
                    .try_get("", "broker_account_id")
                    .unwrap_or(broker_account_id),
                provider_slug: provider_slug.to_string(),
                overall_status: row
                    .try_get("", "overall_status")
                    .unwrap_or_else(|_| "UNKNOWN".to_string()),
                checks,
                latency_ms: row.try_get::<i32>("", "latency_ms").unwrap_or(0).max(0) as u32,
                available_cash_paise: row.try_get("", "available_cash_paise").unwrap_or(0),
                collateral_margin_paise: row.try_get("", "collateral_margin_paise").unwrap_or(0),
                verified_segments,
                created_at: row.try_get("", "created_at").unwrap_or_else(|_| Utc::now()),
            });
        }
        Ok(out)
    }

    /// Persist a dual-source SEBI static egress IPv4 consensus check (`HG-02`).
    pub async fn insert_egress_ip_check(&self, check: &EgressIpCheckDto) -> AppResult<()> {
        let backend = self.db.conn().get_database_backend();
        let obs = if check.observed_ipv4.parse::<std::net::Ipv4Addr>().is_ok() {
            check.observed_ipv4.clone()
        } else {
            "0.0.0.0".to_string()
        };
        let exp = if check
            .expected_sebi_ipv4
            .parse::<std::net::Ipv4Addr>()
            .is_ok()
        {
            check.expected_sebi_ipv4.clone()
        } else {
            "203.0.113.10".to_string()
        };
        let sa = if check.source_a_ip.parse::<std::net::Ipv4Addr>().is_ok() {
            check.source_a_ip.clone()
        } else {
            "0.0.0.0".to_string()
        };
        let sb = if check.source_b_ip.parse::<std::net::Ipv4Addr>().is_ok() {
            check.source_b_ip.clone()
        } else {
            "0.0.0.0".to_string()
        };
        let sql = r#"
            INSERT INTO broker_egress_ip_checks (
                check_id, observed_ipv4, expected_sebi_ipv4, source_a_ip, source_b_ip, is_match, checked_at
            ) VALUES ($1, $2::inet, $3::inet, $4::inet, $5::inet, $6, $7)
        "#;
        let stmt = Statement::from_sql_and_values(
            backend,
            sql,
            vec![
                Value::from(check.check_id),
                Value::from(obs),
                Value::from(exp),
                Value::from(sa),
                Value::from(sb),
                Value::from(check.is_match),
                Value::from(check.checked_at),
            ],
        );
        self.db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("insert egress ip check failed: {e}")))?;
        Ok(())
    }

    /// Return the latest dual-source egress IP check if recorded.
    pub async fn latest_egress_ip_check(&self) -> AppResult<Option<EgressIpCheckDto>> {
        let backend = self.db.conn().get_database_backend();
        let sql = r#"
            SELECT check_id, HOST(observed_ipv4) AS observed_ipv4, HOST(expected_sebi_ipv4) AS expected_sebi_ipv4,
                   HOST(source_a_ip) AS source_a_ip, HOST(source_b_ip) AS source_b_ip, is_match, checked_at
            FROM broker_egress_ip_checks
            ORDER BY checked_at DESC
            LIMIT 1
        "#;
        let row_opt = self
            .db
            .conn()
            .query_one_raw(Statement::from_string(backend, sql.to_string()))
            .await
            .map_err(|e| AppError::Database(format!("latest egress ip check failed: {e}")))?;
        let Some(row) = row_opt else {
            return Ok(None);
        };
        let is_match: bool = row.try_get("", "is_match").unwrap_or(false);
        let observed: String = row.try_get("", "observed_ipv4").unwrap_or_default();
        let expected: String = row.try_get("", "expected_sebi_ipv4").unwrap_or_default();
        let message = if is_match {
            format!(
                "Dual-source static IP verified ({observed} matches configured SEBI static IP)."
            )
        } else {
            format!(
                "Egress IP mismatch or consensus failure (observed {observed}, expected {expected})."
            )
        };
        Ok(Some(EgressIpCheckDto {
            check_id: row
                .try_get("", "check_id")
                .map_err(|e| AppError::Database(format!("decode check_id: {e}")))?,
            observed_ipv4: if observed == "0.0.0.0" {
                String::new()
            } else {
                observed
            },
            expected_sebi_ipv4: expected,
            source_a_ip: row
                .try_get("", "source_a_ip")
                .ok()
                .filter(|s: &String| s != "0.0.0.0")
                .unwrap_or_default(),
            source_b_ip: row
                .try_get("", "source_b_ip")
                .ok()
                .filter(|s: &String| s != "0.0.0.0")
                .unwrap_or_default(),
            is_match,
            message,
            checked_at: row.try_get("", "checked_at").unwrap_or_else(|_| Utc::now()),
        }))
    }

    /// Append one immutable redacted audit event (`broker_auth_audit_events`).
    pub async fn insert_audit_event(
        &self,
        broker_account_id: Option<Uuid>,
        action: &str,
        actor_session_id: Option<Uuid>,
        result_code: &str,
        detail_redacted: &str,
    ) -> AppResult<BrokerAuditEventDto> {
        let backend = self.db.conn().get_database_backend();
        let sql = r#"
            INSERT INTO broker_auth_audit_events (
                broker_account_id, action, actor_session_id, result_code, detail_redacted
            ) VALUES ($1, $2, $3, $4, $5)
            RETURNING event_id, created_at
        "#;
        let stmt = Statement::from_sql_and_values(
            backend,
            sql,
            vec![
                Value::from(broker_account_id),
                Value::from(action.to_string()),
                Value::from(actor_session_id),
                Value::from(result_code.to_string()),
                Value::from(detail_redacted.to_string()),
            ],
        );
        let row = self
            .db
            .conn()
            .query_one_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("insert broker_auth_audit_events: {e}")))?
            .ok_or_else(|| AppError::Database("missing RETURNING row on audit insert".into()))?;
        let event_id: i64 = row.try_get("", "event_id").unwrap_or(0);
        let created_at: DateTime<Utc> =
            row.try_get("", "created_at").unwrap_or_else(|_| Utc::now());
        Ok(BrokerAuditEventDto {
            event_id: event_id.max(0) as u64,
            broker_account_id,
            action: action.to_string(),
            actor_session_id,
            result_code: result_code.to_string(),
            detail_redacted: detail_redacted.to_string(),
            created_at,
        })
    }

    /// List paginated redacted broker auth audit events (newest first).
    pub async fn list_audit_events(
        &self,
        limit: usize,
        offset: usize,
    ) -> AppResult<Vec<BrokerAuditEventDto>> {
        let backend = self.db.conn().get_database_backend();
        let sql = r#"
            SELECT event_id, broker_account_id, action, actor_session_id, result_code,
                   detail_redacted, created_at
            FROM broker_auth_audit_events
            ORDER BY created_at DESC, event_id DESC
            LIMIT $1 OFFSET $2
        "#;
        let stmt = Statement::from_sql_and_values(
            backend,
            sql,
            vec![
                Value::from(limit.clamp(1, 200) as i64),
                Value::from(offset as i64),
            ],
        );
        let rows = self
            .db
            .conn()
            .query_all_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("list broker_auth_audit_events: {e}")))?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            out.push(BrokerAuditEventDto {
                event_id: row.try_get::<i64>("", "event_id").unwrap_or(0).max(0) as u64,
                broker_account_id: row.try_get("", "broker_account_id").ok().flatten(),
                action: row.try_get("", "action").unwrap_or_default(),
                actor_session_id: row.try_get("", "actor_session_id").ok().flatten(),
                result_code: row.try_get("", "result_code").unwrap_or_default(),
                detail_redacted: row.try_get("", "detail_redacted").unwrap_or_default(),
                created_at: row.try_get("", "created_at").unwrap_or_else(|_| Utc::now()),
            });
        }
        Ok(out)
    }

    /// Query real open LIVE intraday positions from `oms_virtual_positions` for one broker
    /// (`1`=Dhan, `2`=Zerodha, `3`=Fyers) to fail closed on `DELETE /credentials` (`409`).
    pub async fn count_live_open_positions(
        &self,
        broker_smallint: i16,
    ) -> AppResult<(usize, Vec<String>)> {
        let backend = self.db.conn().get_database_backend();
        let sql = r#"
            SELECT instrument_key, product, net_qty
            FROM oms_virtual_positions
            WHERE mode = 'LIVE'
              AND broker_account_id = $1
              AND net_qty <> 0
            ORDER BY instrument_key ASC
            LIMIT 25
        "#;
        let stmt = Statement::from_sql_and_values(backend, sql, vec![Value::from(broker_smallint)]);
        let rows =
            self.db.conn().query_all_raw(stmt).await.map_err(|e| {
                AppError::Database(format!("count open live positions failed: {e}"))
            })?;
        let mut summaries = Vec::with_capacity(rows.len());
        for row in rows {
            let key: i64 = row.try_get("", "instrument_key").unwrap_or(0);
            let product: String = row
                .try_get("", "product")
                .unwrap_or_else(|_| "MIS".to_string());
            let qty: i64 = row.try_get("", "net_qty").unwrap_or(0);
            summaries.push(format!("Instrument #{key} ({product}, qty {qty})"));
        }
        let count = summaries.len();
        Ok((count, summaries))
    }
}
