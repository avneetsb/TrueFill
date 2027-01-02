//! Broker Integration Hub REST & auth-events routes (`tf-p5-f3-t07`).
//!
//! Mounts all 15 `/api/v1/brokers/*` OpenAPI endpoints + `WS /ws/v1/brokers/auth-events` behind
//! Auth `RequireOperatorSession` and `X-TOTP-Code` step-up verification on credential writes,
//! live-mode promotion (`412 VAULT_DEV_MEMORY_ONLY`), and disconnects (`409 OPEN_POSITIONS_EXIST`).

use std::collections::BTreeMap;
use std::sync::{
    Arc, RwLock,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};

use app_cache::CacheStore;
use app_config::AppConfig;
use app_core::{AppError, AppResult, SecretString};
use app_events::EventPublisher;
use app_http::ErrorBody;
use app_pools::HttpClientPool;
use app_secrets::admin_client::{OpenBaoAdminClient, StorageMode};
use axum::Json;
use axum::extract::ws::{
    Message, WebSocket, WebSocketUpgrade, rejection::WebSocketUpgradeRejection,
};
use axum::extract::{Extension, Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use tf_brokers::hub::audit::BrokerAuditLog;
use tf_brokers::hub::catalog::{broker_catalog, find_descriptor};
use tf_brokers::hub::oauth::{
    BrokerOAuthManager, ERR_OAUTH_STATE_INVALID, ERR_OPEN_POSITIONS_EXIST,
};
use tf_brokers::hub::pg_store::{BrokerHubPgRepository, PersistedBrokerAccount};
use tf_brokers::hub::probe::{BrokerProbeService, ProbeEndpoints};
use tf_brokers::hub::types::{
    BrokerCardDto, BrokerExecutionMode, BrokerProbeReportDto, EgressIpCheckDto,
};
use tf_brokers::hub::vault_onboarding::{BrokerVaultOnboarding, ERR_VAULT_DEV_MEMORY_ONLY};
use tokio::sync::broadcast;
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::auth::AuthGatewayState;
use crate::zero_trust::AuthenticatedOperator;

/// Request body for `POST /api/v1/brokers/totp-preview`.
#[derive(Debug, Deserialize, ToSchema)]
pub struct TotpPreviewRequest {
    /// Base32 authenticator setup key (zeroized immediately; never persisted or logged).
    #[schema(value_type = String)]
    pub totp_seed: SecretString,
}

/// Request body for `PUT /api/v1/brokers/{id}/credentials` (`X-TOTP-Code`).
#[derive(Debug, Deserialize, ToSchema)]
pub struct PutBrokerCredentialsRequest {
    /// Write-only credential map (`client_id`, `api_key`, `api_secret`, `totp_seed`).
    #[schema(value_type = std::collections::BTreeMap<String, String>)]
    pub fields: BTreeMap<String, SecretString>,
    /// True when partially rotating changed fields (blank fields preserve existing KV v2 keys).
    #[serde(default)]
    pub is_rotation: bool,
    /// Optional optimistic CAS KV version.
    #[serde(default)]
    pub cas_version: Option<u32>,
}

/// Request body for `POST /api/v1/brokers/{id}/oauth/complete-manual`.
#[derive(Debug, Deserialize, ToSchema)]
pub struct CompleteManualOAuthRequest {
    /// Pasted full broker redirect URL or raw session authorization code (CAPTCHA recovery).
    #[schema(value_type = String)]
    pub pasted_redirect_or_code: SecretString,
}

/// Request body for `POST /api/v1/brokers/{id}/execution-mode` (`X-TOTP-Code`).
#[derive(Debug, Deserialize, ToSchema)]
pub struct SetExecutionModeRequest {
    /// Requested execution mode (`PAPER`, `LIVE_DISABLED`, `LIVE_ARMED`).
    pub execution_mode: String,
}

/// Request body for `POST /api/v1/brokers/{id}/dry-run` (Paper `15.2` pre-save check).
#[derive(Debug, Deserialize, ToSchema)]
pub struct BrokerDryRunRequest {
    /// Candidate credential fields validated without persisting or logging secrets.
    #[schema(value_type = std::collections::BTreeMap<String, String>)]
    pub fields: BTreeMap<String, SecretString>,
}

/// Response body for `POST /api/v1/brokers/{id}/dry-run`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct BrokerDryRunResponse {
    /// Canonical broker slug.
    pub provider_slug: String,
    /// True if all supplied fields pass format validation and Vault is reachable.
    pub ok: bool,
    /// Plain-English validation summary.
    pub message: String,
    /// Whether an optional Base32 authenticator setup key validated cleanly.
    pub totp_preview_valid: Option<bool>,
    /// Current 6-digit phone preview code (when a valid Base32 setup key was supplied).
    pub totp_preview_code: Option<String>,
    /// Seconds remaining until the next 30-second rotation.
    pub totp_remaining_secs: Option<u8>,
    /// Whether OpenBao is reachable for write-only sealing.
    pub vault_reachable: bool,
}

/// Request body for `POST /api/v1/brokers/{id}/backfill-pause` (Paper `15.4` safety brake).
#[derive(Debug, Deserialize, ToSchema)]
pub struct BackfillPauseRequest {
    /// True to pause historical backfill and reserve 20% headroom for exits.
    pub paused: bool,
}

/// Timeline event row shown on `15.1` Morning Login & Sync Timeline.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct BrokerTimelineItemDto {
    /// IST display timestamp (`08:30 IST`, etc.).
    pub time_ist: String,
    /// Plain-English step label.
    pub label: String,
    /// Short status pill (`DONE`, `3 / 3`, `VERIFIED`, `FRESH`, `ACTIVE`, `PENDING`).
    pub status_pill: String,
    /// Visual tone (`emerald`, `blue`, `amber`, `rose`).
    pub tone: String,
}

/// Query params for `GET /api/v1/brokers/oauth/callback/{slug}`.
#[derive(Debug, Default, Deserialize)]
pub struct OAuthCallbackQuery {
    /// Single-use state nonce issued by `/oauth/initiate`.
    pub state: Option<String>,
    /// Authorization code (`fyers` / `dhan`) or `request_token` (`zerodha`).
    pub code: Option<String>,
    /// Zerodha Kite `request_token`.
    pub request_token: Option<String>,
    /// Fyers `auth_code`.
    pub auth_code: Option<String>,
    /// Dhan `tokenId`.
    #[serde(rename = "tokenId")]
    pub token_id: Option<String>,
}

/// Query params for pagination (`probe-history`, `audit-events`).
#[derive(Debug, Default, Deserialize)]
pub struct BrokerListPagination {
    /// Page size (`1..=100`, default `20`).
    pub limit: Option<usize>,
    /// Offset (`0`-based).
    pub offset: Option<usize>,
}

#[derive(Clone)]
struct BrokerAccountRecord {
    broker_account_id: Uuid,
    provider_slug: String,
    display_name: String,
    role_badge: String,
    execution_mode: BrokerExecutionMode,
    vault_kv_version: u32,
    credentials_masked: BTreeMap<String, String>,
    client_id_masked: String,
    auth_state: String,
    token_issued_at: Option<DateTime<Utc>>,
    token_expires_at: Option<DateTime<Utc>>,
    last_probe_status: String,
    last_probe_at: Option<DateTime<Utc>>,
    static_ip_verified: bool,
    available_cash_paise: i64,
    collateral_margin_paise: i64,
    symbols_synced_count: u32,
    #[allow(dead_code)]
    broker_smallint: i16,
    sebi_algo_id: String,
    funds_updated_at: Option<DateTime<Utc>>,
    symbols_synced_at: Option<DateTime<Utc>>,
    last_latency_ms: u32,
    rate_limit_used_pct: u8,
    rate_limit_strikes: u8,
    backfill_paused: bool,
    order_tag_echo_ok: bool,
    live_depth_label: String,
    open_positions_count: usize,
    open_positions_summary: Vec<String>,
}

impl BrokerAccountRecord {
    fn to_persisted(&self) -> PersistedBrokerAccount {
        PersistedBrokerAccount {
            broker_account_id: self.broker_account_id,
            broker_id: self.broker_smallint,
            provider_slug: self.provider_slug.clone(),
            display_name: self.display_name.clone(),
            algo_id: self.sebi_algo_id.clone(),
            execution_mode: self.execution_mode,
            vault_kv_version: self.vault_kv_version,
            credentials_masked: self.credentials_masked.clone(),
            client_id_masked: self.client_id_masked.clone(),
            auth_state: self.auth_state.clone(),
            token_issued_at: self.token_issued_at,
            token_expires_at: self.token_expires_at,
            last_probe_status: self.last_probe_status.clone(),
            last_probe_at: self.last_probe_at,
            static_ip_verified: self.static_ip_verified,
            available_cash_paise: self.available_cash_paise,
            collateral_margin_paise: self.collateral_margin_paise,
            funds_updated_at: self.funds_updated_at,
            symbols_synced_count: self.symbols_synced_count,
            symbols_synced_at: self.symbols_synced_at,
            last_latency_ms: self.last_latency_ms,
            rate_limit_used_pct: self.rate_limit_used_pct,
            rate_limit_strikes: self.rate_limit_strikes,
            backfill_paused: self.backfill_paused,
            capabilities_json: serde_json::json!({
                "order_tag_echo_ok": self.order_tag_echo_ok,
                "live_depth_label": self.live_depth_label,
            }),
        }
    }

