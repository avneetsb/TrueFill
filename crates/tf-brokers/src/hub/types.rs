//! Non-secret Broker Integration Hub DTOs (`tf-p5-f3-t03`).
//! Strictly guarantees ZERO secret fields exist on any serializable hub view DTO.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Broker execution mode (`m0025` `broker_accounts.execution_mode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum BrokerExecutionMode {
    /// Simulated execution only (default on onboarding).
    Paper,
    /// Credentials stored; live execution disabled pending readiness.
    LiveDisabled,
    /// Armed for live real-money execution (blocked on `LocalDevMemoryOnly` Vault!).
    LiveArmed,
}

/// Supported OAuth/session-renewal mechanisms across Indian brokers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum OAuthFlowKind {
    /// Standard browser redirect with PKCE/state + CAPTCHA paste fallback.
    OAuthRedirect,
    /// Daily access token paste or OAuth redirect (e.g. Dhan HQ).
    AccessTokenOrOAuth,
    /// Automated TOTP assist with manual CAPTCHA redirect paste fallback.
    AutoTotpWithManualFallback,
}

/// Declarative credential field specification inside [`BrokerDescriptor`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldSpec {
    /// Logical key written to OpenBao KV v2 (`api_key`, `api_secret`, `client_id`, `totp_seed`).
    pub key: String,
    /// Plain-English UI form label.
    pub label: String,
    /// Whether input is masked and write-only (`true` for secrets/seeds).
    pub is_secret: bool,
    /// Regex validation hint for non-empty field values.
    pub regex_hint: String,
    /// Whether leaving the field blank during rotation preserves the existing KV v2 value.
    pub optional_on_rotate: bool,
}

/// Declarative provider metadata for one supported Indian broker.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrokerDescriptor {
    /// Canonical lowercase slug (`dhan`, `zerodha`, `fyers`).
    pub slug: String,
    /// Human-readable broker display name.
    pub display_name: String,
    /// TrueFill routing role badge (`F&O Primary`, `EQ Primary`, `Redundant Failover`).
    pub role_badge: String,
    /// Plain-English segment-lock subtitle shown on cards (`Paper 15.1`).
    #[serde(default)]
    pub segment_lock_subtitle: String,
    /// Active conviction slot allocation summary (`Paper 15.1`, e.g. `4 index chains + 16 F&O`).
    #[serde(default)]
    pub slots_summary: String,
    /// Supported exchange segments (`NSE`, `NFO`, `BSE`, `MCX`).
    pub segments: Vec<String>,
    /// Official broker developer portal setup URL.
    pub portal_setup_url: String,
    /// Redirect URI template for OAuth callback registration.
    pub redirect_uri_template: String,
    /// Postback / order-update URL template shown in setup checklist (`Paper 15.2`).
    #[serde(default)]
    pub postback_uri_template: String,
    /// Numbered plain-English setup steps shown in the onboarding wizard (`Paper 15.2`).
    #[serde(default)]
    pub portal_steps: Vec<String>,
    /// Required & rotatable onboarding credential fields.
    pub required_fields: Vec<FieldSpec>,
    /// Daily session authentication mechanism.
    pub oauth_flow_kind: OAuthFlowKind,
    /// Typical broker access-token validity window in hours.
    pub token_ttl_hours: u16,
    /// Daily Indian broker session expiry cutoff in IST (`06:00 IST`, etc.).
    pub daily_cutoff_ist: String,
    /// Whether SEBI static egress IP whitelisting (`HG-02`) is required for live orders.
    pub sebi_static_ip_required: bool,
}

/// Full provider catalog response (`GET /api/v1/brokers/catalog`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrokerCatalogDto {
    /// Supported Indian broker descriptors.
    pub providers: Vec<BrokerDescriptor>,
}