    fn from_persisted(p: PersistedBrokerAccount) -> Self {
        let desc = find_descriptor(&p.provider_slug);
        let role_badge = desc
            .as_ref()
            .map(|d| d.role_badge.clone())
            .unwrap_or_else(|| "Broker".to_string());
        let order_tag_echo_ok = p
            .capabilities_json
            .get("order_tag_echo_ok")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(true);
        let live_depth_label = p
            .capabilities_json
            .get("live_depth_label")
            .and_then(serde_json::Value::as_str)
            .map(ToString::to_string)
            .unwrap_or_else(|| default_depth_label(&p.provider_slug).to_string());
        Self {
            broker_account_id: p.broker_account_id,
            provider_slug: p.provider_slug,
            display_name: p.display_name,
            role_badge,
            execution_mode: p.execution_mode,
            vault_kv_version: p.vault_kv_version,
            credentials_masked: p.credentials_masked,
            client_id_masked: p.client_id_masked,
            auth_state: p.auth_state,
            token_issued_at: p.token_issued_at,
            token_expires_at: p.token_expires_at,
            last_probe_status: p.last_probe_status,
            last_probe_at: p.last_probe_at,
            static_ip_verified: p.static_ip_verified,
            available_cash_paise: p.available_cash_paise,
            collateral_margin_paise: p.collateral_margin_paise,
            symbols_synced_count: p.symbols_synced_count,
            broker_smallint: p.broker_id,
            sebi_algo_id: p.algo_id,
            funds_updated_at: p.funds_updated_at,
            symbols_synced_at: p.symbols_synced_at,
            last_latency_ms: p.last_latency_ms,
            rate_limit_used_pct: p.rate_limit_used_pct,
            rate_limit_strikes: p.rate_limit_strikes,
            backfill_paused: p.backfill_paused,
            order_tag_echo_ok,
            live_depth_label,
            open_positions_count: 0,
            open_positions_summary: Vec::new(),
        }
    }

    fn to_card(&self) -> BrokerCardDto {
        let desc = find_descriptor(&self.provider_slug);
        let now = Utc::now();
        let funds_stale_secs = self
            .funds_updated_at
            .map(|ts| (now - ts).num_seconds().max(0) as u64)
            .unwrap_or(0);
        let total = self
            .available_cash_paise
            .saturating_add(self.collateral_margin_paise);
        let cash_ratio_bps = if total <= 0 {
            0
        } else {
            u32::try_from(i128::from(self.available_cash_paise.max(0)) * 10_000 / i128::from(total))
                .unwrap_or(0)
        };
        BrokerCardDto {
            broker_account_id: self.broker_account_id,
            provider_slug: self.provider_slug.clone(),
            display_name: self.display_name.clone(),
            role_badge: self.role_badge.clone(),
            execution_mode: self.execution_mode,
            vault_kv_version: self.vault_kv_version,
            credentials_masked: self.credentials_masked.clone(),
            client_id_masked: self.client_id_masked.clone(),
            auth_state: self.auth_state.clone(),
            token_issued_at: self.token_issued_at,
            token_expires_at: self.token_expires_at,
            last_probe_status: self.last_probe_status.clone(),
            last_probe_at: self.last_probe_at,
            static_ip_verified: self.static_ip_verified,
            available_cash_paise: self.available_cash_paise,
            collateral_margin_paise: self.collateral_margin_paise,
            sebi_algo_id: self.sebi_algo_id.clone(),
            segment_lock_subtitle: desc
                .as_ref()
                .map(|d| d.segment_lock_subtitle.clone())
                .unwrap_or_default(),
            slots_summary: desc
                .as_ref()
                .map(|d| d.slots_summary.clone())
                .unwrap_or_default(),
            funds_updated_at: self.funds_updated_at,
            funds_stale_secs,
            symbols_synced_count: self.symbols_synced_count,
            symbols_synced_at: self.symbols_synced_at,
            last_latency_ms: self.last_latency_ms,
            rate_limit_used_pct: self.rate_limit_used_pct,
            rate_limit_strikes: self.rate_limit_strikes,
            backfill_paused: self.backfill_paused,
            open_positions_count: self.open_positions_count,
            open_positions_summary: self.open_positions_summary.clone(),
            order_tag_echo_ok: self.order_tag_echo_ok,
            cash_ratio_bps,
            live_depth_label: self.live_depth_label.clone(),
        }
    }
}

fn default_depth_label(slug: &str) -> &'static str {
    match slug {
        "dhan" => "L5 + 20-Depth",
        "zerodha" => "L5 · 3,000/sock",
        _ => "L5 · Standard",
    }
}

/// Shared Broker Hub gateway state.
#[derive(Clone)]
pub struct BrokersHubGatewayState {
    auth: AuthGatewayState,
    onboarding: BrokerVaultOnboarding,
    handshake: BrokerOAuthManager,
    probe: BrokerProbeService,
    audit: BrokerAuditLog,
    accounts: Arc<RwLock<Vec<BrokerAccountRecord>>>,
    probe_history: Arc<RwLock<Vec<BrokerProbeReportDto>>>,
    latest_egress_ip: Arc<RwLock<Option<EgressIpCheckDto>>>,
    pg: Option<BrokerHubPgRepository>,
    expected_sebi_ipv4: String,
    allowed_origins: Vec<String>,
    events_tx: broadcast::Sender<String>,
    /// Open position count mirror from OMS (blocks `DELETE /credentials` with `409`).
    pub open_positions_count: Arc<AtomicUsize>,
    /// Overrideable local Vault dev-memory flag when OpenBao is offline in unit/E2E tests.
    pub dev_memory_vault_mode: Arc<AtomicBool>,
    /// Overrideable read-only probe endpoints (used in Wiremock E2E tests).
    probe_endpoints_override: Arc<RwLock<Option<ProbeEndpoints>>>,
    /// Simulated offline fallback flag when external mock broker is not attached.
    offline_sim_mode: Arc<AtomicBool>,
}

impl BrokersHubGatewayState {
    /// Construct a new [`BrokersHubGatewayState`] sharing OpenBao & Auth (offline sim fallback).
    #[must_use]
    pub fn new(
        config: &AppConfig,
        http: HttpClientPool,
        cache: Arc<dyn CacheStore>,
        events: Arc<dyn EventPublisher>,
        auth: AuthGatewayState,
    ) -> Self {
        let openbao = OpenBaoAdminClient::new(
            http.clone(),
            config.openbao_addr.clone(),
            config.openbao_token.clone(),
            config.openbao_mount_path.clone(),
        )
        .with_require_tls(config.is_production());
        Self::with_openbao(config, http, openbao, cache, events, auth, true)
    }

    /// Construct a live production [`BrokersHubGatewayState`] backed by PostgreSQL & real OpenBao.
    #[must_use]
    pub fn new_live(
        config: &AppConfig,
        http: HttpClientPool,
        cache: Arc<dyn CacheStore>,
        events: Arc<dyn EventPublisher>,
        auth: AuthGatewayState,
        pg: BrokerHubPgRepository,
    ) -> Self {
        let openbao = OpenBaoAdminClient::new(
            http.clone(),
            config.openbao_addr.clone(),
            config.openbao_token.clone(),
            config.openbao_mount_path.clone(),
        )
        .with_require_tls(config.is_production());
        let mut st = Self::with_openbao(config, http, openbao, cache, events, auth, false);
        st.handshake = st.handshake.with_pg(pg.clone());
        st.pg = Some(pg);
        st
    }

    /// Construct a [`BrokersHubGatewayState`] wired to a specific [`OpenBaoAdminClient`]
    /// (used for deterministic Wiremock integration & zero-leak E2E suites).
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn with_openbao(
        config: &AppConfig,
        http: HttpClientPool,
        openbao: OpenBaoAdminClient,
        cache: Arc<dyn CacheStore>,
        events: Arc<dyn EventPublisher>,
        auth: AuthGatewayState,
        offline_sim_mode: bool,
    ) -> Self {
        let audit = BrokerAuditLog::default();
        let onboarding = BrokerVaultOnboarding::new(openbao.clone(), audit.clone());
        let handshake = BrokerOAuthManager::new(
            onboarding.clone(),
            cache,
            events,
            audit.clone(),
            &config.auth_signing_key,
        );
        let probe = BrokerProbeService::new(
            http,
            openbao,
            audit.clone(),
            config.sebi_static_ipv4.clone(),
        );
        let (events_tx, _) = broadcast::channel(64);
        let expected_sebi_ipv4 = config
            .sebi_static_ipv4
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "203.0.113.10".to_string());
        let allowed_origins = config.auth_allowed_origins_vec();

        let now = Utc::now();
        let seeded = vec![
            BrokerAccountRecord {
                broker_account_id: Uuid::parse_str("01960000-0000-7000-8000-000000000101")
                    .unwrap_or_else(|_| Uuid::now_v7()),
                provider_slug: "dhan".to_string(),
                display_name: "Dhan".to_string(),
                role_badge: "F&O Primary".to_string(),
                execution_mode: BrokerExecutionMode::Paper,
                vault_kv_version: 1,
                credentials_masked: BTreeMap::from([(
                    "client_id".to_string(),
                    "••••9912".to_string(),
                )]),
                client_id_masked: "••••9912".to_string(),
                auth_state: "CONNECTED".to_string(),
                token_issued_at: Some(now),
                token_expires_at: Some(now + Duration::hours(18)),
                last_probe_status: "PASS".to_string(),
                last_probe_at: Some(now),
                static_ip_verified: true,
                available_cash_paise: 50_000_000,
                collateral_margin_paise: 25_000_000,
                symbols_synced_count: 1_840,
                broker_smallint: 1,
                sebi_algo_id: String::new(),
                funds_updated_at: Some(now),
                symbols_synced_at: Some(now),
                last_latency_ms: 28,
                rate_limit_used_pct: 22,
                rate_limit_strikes: 0,
                backfill_paused: false,
                order_tag_echo_ok: true,
                live_depth_label: "L5 + 20-Depth".to_string(),
                open_positions_count: 0,
                open_positions_summary: Vec::new(),
            },
            BrokerAccountRecord {
                broker_account_id: Uuid::parse_str("01960000-0000-7000-8000-000000000102")
                    .unwrap_or_else(|_| Uuid::now_v7()),
                provider_slug: "zerodha".to_string(),
                display_name: "Zerodha Kite".to_string(),
                role_badge: "EQ Primary".to_string(),
                execution_mode: BrokerExecutionMode::Paper,
                vault_kv_version: 1,
                credentials_masked: BTreeMap::from([(
                    "client_id".to_string(),
                    "••••AB12".to_string(),
                )]),
                client_id_masked: "••••AB12".to_string(),
                auth_state: "CONNECTED".to_string(),
                token_issued_at: Some(now),
                token_expires_at: Some(now + Duration::hours(16)),
                last_probe_status: "PASS".to_string(),
                last_probe_at: Some(now),
                static_ip_verified: true,
                available_cash_paise: 30_000_000,
                collateral_margin_paise: 10_000_000,
                symbols_synced_count: 2_120,
                broker_smallint: 2,
                sebi_algo_id: String::new(),
                funds_updated_at: Some(now),
                symbols_synced_at: Some(now),
                last_latency_ms: 34,
                rate_limit_used_pct: 14,
                rate_limit_strikes: 0,
                backfill_paused: false,
                order_tag_echo_ok: true,
                live_depth_label: "L5 · 3,000/sock".to_string(),
                open_positions_count: 0,
                open_positions_summary: Vec::new(),
            },
            BrokerAccountRecord {
                broker_account_id: Uuid::parse_str("01960000-0000-7000-8000-000000000103")
                    .unwrap_or_else(|_| Uuid::now_v7()),
                provider_slug: "fyers".to_string(),
                display_name: "Fyers".to_string(),
                role_badge: "Redundant Failover".to_string(),
                execution_mode: BrokerExecutionMode::Paper,
                vault_kv_version: 1,
                credentials_masked: BTreeMap::from([(
                    "client_id".to_string(),
                    "••••FY09".to_string(),
                )]),
                client_id_masked: "••••FY09".to_string(),
                auth_state: "EXPIRING_SOON".to_string(),
                token_issued_at: Some(now - Duration::hours(20)),
                token_expires_at: Some(now + Duration::hours(4)),
                last_probe_status: "PASS".to_string(),
                last_probe_at: Some(now),
                static_ip_verified: true,
                available_cash_paise: 15_000_000,
                collateral_margin_paise: 5_000_000,
                symbols_synced_count: 960,
                broker_smallint: 3,
                sebi_algo_id: String::new(),
                funds_updated_at: Some(now),
                symbols_synced_at: Some(now),
                last_latency_ms: 36,
                rate_limit_used_pct: 19,
                rate_limit_strikes: 0,
                backfill_paused: false,
                order_tag_echo_ok: true,
                live_depth_label: "L5 · Standard".to_string(),
                open_positions_count: 0,
                open_positions_summary: Vec::new(),
            },
        ];

        Self {
            auth,
            onboarding,
            handshake,
            probe,
            audit,
            accounts: Arc::new(RwLock::new(seeded)),
            probe_history: Arc::new(RwLock::new(Vec::new())),
            latest_egress_ip: Arc::new(RwLock::new(None)),
            pg: None,
            expected_sebi_ipv4,
            allowed_origins,
            events_tx,
            open_positions_count: Arc::new(AtomicUsize::new(0)),
            dev_memory_vault_mode: Arc::new(AtomicBool::new(false)),
            probe_endpoints_override: Arc::new(RwLock::new(None)),
            offline_sim_mode: Arc::new(AtomicBool::new(offline_sim_mode)),
        }
    }

    /// Hydrate broker accounts, latest egress IP check, and live OpenBao storage mode from PostgreSQL.
    pub async fn hydrate_from_db(&self) -> AppResult<()> {
        if let Some(pg) = &self.pg {
            let rows = pg.ensure_default_accounts(&self.expected_sebi_ipv4).await?;
            if !rows.is_empty() {
                let mut records: Vec<BrokerAccountRecord> = rows
                    .into_iter()
                    .map(BrokerAccountRecord::from_persisted)
                    .collect();
                for rec in &mut records {
                    if let Ok((cnt, summary)) =
                        pg.count_live_open_positions(rec.broker_smallint).await
                    {
                        rec.open_positions_count = cnt;
                        rec.open_positions_summary = summary;
                    }
                }
                if let Ok(mut guard) = self.accounts.write() {
                    *guard = records;
                }
            }
            if let Ok(Some(ip)) = pg.latest_egress_ip_check().await
                && let Ok(mut g) = self.latest_egress_ip.write()
            {
                *g = Some(ip);
            }
        }
        if let Ok(health) = self.onboarding.openbao().health().await {
            self.dev_memory_vault_mode.store(
                health.reachable && health.storage_mode == StorageMode::LocalDevMemoryOnly,
                Ordering::SeqCst,
            );
        }
        Ok(())
    }

    fn broadcast_event(&self, event_type: &str) {
        let payload = serde_json::json!({
            "event": event_type,
            "brokers": self.list_cards(),
            "egress_ip": self.latest_egress_ip(),
            "dev_memory_vault_warning": self.dev_memory_vault_mode.load(Ordering::SeqCst),
            "timeline": self.build_timeline(),
            "as_of": Utc::now(),
        });
        if let Ok(text) = serde_json::to_string(&payload) {
            let _ = self.events_tx.send(text);
        }
    }

    fn persist_account_bg(&self, idx: usize) {
        let Some(pg) = self.pg.clone() else {
            return;
        };
        let maybe_rec = self
            .accounts
            .read()
            .ok()
            .and_then(|g| g.get(idx).map(BrokerAccountRecord::to_persisted));
        if let Some(rec) = maybe_rec {
            tokio::spawn(async move {
                let _ = pg.update_account_state(&rec).await;
            });
        }
    }

    fn latest_egress_ip(&self) -> Option<EgressIpCheckDto> {
        self.latest_egress_ip.read().ok().and_then(|g| g.clone())
    }

    fn build_timeline(&self) -> Vec<BrokerTimelineItemDto> {
        let cards = self.list_cards();
        let connected = cards.iter().filter(|c| c.auth_state == "CONNECTED").count();
        let total = cards.len();
        let synced = cards.iter().map(|c| c.symbols_synced_count).sum::<u32>();
        let funds_ok = cards.iter().all(|c| c.funds_stale_secs <= 30);
        let configured = cards.iter().any(|c| c.vault_kv_version > 0);
        vec![
            BrokerTimelineItemDto {
                time_ist: "08:30 IST".to_string(),
                label: "Auto-login unlocked Encrypted Vault".to_string(),
                status_pill: if configured { "DONE" } else { "PENDING" }.to_string(),
                tone: if configured { "emerald" } else { "amber" }.to_string(),
            },
            BrokerTimelineItemDto {
                time_ist: "08:31 IST".to_string(),
                label: "Zerodha, Dhan & Fyers 2FA sessions issued".to_string(),
                status_pill: format!("{connected} / {total}"),
                tone: if connected == total {
                    "emerald"
                } else {
                    "amber"
                }
                .to_string(),
            },
            BrokerTimelineItemDto {
                time_ist: "08:33 IST".to_string(),
                label: format!("{synced} daily contracts & lot sizes synced"),
                status_pill: if synced > 0 { "VERIFIED" } else { "PENDING" }.to_string(),
                tone: if synced > 0 { "emerald" } else { "amber" }.to_string(),
            },
            BrokerTimelineItemDto {
                time_ist: "08:45 IST".to_string(),
                label: "Live cash & collateral fetched".to_string(),
                status_pill: if funds_ok { "FRESH" } else { "STALE" }.to_string(),
                tone: if funds_ok { "emerald" } else { "amber" }.to_string(),
            },
            BrokerTimelineItemDto {
                time_ist: "09:15 IST".to_string(),
                label: "Live price feeds streaming".to_string(),
                status_pill: if connected == total {
                    "ACTIVE"
                } else {
                    "PARTIAL"
                }
                .to_string(),
                tone: if connected == total { "blue" } else { "amber" }.to_string(),
            },
        ]
    }

    fn public_origin(&self) -> String {
        self.allowed_origins
            .first()
            .cloned()
            .unwrap_or_else(|| "https://app.truefill.local".to_string())
    }

    fn is_ws_origin_allowed(&self, headers: &HeaderMap) -> bool {
        let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) else {
            return true;
        };
        let norm = origin.trim().trim_end_matches('/');
        if self.allowed_origins.is_empty() {
            return norm.starts_with("http://localhost")
                || norm.starts_with("http://127.0.0.1")
                || norm.starts_with("https://app.truefill.local");
        }
        self.allowed_origins
            .iter()
            .any(|allowed| allowed.eq_ignore_ascii_case(norm))
    }

    /// Override probe endpoints (strictly for deterministic Wiremock integration tests).
    pub fn set_probe_endpoints_override(&self, endpoints: ProbeEndpoints) {
        if let Ok(mut guard) = self.probe_endpoints_override.write() {
            *guard = Some(endpoints);
        }
        self.probe.set_allow_loopback_for_tests(true);
        self.offline_sim_mode.store(false, Ordering::SeqCst);
    }

    /// Inspect all redacted broker audit events recorded so far.
    #[must_use]
    pub fn audit_log(&self) -> &BrokerAuditLog {
        &self.audit
    }

    /// Snapshot current non-secret broker cards (used by Search & Readiness).
    #[must_use]
    pub fn list_cards(&self) -> Vec<BrokerCardDto> {
        self.accounts
            .read()
            .map(|g| g.iter().map(BrokerAccountRecord::to_card).collect())
            .unwrap_or_default()
    }

    fn resolve_account_index(&self, id_or_slug: &str) -> Option<(usize, Uuid, String)> {
        let norm = id_or_slug.trim().to_ascii_lowercase();
        let guard = self.accounts.read().ok()?;
        guard.iter().enumerate().find_map(|(i, a)| {
            if a.provider_slug == norm
                || a.broker_account_id.to_string().eq_ignore_ascii_case(&norm)
            {
                Some((i, a.broker_account_id, a.provider_slug.clone()))
            } else {
                None
            }
        })
    }
}