/// Non-secret summary card for a configured broker account (`GET /api/v1/brokers`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrokerCardDto {
    /// Account UUID (`m0008` `broker_account_id`).
    pub broker_account_id: Uuid,
    /// Canonical provider slug (`dhan`, `zerodha`, `fyers`).
    pub provider_slug: String,
    /// Plain-English display name.
    pub display_name: String,
    /// Routing role badge.
    pub role_badge: String,
    /// Current execution mode (`PAPER`, `LIVE_DISABLED`, `LIVE_ARMED`).
    pub execution_mode: BrokerExecutionMode,
    /// Current OpenBao KV v2 version (`0` when unconfigured).
    pub vault_kv_version: u32,
    /// Masked credential previews (`field -> ••••last4`, ZERO raw secrets).
    pub credentials_masked: BTreeMap<String, String>,
    /// Masked client identifier (`••••last4`).
    pub client_id_masked: String,
    /// Daily auth state (`CONNECTED`, `EXPIRING_SOON`, `EXPIRED`, `UNCONFIGURED`, `WIPED`).
    pub auth_state: String,
    /// Token issue timestamp (UTC).
    pub token_issued_at: Option<DateTime<Utc>>,
    /// Token expiry timestamp (UTC).
    pub token_expires_at: Option<DateTime<Utc>>,
    /// Last 8-point read-only probe outcome (`PASS`, `WARN`, `FAIL`, `UNKNOWN`).
    pub last_probe_status: String,
    /// Timestamp of last probe run (UTC).
    pub last_probe_at: Option<DateTime<Utc>>,
    /// Whether SEBI static egress IPv4 currently matches (`HG-02`).
    pub static_ip_verified: bool,
    /// Cached available cash balance in exact integer paise (`ARCH-09`).
    pub available_cash_paise: i64,
    /// Cached available collateral margin in exact integer paise (`ARCH-09`).
    pub collateral_margin_paise: i64,
    /// Non-secret SEBI registered algo identifier (`Paper 15.2`).
    #[serde(default)]
    pub sebi_algo_id: String,
    /// Segment-lock plain-English subtitle (`Paper 15.1`).
    #[serde(default)]
    pub segment_lock_subtitle: String,
    /// Conviction slot allocation summary (`Paper 15.1`).
    #[serde(default)]
    pub slots_summary: String,
    /// Last funds/margins refresh timestamp (UTC).
    #[serde(default)]
    pub funds_updated_at: Option<DateTime<Utc>>,
    /// Age of cached funds balance in seconds (`> 30` triggers stale warning on `Paper 15.4`).
    #[serde(default)]
    pub funds_stale_secs: u64,
    /// Daily contract master symbol count synced.
    #[serde(default)]
    pub symbols_synced_count: u32,
    /// Timestamp of last contract master sync (UTC).
    #[serde(default)]
    pub symbols_synced_at: Option<DateTime<Utc>>,
    /// Last measured REST round-trip latency in milliseconds.
    #[serde(default)]
    pub last_latency_ms: u32,
    /// Rolling 60s API quota utilization percent (`0..=100`).
    #[serde(default)]
    pub rate_limit_used_pct: u8,
    /// Rate-limit strike counter (`0..=3`, Fyers bans after 3 breaches/day).
    #[serde(default)]
    pub rate_limit_strikes: u8,
    /// Whether historical backfill is paused to reserve headroom for live exits.
    #[serde(default)]
    pub backfill_paused: bool,
    /// Open live intraday positions currently held at this broker (`409` wipe guard).
    #[serde(default)]
    pub open_positions_count: usize,
    /// Human-readable summaries of open live positions blocking disconnect.
    #[serde(default)]
    pub open_positions_summary: Vec<String>,
    /// Whether 18-char order-tag echo safety check passed.
    #[serde(default = "default_true")]
    pub order_tag_echo_ok: bool,
    /// Exact integer cash-to-total-margin ratio in basis points (`0..=10_000`, `5000` = 50.0%).
    #[serde(default)]
    pub cash_ratio_bps: u32,
    /// Depth feed label shown in capabilities matrix (`L5 · 3,000/sock`, `L5 + 20-Depth`, etc.).
    #[serde(default)]
    pub live_depth_label: String,
}

const fn default_true() -> bool {
    true
}

/// Redacted broker authentication lifecycle audit event (`GET /api/v1/brokers/audit-events`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrokerAuditEventDto {
    /// Monotonic event sequence id.
    pub event_id: u64,
    /// Target broker account UUID (if applicable).
    pub broker_account_id: Option<Uuid>,
    /// Lifecycle action (`CREDENTIALS_ROTATED`, `OAUTH_COMPLETED`, `PROBE_RUN`, `WIPED`, etc.).
    pub action: String,
    /// Initiating operator session UUID.
    pub actor_session_id: Option<Uuid>,
    /// Machine-readable result code (`OK`, `ERR_409_OPEN_POSITIONS`, `ERR_412_DEV_VAULT`, etc.).
    pub result_code: String,
    /// Scrubbed human-readable detail (zero secrets).
    pub detail_redacted: String,
    /// Creation timestamp (UTC).
    pub created_at: DateTime<Utc>,
}

/// Single check item inside an 8-point strictly read-only capability probe.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProbeCheckItem {
    /// Check index (`1..=8`).
    pub check_no: u8,
    /// Stable check code.
    pub code: String,
    /// Plain-English label.
    pub label: String,
    /// Verdict (`PASS`, `WARN`, `FAIL`).
    pub status: String,
    /// Redacted observation summary.
    pub detail: String,
    /// Optional per-check latency in milliseconds.
    #[serde(default)]
    pub latency_ms: Option<u32>,
}

/// Result of running the strictly read-only 8-point broker capability probe.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrokerProbeReportDto {
    /// Unique probe snapshot UUID.
    pub probe_id: Uuid,
    /// Target broker account UUID.
    pub broker_account_id: Uuid,
    /// Provider slug.
    pub provider_slug: String,
    /// Overall status (`PASS`, `WARN`, `FAIL`).
    pub overall_status: String,
    /// All 8 ordered read-only checks.
    pub checks: Vec<ProbeCheckItem>,
    /// Measured REST RTT latency in milliseconds.
    pub latency_ms: u32,
    /// Available cash margin parsed in exact integer paise (`i64`).
    pub available_cash_paise: i64,
    /// Available collateral margin parsed in exact integer paise (`i64`).
    pub collateral_margin_paise: i64,
    /// Entitled exchange segments verified by broker profile.
    pub verified_segments: Vec<String>,
    /// Probe completion timestamp (UTC).
    pub created_at: DateTime<Utc>,
}

/// Result of dual-source Envoy SEBI static egress IPv4 verification (`HG-02`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EgressIpCheckDto {
    /// Check UUID.
    pub check_id: Uuid,
    /// Consensus observed IPv4 string (or empty on consensus failure).
    pub observed_ipv4: String,
    /// Expected SEBI-whitelisted static IPv4.
    pub expected_sebi_ipv4: String,
    /// IPv4 returned by Source A (`api.ipify.org`).
    pub source_a_ip: String,
    /// IPv4 returned by Source B (`ifconfig.me/ip`).
    pub source_b_ip: String,
    /// True iff `source_a == source_b == expected_sebi_ipv4` (strict consensus).
    pub is_match: bool,
    /// Plain-English summary message.
    pub message: String,
    /// Check timestamp (UTC).
    pub checked_at: DateTime<Utc>,
}

/// Stateless Base32 phone-code preview response (`POST /api/v1/brokers/totp-preview`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TotpPreviewDto {
    /// Current 6-digit phone verification code.
    pub code: String,
    /// Seconds remaining until the next 30-second rotation (`1..=30`).
    pub remaining_secs: u8,
}

/// Mask a sensitive string into a non-reversible `••••last4` preview (never returns full value).
#[must_use]
pub fn mask_preview(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 4 {
        return "••••".to_string();
    }
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("••••{tail}")
}