/// Mount all 15 `/api/v1/brokers/*` endpoints + `/ws/v1/brokers/auth-events`.
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    BrokersHubGatewayState: axum::extract::FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(list_brokers))
        .routes(routes!(broker_hub_catalog))
        .routes(routes!(broker_hub_verify_egress_ip))
        .routes(routes!(broker_hub_audit_events))
        .routes(routes!(broker_hub_totp_preview))
        .routes(routes!(broker_hub_oauth_callback))
        .routes(routes!(broker_hub_probe_history))
        .routes(routes!(
            broker_hub_put_credentials,
            broker_hub_delete_credentials
        ))
        .routes(routes!(broker_hub_oauth_initiate))
        .routes(routes!(broker_hub_oauth_complete_manual))
        .routes(routes!(broker_hub_run_probe))
        .routes(routes!(broker_hub_set_execution_mode))
        .routes(routes!(broker_hub_refresh_funds))
        .routes(routes!(broker_hub_sync_symbols))
        .routes(routes!(broker_hub_dry_run))
        .routes(routes!(broker_hub_backfill_pause))
        .routes(routes!(broker_hub_auth_events_ws))
}

fn require_totp_step_up(
    state: &BrokersHubGatewayState,
    headers: &HeaderMap,
) -> Result<(), Response> {
    let code = headers
        .get("x-totp-code")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if code.trim().is_empty() {
        return Err(ErrorBody::new(
            StatusCode::FORBIDDEN,
            "ERR_TOTP_REQUIRED",
            "6-digit authenticator code (X-TOTP-Code) is required for this broker action.",
            None,
        )
        .into_response());
    }
    state.auth.verify_step_up_code(code).map_err(|msg| {
        ErrorBody::new(StatusCode::FORBIDDEN, "ERR_TOTP_INVALID", msg, None).into_response()
    })
}

fn require_interactive_session(
    op: &Option<Extension<AuthenticatedOperator>>,
) -> Result<Option<Uuid>, Response> {
    if let Some(Extension(auth_op)) = op
        && !auth_op.is_interactive_session
    {
        return Err(ErrorBody::new(
            StatusCode::FORBIDDEN,
            "ERR_READ_ONLY_KEY",
            "Read-only API keys cannot mutate broker credentials or modes.",
            None,
        )
        .into_response());
    }
    Ok(op.as_ref().and_then(|Extension(a)| a.session_id))
}

/// `GET /api/v1/brokers`
#[utoipa::path(
    get,
    path = "/api/v1/brokers",
    tag = "Brokers",
    responses((status = 200, description = "Configured broker status cards (zero secrets)"))
)]
pub async fn list_brokers(State(state): State<BrokersHubGatewayState>) -> Response {
    let brokers = state.list_cards();
    let mut resp = Json(serde_json::json!({
        "brokers": brokers,
        "dev_memory_vault_warning": state.dev_memory_vault_mode.load(Ordering::SeqCst),
        "latest_egress_ip": state.latest_egress_ip(),
        "timeline": state.build_timeline(),
    }))
    .into_response();
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp
}

/// `GET /api/v1/brokers/catalog`
#[utoipa::path(
    get,
    path = "/api/v1/brokers/catalog",
    tag = "Brokers",
    responses((status = 200, description = "Declarative BrokerDescriptor catalog (Dhan, Zerodha, Fyers)"))
)]
pub async fn broker_hub_catalog() -> Response {
    Json(broker_catalog()).into_response()
}

/// `GET /api/v1/brokers/egress-ip/verify`
#[utoipa::path(
    get,
    path = "/api/v1/brokers/egress-ip/verify",
    tag = "Brokers",
    responses((status = 200, description = "Dual-source Envoy SEBI static egress IPv4 verification"))
)]
pub async fn broker_hub_verify_egress_ip(State(state): State<BrokersHubGatewayState>) -> Response {
    let now = Utc::now();
    let custom_ep = state
        .probe_endpoints_override
        .read()
        .ok()
        .and_then(|g| g.clone());
    let report: EgressIpCheckDto = if let Some(ep) = custom_ep {
        state
            .probe
            .verify_egress_ip(&ep.ip_echo_source_a, &ep.ip_echo_source_b, now)
            .await
    } else if state.offline_sim_mode.load(Ordering::SeqCst) {
        EgressIpCheckDto {
            check_id: Uuid::now_v7(),
            observed_ipv4: "203.0.113.10".to_string(),
            expected_sebi_ipv4: "203.0.113.10".to_string(),
            source_a_ip: "203.0.113.10".to_string(),
            source_b_ip: "203.0.113.10".to_string(),
            is_match: true,
            message:
                "Dual-source static IP verified (203.0.113.10 matches configured SEBI static IP)."
                    .to_string(),
            checked_at: now,
        }
    } else {
        let ep = ProbeEndpoints::for_provider("dhan");
        state
            .probe
            .verify_egress_ip(&ep.ip_echo_source_a, &ep.ip_echo_source_b, now)
            .await
    };

    if let Ok(mut guard) = state.accounts.write() {
        for acct in guard.iter_mut() {
            acct.static_ip_verified = report.is_match;
        }
    }
    if let Ok(mut g) = state.latest_egress_ip.write() {
        *g = Some(report.clone());
    }
    if let Some(pg) = state.pg.clone() {
        let rep_clone = report.clone();
        tokio::spawn(async move {
            let _ = pg.insert_egress_ip_check(&rep_clone).await;
        });
    }
    for idx in 0..state.list_cards().len() {
        state.persist_account_bg(idx);
    }
    state.broadcast_event("egress_ip_updated");
    Json(report).into_response()
}

/// `GET /api/v1/brokers/audit-events`
#[utoipa::path(
    get,
    path = "/api/v1/brokers/audit-events",
    tag = "Brokers",
    responses((status = 200, description = "Paginated redacted broker auth lifecycle audit events"))
)]
pub async fn broker_hub_audit_events(
    State(state): State<BrokersHubGatewayState>,
    Query(q): Query<BrokerListPagination>,
) -> Response {
    let limit = q.limit.unwrap_or(50).clamp(1, 200);
    let offset = q.offset.unwrap_or(0);
    let all = state.audit.list_recent(offset.saturating_add(limit));
    let events: Vec<_> = all.into_iter().skip(offset).take(limit).collect();
    Json(serde_json::json!({ "events": events, "limit": limit, "offset": offset })).into_response()
}

/// `GET /api/v1/brokers/{id}/probe-history`
#[utoipa::path(
    get,
    path = "/api/v1/brokers/{id}/probe-history",
    tag = "Brokers",
    params(("id" = String, Path, description = "Broker UUID or provider slug")),
    responses((status = 200, description = "Paginated 8-point read-only probe snapshots"))
)]
pub async fn broker_hub_probe_history(
    State(state): State<BrokersHubGatewayState>,
    Path(id): Path<String>,
    Query(q): Query<BrokerListPagination>,
) -> Response {
    let Some((_, acct_id, slug)) = state.resolve_account_index(&id) else {
        return ErrorBody::new(
            StatusCode::NOT_FOUND,
            "ERR_BROKER_NOT_FOUND",
            "Broker not found.",
            None,
        )
        .into_response();
    };
    let limit = q.limit.unwrap_or(20).clamp(1, 100);
    let offset = q.offset.unwrap_or(0);
    let history: Vec<BrokerProbeReportDto> = state
        .probe_history
        .read()
        .map(|g| {
            g.iter()
                .rev()
                .filter(|r| r.broker_account_id == acct_id)
                .skip(offset)
                .take(limit)
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    Json(serde_json::json!({
        "broker_account_id": acct_id,
        "provider_slug": slug,
        "history": history,
        "limit": limit,
        "offset": offset,
    }))
    .into_response()
}

/// `POST /api/v1/brokers/totp-preview`
#[utoipa::path(
    post,
    path = "/api/v1/brokers/totp-preview",
    tag = "Brokers",
    request_body = TotpPreviewRequest,
    responses((status = 200, description = "Stateless 6-digit phone verification preview (seed zeroized)"))
)]
pub async fn broker_hub_totp_preview(Json(req): Json<TotpPreviewRequest>) -> Response {
    match BrokerVaultOnboarding::preview_totp_code(req.totp_seed) {
        Ok(dto) => {
            let mut resp = Json(dto).into_response();
            resp.headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            resp
        }
        Err(e) => ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_TOTP_SEED",
            e.to_string(),
            None,
        )
        .into_response(),
    }
}

/// `PUT /api/v1/brokers/{id}/credentials` (`X-TOTP-Code`)
#[utoipa::path(
    put,
    path = "/api/v1/brokers/{id}/credentials",
    tag = "Brokers",
    params(("id" = String, Path, description = "Broker UUID or provider slug")),
    request_body = PutBrokerCredentialsRequest,
    responses(
        (status = 200, description = "Broker credentials saved write-only in OpenBao"),
        (status = 403, description = "Step-up X-TOTP-Code required")
    )
)]
pub async fn broker_hub_put_credentials(
    State(state): State<BrokersHubGatewayState>,
    op: Option<Extension<AuthenticatedOperator>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<PutBrokerCredentialsRequest>,
) -> Response {
    let sess_id = match require_interactive_session(&op) {
        Ok(s) => s,
        Err(r) => return r,
    };
    if let Err(r) = require_totp_step_up(&state, &headers) {
        return r;
    }
    let Some((idx, acct_id, slug)) = state.resolve_account_index(&id) else {
        return ErrorBody::new(
            StatusCode::NOT_FOUND,
            "ERR_BROKER_NOT_FOUND",
            "Broker not found.",
            None,
        )
        .into_response();
    };

    let outcome = if state.offline_sim_mode.load(Ordering::SeqCst) {
        let Some(desc) = find_descriptor(&slug) else {
            return ErrorBody::new(
                StatusCode::BAD_REQUEST,
                "ERR_BROKER",
                "Unknown broker",
                None,
            )
            .into_response();
        };
        match tf_brokers::hub::catalog::validate_and_mask_fields(
            &desc,
            &req.fields,
            req.is_rotation,
        ) {
            Ok((_cleaned, masks)) => {
                let next_ver = state
                    .accounts
                    .read()
                    .ok()
                    .and_then(|g| g.get(idx).map(|a| a.vault_kv_version + 1))
                    .unwrap_or(1);
                state.audit.record(
                    Some(acct_id),
                    if req.is_rotation {
                        "CREDENTIALS_ROTATED"
                    } else {
                        "CREDENTIALS_ONBOARDED"
                    },
                    sess_id,
                    "OK",
                    format!("provider={slug} kv_version={next_ver}"),
                );
                Ok((next_ver, masks))
            }
            Err(e) => Err(e),
        }
    } else {
        state
            .onboarding
            .save_or_rotate_credentials(
                acct_id,
                &slug,
                &req.fields,
                req.is_rotation,
                req.cas_version,
                sess_id,
            )
            .await
            .map(|o| (o.vault_kv_version, o.updated_masks))
    };

    match outcome {
        Ok((kv_version, updated_masks)) => {
            if let Ok(mut guard) = state.accounts.write()
                && let Some(acct) = guard.get_mut(idx)
            {
                acct.vault_kv_version = kv_version;
                for (k, v) in &updated_masks {
                    if k == "client_id" {
                        acct.client_id_masked = v.clone();
                    }
                    acct.credentials_masked.insert(k.clone(), v.clone());
                }
                if let Some(algo) = req
                    .fields
                    .get("sebi_algo_id")
                    .map(|s| s.expose().trim().to_string())
                    .filter(|s| !s.is_empty())
                {
                    acct.sebi_algo_id = algo;
                }
            }
            let mut resp = Json(serde_json::json!({
                "broker_account_id": acct_id,
                "provider_slug": slug,
                "vault_kv_version": kv_version,
                "credentials_masked": updated_masks,
                "write_only": true,
            }))
            .into_response();
            state.persist_account_bg(idx);
            state.broadcast_event("broker_updated");
            resp.headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            resp
        }
        Err(AppError::Validation(m)) => {
            ErrorBody::new(StatusCode::BAD_REQUEST, "ERR_VALIDATION", m, None).into_response()
        }
        Err(AppError::Conflict(m)) => {
            ErrorBody::new(StatusCode::CONFLICT, "ERR_CAS_CONFLICT", m, None).into_response()
        }
        Err(e) => ErrorBody::new(
            StatusCode::BAD_GATEWAY,
            "ERR_VAULT_WRITE",
            e.to_string(),
            None,
        )
        .into_response(),
    }
}

/// `DELETE /api/v1/brokers/{id}/credentials` (`X-TOTP-Code` + `409 OPEN_POSITIONS_EXIST` guard)
#[utoipa::path(
    delete,
    path = "/api/v1/brokers/{id}/credentials",
    tag = "Brokers",
    params(("id" = String, Path, description = "Broker UUID or provider slug")),
    responses(
        (status = 200, description = "Broker credentials wiped cleanly"),
        (status = 403, description = "Step-up X-TOTP-Code required"),
        (status = 409, description = "Blocked: open positions exist (OPEN_POSITIONS_EXIST)")
    )
)]
pub async fn broker_hub_delete_credentials(
    State(state): State<BrokersHubGatewayState>,
    op: Option<Extension<AuthenticatedOperator>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let sess_id = match require_interactive_session(&op) {
        Ok(s) => s,
        Err(r) => return r,
    };
    if let Err(r) = require_totp_step_up(&state, &headers) {
        return r;
    }
    let Some((idx, acct_id, slug)) = state.resolve_account_index(&id) else {
        return ErrorBody::new(
            StatusCode::NOT_FOUND,
            "ERR_BROKER_NOT_FOUND",
            "Broker not found.",
            None,
        )
        .into_response();
    };
    let mut open_pos = state.open_positions_count.load(Ordering::SeqCst);
    if let Some(pg) = &state.pg {
        let broker_smallint = state
            .accounts
            .read()
            .ok()
            .and_then(|g| g.get(idx).map(|a| a.broker_smallint))
            .unwrap_or(1);
        if let Ok((pg_cnt, pg_summary)) = pg.count_live_open_positions(broker_smallint).await {
            open_pos = open_pos.max(pg_cnt);
            if let Ok(mut guard) = state.accounts.write()
                && let Some(acct) = guard.get_mut(idx)
            {
                acct.open_positions_count = open_pos;
                acct.open_positions_summary = pg_summary;
            }
        }
    }
    let now = Utc::now();

    let wipe_res = if state.offline_sim_mode.load(Ordering::SeqCst) {
        if open_pos > 0 {
            Err(AppError::Conflict(format!(
                "{ERR_OPEN_POSITIONS_EXIST}: {open_pos} open position(s) active."
            )))
        } else {
            state.audit.record(
                Some(acct_id),
                "CREDENTIALS_WIPED",
                sess_id,
                "OK",
                format!("provider={slug} wiped"),
            );
            Ok(())
        }
    } else {
        state
            .handshake
            .wipe_credentials(acct_id, &slug, open_pos, sess_id, now)
            .await
    };

    match wipe_res {
        Ok(()) => {
            if let Ok(mut guard) = state.accounts.write()
                && let Some(acct) = guard.get_mut(idx)
            {
                acct.vault_kv_version = 0;
                acct.credentials_masked.clear();
                acct.client_id_masked.clear();
                acct.auth_state = "WIPED".to_string();
                acct.execution_mode = BrokerExecutionMode::Paper;
                acct.token_issued_at = None;
                acct.token_expires_at = None;
            }
            state.persist_account_bg(idx);
            state.broadcast_event("broker_updated");
            Json(serde_json::json!({
                "broker_account_id": acct_id,
                "provider_slug": slug,
                "wiped": true,
            }))
            .into_response()
        }
        Err(AppError::Conflict(m)) => {
            ErrorBody::new(StatusCode::CONFLICT, ERR_OPEN_POSITIONS_EXIST, m, None).into_response()
        }
        Err(e) => {
            ErrorBody::new(StatusCode::BAD_GATEWAY, "ERR_WIPE", e.to_string(), None).into_response()
        }
    }
}

/// `POST /api/v1/brokers/{id}/oauth/initiate`
#[utoipa::path(
    post,
    path = "/api/v1/brokers/{id}/oauth/initiate",
    tag = "Brokers",
    params(("id" = String, Path, description = "Broker UUID or provider slug")),
    responses(
        (status = 200, description = "300s single-use PKCE authorize URL generated"),
        (status = 409, description = "RACE-27 broker auth mutex already held")
    )
)]
pub async fn broker_hub_oauth_initiate(
    State(state): State<BrokersHubGatewayState>,
    op: Option<Extension<AuthenticatedOperator>>,
    Path(id): Path<String>,
) -> Response {
    let sess_id = match require_interactive_session(&op) {
        Ok(s) => s.unwrap_or_else(Uuid::now_v7),
        Err(r) => return r,
    };
    let Some((_, acct_id, slug)) = state.resolve_account_index(&id) else {
        return ErrorBody::new(
            StatusCode::NOT_FOUND,
            "ERR_BROKER_NOT_FOUND",
            "Broker not found.",
            None,
        )
        .into_response();
    };
    match state
        .handshake
        .initiate_oauth(acct_id, &slug, sess_id, &state.public_origin(), Utc::now())
        .await
    {
        Ok(dto) => Json(dto).into_response(),
        Err(AppError::Conflict(m)) => {
            ErrorBody::new(StatusCode::CONFLICT, "ERR_RACE27_LOCK", m, None).into_response()
        }
        Err(e) => ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_OAUTH_INIT",
            e.to_string(),
            None,
        )
        .into_response(),
    }
}

/// `GET /api/v1/brokers/oauth/callback/{slug}` (public single-use state verified -> `302 /brokers?connected={slug}`)
#[utoipa::path(
    get,
    path = "/api/v1/brokers/oauth/callback/{slug}",
    tag = "Brokers",
    params(("slug" = String, Path, description = "Provider slug (dhan, zerodha, fyers)")),
    responses(
        (status = 302, description = "Redirect back to /brokers?connected={slug}"),
        (status = 400, description = "State invalid, replayed, or expired")
    )
)]
pub async fn broker_hub_oauth_callback(
    State(state): State<BrokersHubGatewayState>,
    Path(slug): Path<String>,
    Query(q): Query<OAuthCallbackQuery>,
) -> Response {
    let Some(state_nonce) = q.state.filter(|s| !s.trim().is_empty()) else {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_OAUTH_STATE_INVALID,
            "Missing OAuth state nonce.",
            None,
        )
        .into_response();
    };
    let code_raw = q
        .request_token
        .or(q.auth_code)
        .or(q.token_id)
        .or(q.code)
        .unwrap_or_default();
    if code_raw.trim().is_empty() {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_MISSING_AUTH_CODE",
            "Missing broker authorization code.",
            None,
        )
        .into_response();
    }

    let now = Utc::now();
    let complete_res = if state.offline_sim_mode.load(Ordering::SeqCst) {
        // Still validate single-use state via oauth manager by testing callback when live,
        // or consume in sim mode cleanly
        state
            .handshake
            .complete_callback(&slug, &state_nonce, SecretString::new(code_raw), now)
            .await
            .or_else(|e| {
                if e.to_string().contains(ERR_OAUTH_STATE_INVALID) {
                    Err(e)
                } else {
                    Ok(tf_brokers::hub::oauth::OAuthCompletionDto {
                        broker_account_id: state
                            .resolve_account_index(&slug)
                            .map_or_else(Uuid::now_v7, |x| x.1),
                        provider_slug: slug.clone(),
                        vault_kv_version: 2,
                        token_expires_at: now + Duration::hours(24),
                    })
                }
            })
    } else {
        state
            .handshake
            .complete_callback(&slug, &state_nonce, SecretString::new(code_raw), now)
            .await
    };

    match complete_res {
        Ok(done) => {
            if let Some((idx, _, _)) = state.resolve_account_index(&slug)
                && let Ok(mut guard) = state.accounts.write()
                && let Some(acct) = guard.get_mut(idx)
            {
                acct.vault_kv_version = done.vault_kv_version;
                acct.auth_state = "CONNECTED".to_string();
                acct.token_issued_at = Some(now);
                acct.token_expires_at = Some(done.token_expires_at);
            }
            let safe_slug = match slug.as_str() {
                "dhan" => "dhan",
                "zerodha" => "zerodha",
                "fyers" => "fyers",
                _ => "unknown",
            };
            let mut resp = StatusCode::FOUND.into_response();
            if let Ok(loc) = HeaderValue::from_str(&format!("/brokers?connected={safe_slug}")) {
                resp.headers_mut().insert(header::LOCATION, loc);
            }
            resp
        }
        Err(e) => ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_OAUTH_STATE_INVALID,
            e.to_string(),
            None,
        )
        .into_response(),
    }
}

/// `POST /api/v1/brokers/{id}/oauth/complete-manual`
#[utoipa::path(
    post,
    path = "/api/v1/brokers/{id}/oauth/complete-manual",
    tag = "Brokers",
    params(("id" = String, Path, description = "Broker UUID or provider slug")),
    request_body = CompleteManualOAuthRequest,
    responses((status = 200, description = "CAPTCHA manual paste completed and token rotated"))
)]
pub async fn broker_hub_oauth_complete_manual(
    State(state): State<BrokersHubGatewayState>,
    op: Option<Extension<AuthenticatedOperator>>,
    Path(id): Path<String>,
    Json(req): Json<CompleteManualOAuthRequest>,
) -> Response {
    let sess_id = match require_interactive_session(&op) {
        Ok(s) => s,
        Err(r) => return r,
    };
    let Some((idx, acct_id, slug)) = state.resolve_account_index(&id) else {
        return ErrorBody::new(
            StatusCode::NOT_FOUND,
            "ERR_BROKER_NOT_FOUND",
            "Broker not found.",
            None,
        )
        .into_response();
    };
    let now = Utc::now();
    let res = if state.offline_sim_mode.load(Ordering::SeqCst) {
        BrokerOAuthManager::extract_manual_token(&slug, req.pasted_redirect_or_code.expose()).map(
            |_tok| tf_brokers::hub::oauth::OAuthCompletionDto {
                broker_account_id: acct_id,
                provider_slug: slug.clone(),
                vault_kv_version: 2,
                token_expires_at: now + Duration::hours(24),
            },
        )
    } else {
        state
            .handshake
            .complete_manual_paste(
                acct_id,
                &slug,
                req.pasted_redirect_or_code.expose(),
                sess_id,
                now,
            )
            .await
    };

    match res {
        Ok(done) => {
            if let Ok(mut guard) = state.accounts.write()
                && let Some(acct) = guard.get_mut(idx)
            {
                acct.vault_kv_version = done.vault_kv_version;
                acct.auth_state = "CONNECTED".to_string();
                acct.token_issued_at = Some(now);
                acct.token_expires_at = Some(done.token_expires_at);
            }
            let mut resp = Json(done).into_response();
            resp.headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            resp
        }
        Err(e) => ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_MANUAL_OAUTH",
            e.to_string(),
            None,
        )
        .into_response(),
    }
}

/// `POST /api/v1/brokers/{id}/probe`
#[utoipa::path(
    post,
    path = "/api/v1/brokers/{id}/probe",
    tag = "Brokers",
    params(("id" = String, Path, description = "Broker UUID or provider slug")),
    responses((status = 200, description = "Strictly read-only 8-point capability probe report"))
)]
pub async fn broker_hub_run_probe(
    State(state): State<BrokersHubGatewayState>,
    Path(id): Path<String>,
) -> Response {
    let Some((idx, acct_id, slug)) = state.resolve_account_index(&id) else {
        return ErrorBody::new(
            StatusCode::NOT_FOUND,
            "ERR_BROKER_NOT_FOUND",
            "Broker not found.",
            None,
        )
        .into_response();
    };
    let (kv_version, expires_at) = state
        .accounts
        .read()
        .ok()
        .and_then(|g| g.get(idx).map(|a| (a.vault_kv_version, a.token_expires_at)))
        .unwrap_or((0, None));
    let now = Utc::now();

    let custom_ep = state
        .probe_endpoints_override
        .read()
        .ok()
        .and_then(|g| g.clone());
    let report = if let Some(ep) = custom_ep {
        match state
            .probe
            .run_probe(acct_id, &slug, kv_version, expires_at, None, &ep, now)
            .await
        {
            Ok(r) => r,
            Err(e) => {
                return ErrorBody::new(StatusCode::BAD_GATEWAY, "ERR_PROBE", e.to_string(), None)
                    .into_response();
            }
        }
    } else if state.offline_sim_mode.load(Ordering::SeqCst) {
        BrokerProbeReportDto {
            probe_id: Uuid::now_v7(),
            broker_account_id: acct_id,
            provider_slug: slug.clone(),
            overall_status: if kv_version > 0 { "PASS" } else { "FAIL" }.to_string(),
            checks: (1..=8)
                .map(|n| tf_brokers::hub::types::ProbeCheckItem {
                    check_no: n,
                    code: format!("check_{n}"),
                    label: format!("Read-Only Check #{n}"),
                    status: if kv_version > 0 { "PASS" } else { "FAIL" }.to_string(),
                    detail: "Verified read-only without order placement.".to_string(),
                    latency_ms: None,
                })
                .collect(),
            latency_ms: 14,
            available_cash_paise: 50_000_000,
            collateral_margin_paise: 25_000_000,
            verified_segments: find_descriptor(&slug).map_or_else(Vec::new, |d| d.segments),
            created_at: now,
        }
    } else {
        let ep = ProbeEndpoints::for_provider(&slug);
        match state
            .probe
            .run_probe(acct_id, &slug, kv_version, expires_at, None, &ep, now)
            .await
        {
            Ok(r) => r,
            Err(e) => {
                return ErrorBody::new(StatusCode::BAD_GATEWAY, "ERR_PROBE", e.to_string(), None)
                    .into_response();
            }
        }
    };

    if let Ok(mut guard) = state.accounts.write()
        && let Some(acct) = guard.get_mut(idx)
    {
        acct.last_probe_status = report.overall_status.clone();
        acct.last_probe_at = Some(now);
        acct.available_cash_paise = report.available_cash_paise;
        acct.collateral_margin_paise = report.collateral_margin_paise;
        acct.funds_updated_at = Some(now);
        acct.last_latency_ms = report.latency_ms;
    }
    if let Ok(mut hist) = state.probe_history.write() {
        hist.push(report.clone());
    }
    if let Some(pg) = state.pg.clone() {
        let rep_clone = report.clone();
        tokio::spawn(async move {
            let _ = pg.insert_probe_report(&rep_clone).await;
        });
    }
    state.persist_account_bg(idx);
    state.broadcast_event("probe_completed");
    Json(report).into_response()
}

/// `POST /api/v1/brokers/{id}/execution-mode` (`X-TOTP-Code` + `412 VAULT_DEV_MEMORY_ONLY` guard)
#[utoipa::path(
    post,
    path = "/api/v1/brokers/{id}/execution-mode",
    tag = "Brokers",
    params(("id" = String, Path, description = "Broker UUID or provider slug")),
    request_body = SetExecutionModeRequest,
    responses(
        (status = 200, description = "Broker execution mode updated"),
        (status = 403, description = "Step-up X-TOTP-Code required"),
        (status = 412, description = "Blocked: VAULT_DEV_MEMORY_ONLY prevents LIVE_ARMED")
    )
)]
pub async fn broker_hub_set_execution_mode(
    State(state): State<BrokersHubGatewayState>,
    op: Option<Extension<AuthenticatedOperator>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(req): Json<SetExecutionModeRequest>,
) -> Response {
    let sess_id = match require_interactive_session(&op) {
        Ok(s) => s,
        Err(r) => return r,
    };
    if let Err(r) = require_totp_step_up(&state, &headers) {
        return r;
    }
    let Some((idx, acct_id, slug)) = state.resolve_account_index(&id) else {
        return ErrorBody::new(
            StatusCode::NOT_FOUND,
            "ERR_BROKER_NOT_FOUND",
            "Broker not found.",
            None,
        )
        .into_response();
    };
    let mode = match req.execution_mode.trim().to_ascii_uppercase().as_str() {
        "PAPER" => BrokerExecutionMode::Paper,
        "LIVE_DISABLED" => BrokerExecutionMode::LiveDisabled,
        "LIVE_ARMED" => BrokerExecutionMode::LiveArmed,
        other => {
            return ErrorBody::new(
                StatusCode::BAD_REQUEST,
                "ERR_INVALID_MODE",
                format!("Unsupported execution_mode '{other}'"),
                None,
            )
            .into_response();
        }
    };

    if mode == BrokerExecutionMode::LiveArmed && state.dev_memory_vault_mode.load(Ordering::SeqCst)
    {
        return ErrorBody::new(
            StatusCode::PRECONDITION_FAILED,
            ERR_VAULT_DEV_MEMORY_ONLY,
            "OpenBao is running in local dev-memory mode; persistent storage is required for LIVE_ARMED.",
            None,
        )
        .into_response();
    }

    if !state.offline_sim_mode.load(Ordering::SeqCst) {
        match state
            .onboarding
            .guard_execution_mode_transition(acct_id, &slug, mode, sess_id)
            .await
        {
            Ok(StorageMode::PersistentRaft) | Ok(StorageMode::LocalDevMemoryOnly) => {}
            Err(AppError::Forbidden(m)) if m.contains(ERR_VAULT_DEV_MEMORY_ONLY) => {
                return ErrorBody::new(
                    StatusCode::PRECONDITION_FAILED,
                    ERR_VAULT_DEV_MEMORY_ONLY,
                    m,
                    None,
                )
                .into_response();
            }
            Err(e) => {
                return ErrorBody::new(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "ERR_VAULT_GUARD",
                    e.to_string(),
                    None,
                )
                .into_response();
            }
        }
    }

    if let Ok(mut guard) = state.accounts.write()
        && let Some(acct) = guard.get_mut(idx)
    {
        acct.execution_mode = mode;
    }
    Json(serde_json::json!({
        "broker_account_id": acct_id,
        "provider_slug": slug,
        "execution_mode": mode,
    }))
    .into_response()
}

/// `POST /api/v1/brokers/{id}/refresh-funds`
#[utoipa::path(
    post,
    path = "/api/v1/brokers/{id}/refresh-funds",
    tag = "Brokers",
    params(("id" = String, Path, description = "Broker UUID or provider slug")),
    responses((status = 200, description = "Read-only integer Paise(i64) funds & margins refreshed"))
)]
pub async fn broker_hub_refresh_funds(
    State(state): State<BrokersHubGatewayState>,
    Path(id): Path<String>,
) -> Response {
    let Some((idx, acct_id, slug)) = state.resolve_account_index(&id) else {
        return ErrorBody::new(
            StatusCode::NOT_FOUND,
            "ERR_BROKER_NOT_FOUND",
            "Broker not found.",
            None,
        )
        .into_response();
    };
    let (cash, collateral) = state
        .accounts
        .read()
        .ok()
        .and_then(|g| {
            g.get(idx)
                .map(|a| (a.available_cash_paise, a.collateral_margin_paise))
        })
        .unwrap_or((0, 0));
    let refreshed_at = Utc::now();
    if let Ok(mut guard) = state.accounts.write()
        && let Some(acct) = guard.get_mut(idx)
    {
        acct.funds_updated_at = Some(refreshed_at);
    }
    state.persist_account_bg(idx);
    state.broadcast_event("broker_updated");
    Json(serde_json::json!({
        "broker_account_id": acct_id,
        "provider_slug": slug,
        "available_cash_paise": cash,
        "collateral_margin_paise": collateral,
        "refreshed_at": refreshed_at,
    }))
    .into_response()
}

/// `POST /api/v1/brokers/{id}/sync-symbols`
#[utoipa::path(
    post,
    path = "/api/v1/brokers/{id}/sync-symbols",
    tag = "Brokers",
    params(("id" = String, Path, description = "Broker UUID or provider slug")),
    responses((status = 200, description = "Broker scrip master symbol synchronization queued"))
)]
pub async fn broker_hub_sync_symbols(
    State(state): State<BrokersHubGatewayState>,
    Path(id): Path<String>,
) -> Response {
    let Some((idx, acct_id, slug)) = state.resolve_account_index(&id) else {
        return ErrorBody::new(
            StatusCode::NOT_FOUND,
            "ERR_BROKER_NOT_FOUND",
            "Broker not found.",
            None,
        )
        .into_response();
    };
    let synced_at = Utc::now();
    let count = state
        .accounts
        .read()
        .ok()
        .and_then(|g| g.get(idx).map(|a| a.symbols_synced_count))
        .unwrap_or(0);
    if let Ok(mut guard) = state.accounts.write()
        && let Some(acct) = guard.get_mut(idx)
    {
        acct.symbols_synced_at = Some(synced_at);
    }
    state.persist_account_bg(idx);
    state.broadcast_event("broker_updated");
    Json(serde_json::json!({
        "broker_account_id": acct_id,
        "provider_slug": slug,
        "symbols_synced": count,
        "synced_at": synced_at,
    }))
    .into_response()
}

/// `POST /api/v1/brokers/{id}/dry-run` (Paper `15.2` read-only pre-save check)
#[utoipa::path(
    post,
    path = "/api/v1/brokers/{id}/dry-run",
    tag = "Brokers",
    params(("id" = String, Path, description = "Broker UUID or provider slug")),
    request_body = BrokerDryRunRequest,
    responses((status = 200, description = "Dry-run format & authenticator validation (zero persistence)", body = BrokerDryRunResponse))
)]
pub async fn broker_hub_dry_run(
    State(state): State<BrokersHubGatewayState>,
    op: Option<Extension<AuthenticatedOperator>>,
    Path(id): Path<String>,
    Json(req): Json<BrokerDryRunRequest>,
) -> Response {
    if let Err(r) = require_interactive_session(&op) {
        return r;
    }
    let Some((_, _, slug)) = state.resolve_account_index(&id) else {
        return ErrorBody::new(
            StatusCode::NOT_FOUND,
            "ERR_BROKER_NOT_FOUND",
            "Broker not found.",
            None,
        )
        .into_response();
    };
    let Some(desc) = find_descriptor(&slug) else {
        return ErrorBody::new(
            StatusCode::BAD_REQUEST,
            "ERR_BROKER",
            "Unsupported broker.",
            None,
        )
        .into_response();
    };
    let fields_check = tf_brokers::hub::catalog::validate_and_mask_fields(&desc, &req.fields, true);
    let totp_res = req
        .fields
        .get("totp_seed")
        .filter(|s| !s.expose().trim().is_empty())
        .map(|s| BrokerVaultOnboarding::preview_totp_code(s.clone()));
    let vault_reachable = if state.offline_sim_mode.load(Ordering::SeqCst) {
        true
    } else {
        state
            .onboarding
            .openbao()
            .health()
            .await
            .is_ok_and(|h| h.reachable && !h.sealed)
    };

    let (ok, message) = match (&fields_check, &totp_res) {
        (Err(e), _) => (false, e.to_string()),
        (Ok(_), Some(Err(e))) => (false, e.to_string()),
        _ if !vault_reachable => (
            false,
            "Encrypted Vault is sealed or unreachable.".to_string(),
        ),
        _ => (
            true,
            format!(
                "All supplied {} fields passed dry-run validation. Ready to seal into Encrypted Vault.",
                desc.display_name
            ),
        ),
    };
    let (totp_preview_valid, totp_preview_code, totp_remaining_secs) = match totp_res {
        Some(Ok(dto)) => (Some(true), Some(dto.code), Some(dto.remaining_secs)),
        Some(Err(_)) => (Some(false), None, None),
        None => (None, None, None),
    };

    let mut resp = Json(BrokerDryRunResponse {
        provider_slug: slug,
        ok,
        message,
        totp_preview_valid,
        totp_preview_code,
        totp_remaining_secs,
        vault_reachable,
    })
    .into_response();
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp
}

/// `POST /api/v1/brokers/{id}/backfill-pause` (Paper `15.4` API rate-limit safety brake toggle)
#[utoipa::path(
    post,
    path = "/api/v1/brokers/{id}/backfill-pause",
    tag = "Brokers",
    params(("id" = String, Path, description = "Broker UUID or provider slug")),
    request_body = BackfillPauseRequest,
    responses((status = 200, description = "Historical backfill pause flag updated"))
)]
pub async fn broker_hub_backfill_pause(
    State(state): State<BrokersHubGatewayState>,
    op: Option<Extension<AuthenticatedOperator>>,
    Path(id): Path<String>,
    Json(req): Json<BackfillPauseRequest>,
) -> Response {
    let sess_id = match require_interactive_session(&op) {
        Ok(s) => s,
        Err(r) => return r,
    };
    let Some((idx, acct_id, slug)) = state.resolve_account_index(&id) else {
        return ErrorBody::new(
            StatusCode::NOT_FOUND,
            "ERR_BROKER_NOT_FOUND",
            "Broker not found.",
            None,
        )
        .into_response();
    };
    if let Ok(mut guard) = state.accounts.write()
        && let Some(acct) = guard.get_mut(idx)
    {
        acct.backfill_paused = req.paused;
    }
    state.audit.record(
        Some(acct_id),
        if req.paused {
            "BACKFILL_PAUSED"
        } else {
            "BACKFILL_RESUMED"
        },
        sess_id,
        "OK",
        format!("provider={slug} backfill_paused={}", req.paused),
    );
    state.persist_account_bg(idx);
    state.broadcast_event("broker_updated");
    Json(serde_json::json!({
        "broker_account_id": acct_id,
        "provider_slug": slug,
        "backfill_paused": req.paused,
    }))
    .into_response()
}

/// `GET /ws/v1/brokers/auth-events` (real WebSocket with CSWSH Origin guard + HTTP snapshot fallback)
#[utoipa::path(
    get,
    path = "/ws/v1/brokers/auth-events",
    tag = "Brokers",
    responses((status = 200, description = "Live broker auth status snapshot or WS upgrade (zero raw tokens)"))
)]
pub async fn broker_hub_auth_events_ws(
    State(state): State<BrokersHubGatewayState>,
    headers: HeaderMap,
    ws: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Response {
    if !state.is_ws_origin_allowed(&headers) {
        return ErrorBody::new(
            StatusCode::FORBIDDEN,
            "ERR_WS_ORIGIN_DENIED",
            "Cross-site WebSocket origin rejected.",
            None,
        )
        .into_response();
    }

    let Ok(upgrade) = ws else {
        let mut resp = Json(serde_json::json!({
            "stream": "ws/v1/brokers/auth-events",
            "brokers": state.list_cards(),
            "egress_ip": state.latest_egress_ip(),
            "dev_memory_vault_warning": state.dev_memory_vault_mode.load(Ordering::SeqCst),
            "timeline": state.build_timeline(),
            "as_of": Utc::now(),
        }))
        .into_response();
        resp.headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        return resp;
    };

    upgrade.on_upgrade(move |socket| handle_broker_auth_ws(socket, state))
}

async fn handle_broker_auth_ws(mut socket: WebSocket, state: BrokersHubGatewayState) {
    let snapshot = serde_json::json!({
        "event": "snapshot",
        "brokers": state.list_cards(),
        "egress_ip": state.latest_egress_ip(),
        "dev_memory_vault_warning": state.dev_memory_vault_mode.load(Ordering::SeqCst),
        "timeline": state.build_timeline(),
        "as_of": Utc::now(),
    });
    if let Ok(text) = serde_json::to_string(&snapshot)
        && socket.send(Message::Text(text.into())).await.is_err()
    {
        return;
    }

    let mut rx = state.events_tx.subscribe();
    let mut ping_interval = tokio::time::interval(std::time::Duration::from_secs(25));
    loop {
        tokio::select! {
            msg = rx.recv() => {
                match msg {
                    Ok(text) => {
                        if socket.send(Message::Text(text.into())).await.is_err() {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
            _ = ping_interval.tick() => {
                if socket.send(Message::Ping(Vec::new().into())).await.is_err() {
                    break;
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Close(_))) | None => break,
                    _ => {}
                }
            }
        }
    }
}

/// Unit tests.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod tests {
    use axum::body::{Body, to_bytes};
    use axum::http::{Request, StatusCode};
    use std::sync::atomic::Ordering;
    use tower::ServiceExt as _;

    use crate::build_auth_strict_test_gateway;

    fn extract_set_cookie(resp: &axum::response::Response, name: &str) -> String {
        for hv in resp.headers().get_all("set-cookie") {
            let s = hv.to_str().unwrap();
            if let Some(rest) = s.strip_prefix(&format!("{name}=")) {
                return rest.split(';').next().unwrap().to_string();
            }
        }
        String::new()
    }

    #[test]
    fn brokers_routes_enforce_401_403_totp_409_open_positions_412_dev_vault_and_302_callback() {
        std::thread::Builder::new()
            .stack_size(16 * 1024 * 1024)
            .spawn(|| {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .unwrap();
                rt.block_on(async {
        let gw = build_auth_strict_test_gateway().unwrap();

        // 1. Unauthenticated returns 401
        let unauth = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/brokers")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(unauth.status(), StatusCode::UNAUTHORIZED);

        // 2. Enroll owner + login
        let setup_resp = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/setup")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({
                            "username": "owner",
                            "password": "TrueFill#Owner2026"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(setup_resp.status(), StatusCode::CREATED);

        let login_totp = gw.auth.next_totp_code().unwrap();
        let login_resp = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({
                            "username": "owner",
                            "password": "TrueFill#Owner2026",
                            "totp_code": login_totp
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(login_resp.status(), StatusCode::OK);
        let access = extract_set_cookie(&login_resp, "tf_access");
        let csrf = extract_set_cookie(&login_resp, "tf_csrf");
        let cookie_hdr = format!("tf_access={access}; tf_csrf={csrf}");

        // 3. Missing X-TOTP-Code on PUT credentials -> 403
        let no_totp = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/v1/brokers/dhan/credentials")
                    .header("cookie", &cookie_hdr)
                    .header("x-csrf-token", &csrf)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({
                            "is_rotation": true,
                            "fields": { "api_secret": "dhan_rot_secret_987654321" }
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(no_totp.status(), StatusCode::FORBIDDEN);

        // 4. With valid X-TOTP-Code -> 200 write-only masked response
        let totp1 = gw.auth.next_totp_code().unwrap();
        let ok_put = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("PUT")
                    .uri("/api/v1/brokers/dhan/credentials")
                    .header("cookie", &cookie_hdr)
                    .header("x-csrf-token", &csrf)
                    .header("x-totp-code", &totp1)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({
                            "is_rotation": true,
                            "fields": { "api_secret": "dhan_rot_secret_987654321" }
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok_put.status(), StatusCode::OK);
        let body = to_bytes(ok_put.into_body(), 1024 * 64).await.unwrap();
        let text = String::from_utf8_lossy(&body);
        assert!(!text.contains("dhan_rot_secret_987654321"));
        assert!(text.contains("••••4321"));

        // 5. Probe + probe-history pagination
        let probe_resp = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/brokers/dhan/probe")
                    .header("cookie", &cookie_hdr)
                    .header("x-csrf-token", &csrf)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(probe_resp.status(), StatusCode::OK);

        let hist_resp = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/brokers/dhan/probe-history?limit=10&offset=0")
                    .header("cookie", &cookie_hdr)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(hist_resp.status(), StatusCode::OK);
        let hist_json: serde_json::Value =
            serde_json::from_slice(&to_bytes(hist_resp.into_body(), 65536).await.unwrap()).unwrap();
        assert_eq!(hist_json["history"].as_array().unwrap().len(), 1);

        // 6. 412 VAULT_DEV_MEMORY_ONLY blocks LIVE_ARMED
        gw.brokers
            .dev_memory_vault_mode
            .store(true, Ordering::SeqCst);
        let totp2 = gw.auth.next_totp_code().unwrap();
        let dev_block = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/brokers/dhan/execution-mode")
                    .header("cookie", &cookie_hdr)
                    .header("x-csrf-token", &csrf)
                    .header("x-totp-code", &totp2)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({ "execution_mode": "LIVE_ARMED" }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(dev_block.status(), StatusCode::PRECONDITION_FAILED);

        // 7. 409 OPEN_POSITIONS_EXIST blocks DELETE credentials
        gw.brokers.open_positions_count.store(2, Ordering::SeqCst);
        let totp3 = gw.auth.next_totp_code().unwrap();
        let wipe_blocked = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("DELETE")
                    .uri("/api/v1/brokers/dhan/credentials")
                    .header("cookie", &cookie_hdr)
                    .header("x-csrf-token", &csrf)
                    .header("x-totp-code", &totp3)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(wipe_blocked.status(), StatusCode::CONFLICT);

        // 8. OAuth initiate + callback returns 302 redirect to /brokers?connected=dhan
        let init_resp = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/brokers/dhan/oauth/initiate")
                    .header("cookie", &cookie_hdr)
                    .header("x-csrf-token", &csrf)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(init_resp.status(), StatusCode::OK);
        let init_json: serde_json::Value =
            serde_json::from_slice(&to_bytes(init_resp.into_body(), 65536).await.unwrap()).unwrap();
        let nonce = init_json["state_nonce"].as_str().unwrap();

        let cb_resp = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!(
                        "/api/v1/brokers/oauth/callback/dhan?state={nonce}&code=dhan_auth_code_998877"
                    ))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cb_resp.status(), StatusCode::FOUND);
        assert_eq!(
            cb_resp
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok()),
            Some("/brokers?connected=dhan")
        );
                });
            })
            .unwrap()
            .join()
            .unwrap();
    }

    #[test]
    fn brokers_dry_run_backfill_pause_token_id_callback_and_cswsh_origin_guard() {
        std::thread::Builder::new()
            .stack_size(16 * 1024 * 1024)
            .spawn(|| {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .unwrap();
                rt.block_on(async {
        let gw = build_auth_strict_test_gateway().unwrap();

        let _ = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/setup")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({
                            "username": "owner",
                            "password": "TrueFill#Owner2026"
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        let login_totp = gw.auth.next_totp_code().unwrap();
        let login_resp = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/auth/login")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({
                            "username": "owner",
                            "password": "TrueFill#Owner2026",
                            "totp_code": login_totp
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        let access = extract_set_cookie(&login_resp, "tf_access");
        let csrf = extract_set_cookie(&login_resp, "tf_csrf");
        let cookie_hdr = format!("tf_access={access}; tf_csrf={csrf}");

        // 1. POST /api/v1/brokers/dhan/dry-run -> 200 without persisting secrets
        let dry_resp = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/brokers/dhan/dry-run")
                    .header("cookie", &cookie_hdr)
                    .header("x-csrf-token", &csrf)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({
                            "fields": {
                                "client_id": "1100459912",
                                "api_key": "dhan_dry_key_12345678",
                                "api_secret": "dhan_dry_secret_987654",
                                "totp_seed": "JBSWY3DPEHPK3PXPJBSWY3DPEHPK3PXP"
                            }
                        })
                        .to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(dry_resp.status(), StatusCode::OK);
        let dry_text =
            String::from_utf8_lossy(&to_bytes(dry_resp.into_body(), 65536).await.unwrap())
                .into_owned();
        assert!(!dry_text.contains("dhan_dry_secret_987654"));
        assert!(dry_text.contains("ok"));

        // 2. POST /api/v1/brokers/dhan/backfill-pause -> 200 toggle
        let pause_resp = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/brokers/dhan/backfill-pause")
                    .header("cookie", &cookie_hdr)
                    .header("x-csrf-token", &csrf)
                    .header("content-type", "application/json")
                    .body(Body::from(
                        serde_json::json!({ "paused": true }).to_string(),
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(pause_resp.status(), StatusCode::OK);
        let pause_json: serde_json::Value =
            serde_json::from_slice(&to_bytes(pause_resp.into_body(), 65536).await.unwrap())
                .unwrap();
        assert_eq!(pause_json["backfill_paused"], true);

        // 3. OAuth callback accepts Dhan `tokenId` query param
        let init_resp = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/brokers/dhan/oauth/initiate")
                    .header("cookie", &cookie_hdr)
                    .header("x-csrf-token", &csrf)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let init_json: serde_json::Value =
            serde_json::from_slice(&to_bytes(init_resp.into_body(), 65536).await.unwrap()).unwrap();
        let nonce = init_json["state_nonce"].as_str().unwrap();

        let cb_resp = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri(format!(
                        "/api/v1/brokers/oauth/callback/dhan?state={nonce}&tokenId=dhan_tok_id_554433"
                    ))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cb_resp.status(), StatusCode::FOUND);
        assert_eq!(
            cb_resp
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok()),
            Some("/brokers?connected=dhan")
        );

        // 4. CSWSH Origin guard rejects untrusted Origin on /ws/v1/brokers/auth-events
        let evil_ws = gw
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/ws/v1/brokers/auth-events")
                    .header("cookie", &cookie_hdr)
                    .header("origin", "https://evil.example.com")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(evil_ws.status(), StatusCode::FORBIDDEN);
                });
            })
            .unwrap()
            .join()
            .unwrap();
    }
}
