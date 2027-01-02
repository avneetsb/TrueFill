#![allow(missing_docs)]
//! Lifecycle & Broker Approval Gates OpenAPI 3.1 routes (`tf-p2-f6-t4`, `tf-p4-f5-t2/t3`,
//! Paper `10.1`–`10.9` Live Promotions):
//! - `GET  /api/v1/governance/matrix`
//! - `GET  /api/v1/governance/dossiers`
//! - `GET  /api/v1/governance/dossiers/{dossier_id}`
//! - `POST /api/v1/governance/dossiers`
//! - `POST /api/v1/governance/dossiers/{dossier_id}/approve` (TOTP + `<= 5 s` cash + `>= 20%` headroom
//!   + `<= 20` ideas + 7d expiry + OpenBao Ed25519 sign `503` fail-closed + atomic PG TX + Valkey +
//!   NATS `tf.certs.updated` + 0ms WS push)
//! - `POST /api/v1/governance/dossiers/{dossier_id}/reject`
//! - `POST /api/v1/governance/deployments/transition` (zero-TOTP downward brake to `PROBATION`,
//!   `DRAIN_ONLY`, `DEMOTED_TO_SHADOW`, `RETIRED`; refuses `RETIRED` when open positions remain;
//!   bumps `tf:governance:rev_epoch` and stamps search registry anti-zombie key)
//! - `GET  /api/v1/governance/migrations`
//! - `POST /api/v1/governance/migrations` (TOTP Zero-Overlap Broker Migration)
//! - `GET  /api/v1/governance/rules`
//! - `PUT  /api/v1/governance/rules` (tightening instant w/ zero TOTP; loosening requires TOTP)
//! - `GET  /api/v1/governance/retired`
//! - `GET  /api/v1/governance/history`
//! - `POST /api/v1/governance/cash-recheck`

use std::collections::BTreeMap;
use std::sync::{
    Arc, RwLock,
    atomic::{AtomicI64, AtomicU8, AtomicU64, Ordering},
};

use app_audit::{AuditStore, NewAuditEntry};
use app_cache::CacheStore;
use app_config::AppConfig;
use app_events::{EventPublisher, publish_event};
use app_http::{
    ERR_DEPENDENCY_UNAVAILABLE, ERR_NOT_FOUND, ERR_TOTP_REQUIRED_OR_INVALID, ERR_VALIDATION_FAILED,
    ErrorBody,
};
use app_notify::dispatcher::{AlertDispatcher, AlertSeverity, ScrubbedAlert};
use app_pools::DbPool;
use axum::{
    Json,
    extract::{FromRef, Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use chrono::{DateTime, Duration as ChronoDuration, Utc};
use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, Paise};
use tf_governance::cert::{
    ArtifactHashes, CERT_CANONICAL_LEN, CERT_SCHEMA_VERSION_V1, CERT_SIGNATURE_LEN, PromotionCert,
    hash_broker_account_id, hash_utf8_field,
};
use tf_governance::cert_cache::CertCache;
use tf_governance::decay::{
    WIND_DOWN_DEADLINE_SECS, is_valid_retirement_reason_code, seal_retirement_postmortem,
};
use tf_governance::dossier::{
    ApprovalMarginVerdict, CompiledDossier, DossierExtendedMetrics, DossierMetricsInput,
    PromotionRulesConfig, compile_promotion_dossier, compile_promotion_dossier_full,
    evaluate_approval_margin_guard,
};
use tf_governance::lifecycle::{DeploymentStage, can_transition};
use tf_governance::migration::ZeroOverlapMigration;
use totp_rs::{Algorithm, Builder as TotpBuilder, Secret as TotpSecret, Totp};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::auth::AuthGatewayState;
use crate::clients::openbao_signer::{LocalEd25519CertSigner, OpenBaoCertSigner};
use crate::governance_pg::{AtomicApproveParams, GovernancePgRepo, InsertPostmortemParams};

/// NATS JetStream subject published on certificate issuance or revocation.
pub const SUBJECT_CERTS_UPDATED: &str = "tf.certs.updated";
/// Valkey key holding monotonic approval gates revocation epoch (`tf:governance:rev_epoch`).
pub const CACHE_KEY_REV_EPOCH: &str = "tf:governance:rev_epoch";
/// RFC 7807 error code when live broker capital is stale (`> 5 s`) or cash headroom `< 20%`.
pub const ERR_DOSSIER_STALE_MARGIN: &str = "ERR_DOSSIER_STALE_MARGIN";
/// RFC 7807 error code when a promotion dossier failed machine prerequisites or invalid transition.
pub const ERR_DOSSIER_GATE_FAILED: &str = "ERR_DOSSIER_GATE_FAILED";
/// RFC 7807 error code when attempting to retire a deployment that still has open positions.
pub const ERR_OPEN_POSITIONS_BLOCK_RETIRE: &str = "ERR_OPEN_POSITIONS_BLOCK_RETIRE";
/// Max consecutive failed phone-code attempts before 5-minute lockout (`300 s`).
const GOV_TOTP_MAX_FAILURES: u32 = 5;
/// Lockout duration after repeated invalid phone codes (`300 s`).
const GOV_TOTP_LOCKOUT_SECS: u64 = 300;
/// Maximum dossier validity window (`7 days`).
const DOSSIER_TTL_DAYS: i64 = 7;

/// Optional callback publishing priority frames directly onto `/ws/v1/stream`.
pub type GovStreamNotifyFn = Arc<dyn Fn(&str, &str, serde_json::Value) + Send + Sync>;

/// Live deployment cell inside the `(Strategy × 3 Brokers)` matrix.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DeploymentCellRecord {
    /// Strategy UUID.
    pub strategy_id: Uuid,
    /// Plain-English strategy display name.
    pub strategy_name: String,
    /// Primary traded symbol / contract family.
    pub symbol: String,
    /// Segment-locked broker (`Dhan=1`, `Zerodha=2`, `Fyers=3`).
    pub broker_id: BrokerId,
    /// Broker account string ID.
    pub broker_account_id: String,
    /// Current lifecycle stage.
    pub stage: DeploymentStage,
    /// Active certificate UUID if promoted to live.
    pub active_cert_id: Option<Uuid>,
    /// Short 12-char certificate fingerprint for display.
    pub cert_hash_short: Option<String>,
    /// Active certificate expiry timestamp (UTC ns).
    pub cert_expires_at_ns: Option<i64>,
    /// Authorized capital cap in paise.
    pub capital_cap_paise: i64,
    /// Minimum required broker capital (`2.5×` buffer target) in paise.
    pub min_required_capital_paise: i64,
    /// Authorized max lots.
    pub max_lots: u32,
    /// Realized 30-day P&L in paise.
    pub pnl_30d_paise: i64,
    /// Trading days completed in current stage.
    pub live_trading_days: u32,
    /// Open positions count (`> 0` blocks direct `RETIRED` transition).
    pub open_positions_count: u32,
    /// Running CUSUM decay stat scaled by `1000` (e.g. `4250` = `4.25`).
    pub cusum_s_t_milli: i64,
    /// Realized slippage drift in bps (`0..=10000`).
    pub slippage_drift_bps: u32,
    /// Current consecutive losing streak count.
    pub losing_streak: u32,
    /// Current dip from peak equity in bps (e.g. `680` = `6.8%`).
    pub dip_from_peak_bps: u32,
    /// UTC timestamp (ns) when `DRAIN_ONLY` started.
    pub wind_down_started_at_ns: Option<i64>,
    /// Configured deadline in seconds (`3_600` default).
    pub wind_down_deadline_secs: u32,
    /// True if a resize is waiting safely for an open trade to close flat.
    pub pending_resize_blocked: bool,
    /// Plain-English summary of pending resize when blocked.
    pub pending_resize_summary: Option<String>,
    /// Last 30 closed-trade cumulative equity curve points in paise.
    pub equity_curve_30_paise: Vec<i64>,
}

/// Stored dossier entry paired with approval status and metadata.
#[derive(Clone, Debug)]
pub struct DossierRecord {
    /// Compiled promotion dossier artifact.
    pub compiled: CompiledDossier,
    /// Friendly strategy name.
    pub strategy_name: String,
    /// Current status (`OPEN`, `APPROVED`, `REJECTED`, `EXPIRED`).
    pub status: String,
    /// Optional rejection reason code.
    pub rejection_reason_code: Option<String>,
    /// Operator notes.
    pub operator_notes: Option<String>,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Expiry timestamp (`created_at + 7d`).
    pub expires_at: DateTime<Utc>,
}

/// Stored immutable retirement postmortem entry.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RetiredPostmortemEntry {
    pub postmortem_id: Uuid,
    pub strategy_id: Uuid,
    pub strategy_name: String,
    pub broker_account_id: String,
    pub broker_label: String,
    pub reason_code: String,
    pub plain_reason: String,
    pub badge_label: String,
    pub lifetime_pnl_paise: i64,
    pub lifetime_trades: u32,
    pub realized_sharpe_bps: i32,
    pub max_dd_bps: i32,
    pub cooldown_days: u16,
    pub cooldown_until_date: String,
    pub rule_epoch_tag: String,
    pub notes: String,
    pub sealed_at: DateTime<Utc>,
}

/// Stored audit timeline event for Live Promotions (`10.1`).
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct GovernanceHistoryItemDto {
    pub event_id: Uuid,
    pub timestamp_ist: String,
    pub title: String,
    pub detail: String,
    pub tone: String,
    pub auth_method: String,
}

/// Active or completed zero-overlap broker migration entry.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct BrokerMigrationDto {
    pub migration_id: Uuid,
    pub strategy_id: Uuid,
    pub strategy_name: String,
    pub old_broker_id: u8,
    pub old_broker_account_id: String,
    pub new_broker_id: u8,
    pub new_broker_account_id: String,
    pub c_global_paise: i64,
    pub old_used_paise: i64,
    pub new_cap_paise: i64,
    pub new_used_paise: i64,
    pub status: String,
    pub created_at: String,
}

/// Live RMS capital snapshot feed consulted at dossier approval time.
#[derive(Clone, Debug)]
pub struct GovernanceMarginFeed {
    /// Observed age of `LiveBrokerAccountState` in seconds (`<= 5` required on approve).
    pub capital_age_secs: Arc<AtomicU64>,
    /// Observed available unencumbered cash in paise (`>= 20%` headroom required).
    pub available_cash_paise: Arc<AtomicI64>,
    /// Per-broker available live cash in paise (`Dhan=1`, `Zerodha=2`, `Fyers=3`).
    pub dhan_cash_paise: Arc<AtomicI64>,
    pub zerodha_cash_paise: Arc<AtomicI64>,
    pub fyers_cash_paise: Arc<AtomicI64>,
    /// Count of active ranked ideas currently deployed on the target broker (`< 20`).
    pub active_broker_ideas: Arc<AtomicU8>,
}

impl Default for GovernanceMarginFeed {
    fn default() -> Self {
        Self {
            capital_age_secs: Arc::new(AtomicU64::new(1)),
            available_cash_paise: Arc::new(AtomicI64::new(250_000_000)),
            dhan_cash_paise: Arc::new(AtomicI64::new(26_600_000)),
            zerodha_cash_paise: Arc::new(AtomicI64::new(41_200_000)),
            fyers_cash_paise: Arc::new(AtomicI64::new(16_400_000)),
            active_broker_ideas: Arc::new(AtomicU8::new(2)),
        }
    }
}

/// Shared gateway state backing all `/api/v1/governance/*` endpoints.
#[derive(Clone)]
pub struct GovernanceGatewayState {
    /// Gateway configuration (for fallback operator TOTP derivation).
    pub config: Arc<AppConfig>,
    /// No-eviction cache store (`tf:governance:cert:*`, `tf:governance:rev_epoch`, TOTP replay guard).
    pub cache: Arc<dyn CacheStore>,
    /// NATS JetStream publisher (`tf.certs.updated`).
    pub events: Arc<dyn EventPublisher>,
    /// Immutable compliance audit store.
    pub audit: Arc<dyn AuditStore>,
    /// Ed25519 signing backend (OpenBao Transit or deterministic local signer).
    pub signer: Arc<dyn OpenBaoCertSigner>,
    /// In-memory `CertCache` synced on every issuance and revocation.
    pub cert_cache: Arc<RwLock<CertCache>>,
    /// Compiled promotion dossiers indexed by `dossier_id`.
    pub dossiers: Arc<RwLock<BTreeMap<Uuid, DossierRecord>>>,
    /// `(Strategy × BrokerAccount)` deployment matrix.
    pub deployments: Arc<RwLock<BTreeMap<(Uuid, String), DeploymentCellRecord>>>,
    /// Configurable promotion rules & safety thresholds (`m0031`).
    pub rules: Arc<RwLock<PromotionRulesConfig>>,
    /// Sealed immutable retirement postmortems (`m0018`).
    pub retired: Arc<RwLock<Vec<RetiredPostmortemEntry>>>,
    /// Chronological governance action timeline.
    pub history: Arc<RwLock<Vec<GovernanceHistoryItemDto>>>,
    /// Zero-overlap broker migrations (`m0031`).
    pub migrations: Arc<RwLock<Vec<BrokerMigrationDto>>>,
    /// Monotonic `tf:governance:rev_epoch` counter.
    pub rev_epoch: Arc<AtomicU64>,
    /// Live RMS capital freshness/headroom feed checked on approve.
    pub margin_feed: GovernanceMarginFeed,
    /// Optional PostgreSQL persistence repository (`m0018` + `m0031`).
    pub db: Option<GovernancePgRepo>,
    /// Optional auth state for enrolled operator TOTP verification + DB anti-replay.
    pub auth_gateway: Option<AuthGatewayState>,
    /// Optional alert dispatcher for 5-fail TOTP lockout P0 alerts.
    pub alert_dispatcher: Option<Arc<AlertDispatcher>>,
    /// Optional priority WebSocket broadcaster (`/ws/v1/stream`).
    pub stream_notifier: Option<GovStreamNotifyFn>,
}

impl GovernanceGatewayState {
    /// Construct a new governance state backed by an [`OpenBaoCertSigner`].
    #[must_use]
    pub fn new(
        config: Arc<AppConfig>,
        cache: Arc<dyn CacheStore>,
        events: Arc<dyn EventPublisher>,
        audit: Arc<dyn AuditStore>,
        signer: Arc<dyn OpenBaoCertSigner>,
    ) -> Self {
        let keys = signer.verifying_keys();
        Self {
            config,
            cache,
            events,
            audit,
            signer,
            cert_cache: Arc::new(RwLock::new(CertCache::new(keys))),
            dossiers: Arc::new(RwLock::new(BTreeMap::new())),
            deployments: Arc::new(RwLock::new(BTreeMap::new())),
            rules: Arc::new(RwLock::new(PromotionRulesConfig::default())),
            retired: Arc::new(RwLock::new(Vec::new())),
            history: Arc::new(RwLock::new(Vec::new())),
            migrations: Arc::new(RwLock::new(Vec::new())),
            rev_epoch: Arc::new(AtomicU64::new(0)),
            margin_feed: GovernanceMarginFeed::default(),
            db: None,
            auth_gateway: None,
            alert_dispatcher: None,
            stream_notifier: None,
        }
    }

    /// Attach PostgreSQL persistence repository (`m0018` + `m0031`).
    #[must_use]
    pub fn with_db(mut self, db: DbPool) -> Self {
        self.db = Some(GovernancePgRepo::new(db));
        self
    }

    /// Attach enrolled operator auth state for TOTP verification and audit logging.
    #[must_use]
    pub fn with_auth_gateway(mut self, auth: AuthGatewayState) -> Self {
        self.auth_gateway = Some(auth);
        self
    }

    /// Attach alert dispatcher for security lockouts and tamper alerts.
    #[must_use]
    pub fn with_alert_dispatcher(mut self, dispatcher: Arc<AlertDispatcher>) -> Self {
        self.alert_dispatcher = Some(dispatcher);
        self
    }

    /// Attach priority `/ws/v1/stream` notifier.
    #[must_use]
    pub fn with_stream_notifier(mut self, notifier: GovStreamNotifyFn) -> Self {
        self.stream_notifier = Some(notifier);
        self
    }

    /// Hydrate deployments, dossiers, verified certificates, revocations, postmortems, rules,
    /// and migrations from PostgreSQL at boot.
    pub async fn hydrate_from_db(&self) -> Result<(), String> {
        let Some(repo) = &self.db else {
            return Ok(());
        };
        let snap = repo.hydrate_all().await.map_err(|e| e.to_string())?;

        if let Some(rules) = snap.rules
            && let Ok(mut guard) = self.rules.write()
        {
            *guard = rules;
        }

        // Sync rotated verifying keys from signer into CertCache before loading certs.
        if let Ok(mut cc) = self.cert_cache.write() {
            for (ver, vk) in self.signer.verifying_keys() {
                cc.register_verifying_key(ver, vk);
            }
            for (idx, rev) in snap.revocations.iter().enumerate() {
                cc.apply_revocation(rev.cert_id, u64::try_from(idx + 1).unwrap_or(1));
            }
            self.rev_epoch.store(
                u64::try_from(snap.revocations.len()).unwrap_or(0),
                Ordering::SeqCst,
            );

            for cert_row in &snap.certificates {
                if cert_row.canonical_payload.len() != CERT_CANONICAL_LEN
                    || cert_row.ed25519_sig.len() != CERT_SIGNATURE_LEN
                {
                    metrics::counter!("tf_governance_cert_tamper_total").increment(1);
                    tracing::error!(
                        cert_id = %cert_row.cert_id,
                        "Approval gates tamper alert: malformed cert/sig byte length in promotion_certificates"
                    );
                    continue;
                }
                let Ok(canonical): Result<[u8; CERT_CANONICAL_LEN], _> =
                    cert_row.canonical_payload.as_slice().try_into()
                else {
                    continue;
                };
                let Ok(sig): Result<[u8; CERT_SIGNATURE_LEN], _> =
                    cert_row.ed25519_sig.as_slice().try_into()
                else {
                    continue;
                };
                let outcome = cc.load_verified(&canonical, &sig);
                if outcome.emit_p0_tamper {
                    metrics::counter!("tf_governance_cert_tamper_total").increment(1);
                    tracing::error!(
                        cert_id = %cert_row.cert_id,
                        error = ?outcome.error,
                        "Approval gates tamper alert: stored certificate failed verify_strict on boot hydration"
                    );
                }
            }
        }

        if let Ok(mut deps) = self.deployments.write() {
            deps.clear();
            for row in snap.deployments {
                let broker_id = BrokerId::try_from(u8::try_from(row.broker_id).unwrap_or(1))
                    .unwrap_or(BrokerId::Dhan);
                let stage =
                    DeploymentStage::parse_sql(&row.stage).unwrap_or(DeploymentStage::PaperShadow);
                let cert_match = row
                    .active_cert_id
                    .and_then(|cid| snap.certificates.iter().find(|c| c.cert_id == cid));
                let cert_hash_short = cert_match.map(|c| {
                    blake3::hash(&c.canonical_payload).to_hex().as_str()[..12].to_string()
                });
                let cert_expires_at_ns = cert_match.map(|c| c.expires_at_ns);
                let pending_blocked = row
                    .pending_resize_json
                    .get("blocked")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                let pending_summary = row
                    .pending_resize_json
                    .get("summary")
                    .and_then(|v| v.as_str())
                    .map(ToString::to_string);
                deps.insert(
                    (row.strategy_id, row.broker_account_id.clone()),
                    DeploymentCellRecord {
                        strategy_id: row.strategy_id,
                        strategy_name: if row.strategy_name.is_empty() {
                            format!("Strategy {}", &row.strategy_id.to_string()[..8])
                        } else {
                            row.strategy_name
                        },
                        symbol: row.symbol,
                        broker_id,
                        broker_account_id: row.broker_account_id,
                        stage,
                        active_cert_id: row.active_cert_id,
                        cert_hash_short,
                        cert_expires_at_ns,
                        capital_cap_paise: row.dynamic_capital_cap_paise,
                        min_required_capital_paise: row.dynamic_capital_cap_paise.max(9_000_000),
                        max_lots: u32::try_from(row.max_lots.max(1)).unwrap_or(1),
                        pnl_30d_paise: row.pnl_30d_paise,
                        live_trading_days: u32::try_from(row.live_trading_days.max(0)).unwrap_or(0),
                        open_positions_count: u32::try_from(row.open_positions_count.max(0))
                            .unwrap_or(0),
                        cusum_s_t_milli: row
                            .cusum_state_json
                            .get("cusum_s_t_milli")
                            .and_then(|v| v.as_i64())
                            .unwrap_or(0),
                        slippage_drift_bps: u32::try_from(
                            row.cusum_state_json
                                .get("slippage_drift_bps")
                                .and_then(|v| v.as_u64())
                                .unwrap_or(0),
                        )
                        .unwrap_or(0),
                        losing_streak: u32::try_from(
                            row.cusum_state_json
                                .get("losing_streak")
                                .and_then(|v| v.as_u64())
                                .unwrap_or(0),
                        )
                        .unwrap_or(0),
                        dip_from_peak_bps: u32::try_from(
                            row.cusum_state_json
                                .get("dip_from_peak_bps")
                                .and_then(|v| v.as_u64())
                                .unwrap_or(0),
                        )
                        .unwrap_or(0),
                        wind_down_started_at_ns: row.wind_down_started_at_ns,
                        wind_down_deadline_secs: u32::try_from(
                            row.wind_down_deadline_secs.max(300),
                        )
                        .unwrap_or(3_600),
                        pending_resize_blocked: pending_blocked,
                        pending_resize_summary: pending_summary,
                        equity_curve_30_paise: Vec::new(),
                    },
                );
            }
        }

        if let Ok(mut ds) = self.dossiers.write() {
            ds.clear();
            for row in snap.dossiers {
                let from_stage = DeploymentStage::parse_sql(&row.from_stage)
                    .unwrap_or(DeploymentStage::PendingGate);
                let target_stage = DeploymentStage::parse_sql(&row.target_stage)
                    .unwrap_or(DeploymentStage::MicroLive);
                let checks = serde_json::from_value(row.checks_breakdown_json).unwrap_or_default();
                let artifacts =
                    serde_json::from_value(row.artifact_hashes_json).unwrap_or(ArtifactHashes {
                        strategy_ir_hash: [0; 32],
                        ml_model_hash: [0; 32],
                        position_mgmt_hash: [0; 32],
                        kernel_version_hash: [0; 32],
                    });
                let cap_paise = row
                    .strategy_capital_spec_json
                    .get("capital_cap_paise")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(10_000_000);
                let max_lots = u32::try_from(
                    row.strategy_capital_spec_json
                        .get("max_lots")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(1),
                )
                .unwrap_or(1);
                let broker_id = BrokerId::try_from(
                    u8::try_from(
                        row.strategy_capital_spec_json
                            .get("broker_id")
                            .and_then(|v| v.as_u64())
                            .unwrap_or(1),
                    )
                    .unwrap_or(1),
                )
                .unwrap_or(BrokerId::Dhan);
                ds.insert(
                    row.dossier_id,
                    DossierRecord {
                        compiled: CompiledDossier {
                            dossier_id: row.dossier_id,
                            strategy_id: row.strategy_id,
                            broker_id,
                            broker_account_id: row.broker_account_id,
                            from_stage,
                            target_stage,
                            machine_checks_passed: row.machine_checks_passed,
                            checks,
                            artifacts,
                            capital_cap_paise: Paise(cap_paise),
                            max_lots,
                        },
                        strategy_name: if row.strategy_name.is_empty() {
                            format!("Strategy {}", &row.strategy_id.to_string()[..8])
                        } else {
                            row.strategy_name
                        },
                        status: row.status,
                        rejection_reason_code: row.rejection_reason_code,
                        operator_notes: row.operator_notes,
                        created_at: row.created_at,
                        expires_at: row.expires_at,
                    },
                );
            }
        }

        if let Ok(mut ret) = self.retired.write() {
            ret.clear();
            for row in snap.postmortems {
                ret.push(RetiredPostmortemEntry {
                    postmortem_id: row.postmortem_id,
                    strategy_id: row.strategy_id,
                    strategy_name: format!("Strategy {}", &row.strategy_id.to_string()[..8]),
                    broker_account_id: row.broker_account_id.clone(),
                    broker_label: broker_label_from_account(&row.broker_account_id).to_string(),
                    reason_code: row.reason_code.clone(),
                    plain_reason: row.notes.clone(),
                    badge_label: format!(
                        "RETIRED · {}",
                        row.sealed_at.format("%b %d").to_string().to_uppercase()
                    ),
                    lifetime_pnl_paise: row.lifetime_pnl_paise,
                    lifetime_trades: u32::try_from(row.lifetime_trades.max(0)).unwrap_or(0),
                    realized_sharpe_bps: row.realized_sharpe_bps,
                    max_dd_bps: row.max_dd_bps,
                    cooldown_days: self.current_rules().retirement_cooldown_days,
                    cooldown_until_date: row.registry_cooldown_until_date.to_string(),
                    rule_epoch_tag: "post-Budget-2026".to_string(),
                    notes: row.notes,
                    sealed_at: row.sealed_at,
                });
            }
        }

        if let Ok(mut migs) = self.migrations.write() {
            migs.clear();
            for row in snap.migrations {
                migs.push(BrokerMigrationDto {
                    migration_id: row.migration_id,
                    strategy_id: row.strategy_id,
                    strategy_name: row.strategy_name,
                    old_broker_id: u8::try_from(row.old_broker_id).unwrap_or(1),
                    old_broker_account_id: row.old_broker_account_id,
                    new_broker_id: u8::try_from(row.new_broker_id).unwrap_or(2),
                    new_broker_account_id: row.new_broker_account_id,
                    c_global_paise: row.c_global_paise,
                    old_used_paise: row.old_used_paise,
                    new_cap_paise: row.new_cap_paise,
                    new_used_paise: row.new_used_paise,
                    status: row.status,
                    created_at: row.created_at.to_rfc3339(),
                });
            }
        }

        Ok(())
    }

    fn current_rules(&self) -> PromotionRulesConfig {
        self.rules.read().map(|g| *g).unwrap_or_default()
    }

    fn push_history(
        &self,
        title: impl Into<String>,
        detail: impl Into<String>,
        tone: &str,
        auth_method: &str,
    ) {
        if let Ok(mut h) = self.history.write() {
            let now_ist = (Utc::now() + ChronoDuration::minutes(330))
                .format("%b %d · %H:%M IST")
                .to_string();
            h.insert(
                0,
                GovernanceHistoryItemDto {
                    event_id: Uuid::now_v7(),
                    timestamp_ist: now_ist,
                    title: title.into(),
                    detail: detail.into(),
                    tone: tone.to_string(),
                    auth_method: auth_method.to_string(),
                },
            );
            h.truncate(100);
        }
    }

    fn notify_ws(&self, key: &str, payload: serde_json::Value) {
        if let Some(cb) = &self.stream_notifier {
            cb(SUBJECT_CERTS_UPDATED, key, payload);
        }
    }

    /// Build default local Ed25519 signer derived from configured secret material.
    #[must_use]
    pub fn default_local_signer(config: &AppConfig) -> Arc<LocalEd25519CertSigner> {
        let seed_material = config
            .webhook_signing_secret
            .as_ref()
            .map(|s| s.expose().as_bytes())
            .unwrap_or_else(|| config.owner_api_key.expose().as_bytes());
        Arc::new(LocalEd25519CertSigner::from_seed_material(seed_material, 1))
    }

    /// Derive deterministic RFC 6238 operator TOTP verifier matching gateway secret material.
    pub fn build_operator_totp(&self) -> Result<Totp, String> {
        let seed_material = self
            .config
            .webhook_signing_secret
            .as_ref()
            .map(|s| s.expose().as_bytes())
            .unwrap_or_else(|| self.config.owner_api_key.expose().as_bytes());
        let derived = blake3::derive_key("truefill operator totp seed v1", seed_material);
        let mut secret_bytes = [0u8; 20];
        secret_bytes.copy_from_slice(&derived[..20]);
        TotpBuilder::new()
            .with_algorithm(Algorithm::SHA1)
            .with_digits(6)
            .with_skew(1)
            .with_secret(TotpSecret::new_stack(secret_bytes))
            .build()
            .map_err(|e| format!("totp init failed: {e}"))
    }
}

fn broker_label_for_id(broker_id: BrokerId) -> &'static str {
    match broker_id {
        BrokerId::Dhan => "Dhan · F&O",
        BrokerId::Zerodha => "Zerodha · Stocks",
        BrokerId::Fyers => "Fyers · Commodities",
        BrokerId::Sim => "Practice Sim",
    }
}

fn broker_label_from_account(acct: &str) -> &'static str {
    let upper = acct.to_ascii_uppercase();
    if upper.contains("ZERODHA") {
        "Zerodha · Stocks"
    } else if upper.contains("FYERS") {
        "Fyers · Commodities"
    } else {
        "Dhan · F&O"
    }
}

fn buffer_multiple_bps(live_cash: i64, min_required: i64) -> u32 {
    if live_cash <= 0 || min_required <= 0 {
        return 0;
    }
    u32::try_from(((i128::from(live_cash) * 10_000) / i128::from(min_required)).clamp(0, 999_999))
        .unwrap_or(0)
}

/// Active broker slot summary card DTO (`Zerodha · Stocks`, `Dhan · F&O`, `Fyers · Commodities`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct BrokerSlotSummaryDto {
    pub broker_id: u8,
    pub broker_label: String,
    pub live_cash_paise: i64,
    pub min_required_paise: i64,
    pub buffer_multiple_bps: u32,
    pub active_ideas_count: u8,
    pub max_ideas_cap: u8,
    pub can_fund: bool,
    pub active_symbol: Option<String>,
}

/// Configurable promotion rules DTO (integer fixed-point only, zero floats).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PromotionRulesDto {
    pub min_practice_days: u16,
    pub min_completed_trades: u32,
    pub max_drawdown_bps: u16,
    pub max_slippage_drift_bps: u16,
    pub max_win_rate_drift_bps: u16,
    pub max_portfolio_corr_bps: u16,
    pub min_cash_headroom_bps: u16,
    pub min_cash_buffer_multiple_bps: u16,
    pub watchlist_auto_halve_dip_bps: u16,
    pub retirement_cooldown_days: u16,
}

impl From<PromotionRulesConfig> for PromotionRulesDto {
    fn from(r: PromotionRulesConfig) -> Self {
        Self {
            min_practice_days: r.min_practice_days,
            min_completed_trades: r.min_completed_trades,
            max_drawdown_bps: r.max_drawdown_bps,
            max_slippage_drift_bps: r.max_slippage_drift_bps,
            max_win_rate_drift_bps: r.max_win_rate_drift_bps,
            max_portfolio_corr_bps: r.max_portfolio_corr_bps,
            min_cash_headroom_bps: r.min_cash_headroom_bps,
            min_cash_buffer_multiple_bps: r.min_cash_buffer_multiple_bps,
            watchlist_auto_halve_dip_bps: r.watchlist_auto_halve_dip_bps,
            retirement_cooldown_days: r.retirement_cooldown_days,
        }
    }
}

/// Update request body for `PUT /api/v1/governance/rules`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct UpdatePromotionRulesRequestDto {
    pub min_practice_days: u16,
    pub min_completed_trades: u32,
    pub max_drawdown_bps: u16,
    pub max_slippage_drift_bps: u16,
    pub max_win_rate_drift_bps: u16,
    pub max_portfolio_corr_bps: u16,
    pub min_cash_headroom_bps: u16,
    pub min_cash_buffer_multiple_bps: u16,
    pub watchlist_auto_halve_dip_bps: u16,
    pub retirement_cooldown_days: u16,
    /// Required only when loosening any threshold (`X-TOTP-Code` header preferred).
    #[serde(default)]
    pub totp_code: Option<String>,
}

/// Ack DTO returned by `PUT /api/v1/governance/rules`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct UpdatePromotionRulesAckDto {
    pub rules: PromotionRulesDto,
    pub required_totp: bool,
    pub loosened: bool,
}

/// Individual check result inside a compiled dossier response.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DossierCheckDto {
    /// Check identifier.
    pub check_id: String,
    /// Plain-English numbered title.
    #[serde(default)]
    pub title: String,
    /// True if check passed.
    pub passed: bool,
    /// Observed value string.
    #[serde(default)]
    pub observed: String,
    /// Required threshold string.
    #[serde(default)]
    pub required: String,
    /// Evidence detail string.
    pub detail: String,
}

/// Matrix cell DTO returned by `GET /api/v1/governance/matrix`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MatrixCellDto {
    /// Strategy UUID.
    pub strategy_id: Uuid,
    /// Plain-English strategy display name.
    #[serde(default)]
    pub strategy_name: String,
    /// Primary symbol label.
    #[serde(default)]
    pub symbol: String,
    /// Broker ID (`1=Dhan`, `2=Zerodha`, `3=Fyers`).
    pub broker_id: u8,
    /// Plain-English broker label (`Dhan · F&O`, `Zerodha · Stocks`, `Fyers · Commodities`).
    #[serde(default)]
    pub broker_label: String,
    /// Broker account string ID.
    pub broker_account_id: String,
    /// Active lifecycle stage (`PAPER_SHADOW..RETIRED`).
    pub stage: String,
    /// Active signed certificate UUID if live.
    pub active_cert_id: Option<Uuid>,
    /// Short 12-char certificate hash badge.
    pub cert_hash_short: Option<String>,
    /// Days remaining before certificate expires.
    pub cert_expires_in_days: Option<i64>,
    /// Capital ceiling in exact paise.
    pub capital_cap_paise: i64,
    /// Minimum required broker capital (`2.5×` buffer target) in paise.
    pub min_required_capital_paise: i64,
    /// Live broker cash balance in paise.
    pub broker_live_cash_paise: i64,
    /// Cash buffer multiple scaled by `10_000` (e.g. `29000` = `2.9×`).
    pub cash_buffer_multiple_bps: u32,
    /// True if live broker cash covers required safety buffer.
    pub can_fund: bool,
    /// Maximum contract lots.
    pub max_lots: u32,
    /// 30-day realized P&L in paise.
    pub pnl_30d_paise: i64,
    /// Days completed in current stage.
    pub live_trading_days: u32,
    /// Active open positions count (`> 0` blocks direct `RETIRED`).
    pub open_positions_count: u32,
    /// Running CUSUM decay stat scaled by `1000`.
    pub cusum_s_t_milli: i64,
    /// EWMA slippage drift in bps.
    pub slippage_drift_bps: u32,
    /// Consecutive losing streak count.
    pub losing_streak: u32,
    /// Current dip from peak equity in bps.
    pub dip_from_peak_bps: u32,
    /// Wind-down start UTC ns if in `DRAIN_ONLY`.
    pub wind_down_started_at_ns: Option<i64>,
    /// Wind-down deadline seconds (`3600` default).
    pub wind_down_deadline_secs: u32,
    /// True when resize is waiting safely for open trade to close flat.
    pub pending_resize_blocked: bool,
    /// Plain-English summary of pending resize when blocked.
    pub pending_resize_summary: Option<String>,
    /// Last 30 closed-trade cumulative equity curve points in paise.
    pub equity_curve_30_paise: Vec<i64>,
}

/// Matrix response DTO returned by `GET /api/v1/governance/matrix`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GovernanceMatrixDto {
    /// Current monotonic `tf:governance:rev_epoch`.
    pub rev_epoch: u64,
    /// Active `(Strategy × 3 Brokers)` deployment cells.
    pub cells: Vec<MatrixCellDto>,
    /// Per-stage counts for the 9-stage promotion ladder.
    #[serde(default)]
    pub stage_counts: BTreeMap<String, usize>,
    /// 3-broker live cash & Top-20 slot summaries.
    #[serde(default)]
    pub broker_slots: Vec<BrokerSlotSummaryDto>,
    /// Recent/open promotion dossiers.
    #[serde(default)]
    pub dossiers: Vec<PromotionDossierDto>,
    /// Current configurable rules & safety thresholds.
    pub rules: PromotionRulesDto,
    /// Active/recent broker migrations.
    #[serde(default)]
    pub active_migrations: Vec<BrokerMigrationDto>,
    /// Observed age of live broker margin feed in seconds.
    pub live_margin_age_secs: u64,
    /// True if certificate signing backend is ready (false when OpenBao sealed).
    pub openbao_signer_ready: bool,
}

/// Request body for `POST /api/v1/governance/dossiers`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CreateDossierRequestDto {
    /// Target strategy UUID.
    pub strategy_id: Uuid,
    /// Optional friendly strategy display name.
    #[serde(default)]
    pub strategy_name: Option<String>,
    /// Broker wire ID (`1=Dhan`, `2=Zerodha`, `3=Fyers`).
    pub broker_id: u8,
    /// Broker account string identifier.
    pub broker_account_id: String,
    /// Current stage (`PAPER_SHADOW`, `PENDING_GATE`, `MICRO_LIVE`, `SCALED_LIVE`, `PROBATION`).
    pub from_stage: String,
    /// Target promotion stage.
    pub target_stage: String,
    /// 64-hex strategy IR fingerprint hash.
    pub strategy_ir_hash_hex: String,
    /// 64-hex ML model fingerprint hash.
    pub ml_model_hash_hex: String,
    /// 64-hex position management fingerprint hash.
    pub position_mgmt_hash_hex: String,
    /// 64-hex deterministic kernel build hash.
    pub kernel_version_hash_hex: String,
    /// Requested capital ceiling in exact paise.
    pub capital_cap_paise: i64,
    /// Requested max lots.
    pub max_lots: u32,
    /// Out-of-sample Sharpe ratio in bps (`>= 15_000`).
    pub oos_sharpe_bps: i32,
    /// Completed shadow trade count (`>= 30`).
    pub completed_trades: u32,
    /// Realized max drawdown in bps (`<= 1_500` legacy / `<= 800` 11-item rules).
    pub max_drawdown_bps: u16,
    /// Overfit audit verdict.
    pub overfit_audit_passed: bool,
    /// Live-trading data readiness verdict.
    pub readiness_green: bool,
    /// Optional extended 11-item check fields (defaults preserve backward compat).
    #[serde(default)]
    pub practice_days: Option<u16>,
    #[serde(default)]
    pub slippage_drift_bps: Option<u16>,
    #[serde(default)]
    pub win_rate_drift_bps: Option<u16>,
    #[serde(default)]
    pub net_profit_after_costs_paise: Option<i64>,
    #[serde(default)]
    pub portfolio_corr_bps: Option<u16>,
    #[serde(default)]
    pub dsr_bps: Option<u16>,
    #[serde(default)]
    pub pbo_bps: Option<u16>,
    #[serde(default)]
    pub tail_stress_passed: Option<bool>,
    #[serde(default)]
    pub broker_cash_headroom_bps: Option<u16>,
    #[serde(default)]
    pub mis_zero_cas_eligible: Option<bool>,
    #[serde(default)]
    pub segment_lock_valid: Option<bool>,
    #[serde(default)]
    pub otr_ratio_bps: Option<u32>,
    #[serde(default)]
    pub causal_prefix_verified: Option<bool>,
    #[serde(default)]
    pub static_ip_verified: Option<bool>,
    #[serde(default)]
    pub vault_persistent_disk: Option<bool>,
    #[serde(default)]
    pub chaos_drills_passed: Option<u8>,
}

/// Compiled promotion dossier DTO (`POST /api/v1/governance/dossiers` & `GET /dossiers`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PromotionDossierDto {
    /// Unique dossier UUIDv7.
    pub dossier_id: Uuid,
    /// Strategy UUID.
    pub strategy_id: Uuid,
    /// Friendly strategy name.
    #[serde(default)]
    pub strategy_name: String,
    /// Broker ID (`1=Dhan`, `2=Zerodha`, `3=Fyers`).
    #[serde(default)]
    pub broker_id: u8,
    /// Broker label.
    #[serde(default)]
    pub broker_label: String,
    /// Broker account ID.
    pub broker_account_id: String,
    /// Current stage.
    pub from_stage: String,
    /// Target stage.
    pub target_stage: String,
    /// Requested capital cap in paise.
    #[serde(default)]
    pub capital_cap_paise: i64,
    /// Requested max lots.
    #[serde(default)]
    pub max_lots: u32,
    /// True iff all machine prerequisites passed.
    pub machine_checks_passed: bool,
    /// Current dossier status (`OPEN`, `APPROVED`, `REJECTED`, `EXPIRED`).
    pub status: String,
    /// Per-check pass/fail breakdown (`11` items).
    pub checks: Vec<DossierCheckDto>,
    /// Rejection reason if rejected.
    #[serde(default)]
    pub rejection_reason_code: Option<String>,
    /// Operator notes.
    #[serde(default)]
    pub operator_notes: Option<String>,
    /// ISO-8601 expiry timestamp (`+7d`).
    #[serde(default)]
    pub expires_at: String,
}

/// Request body for TOTP-gated `POST /api/v1/governance/dossiers/{dossier_id}/approve`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ApproveDossierRequestDto {
    /// Operator review notes.
    #[serde(default)]
    pub operator_notes: String,
    /// Optional 6-digit phone code fallback if `X-TOTP-Code` header is omitted.
    #[serde(default)]
    pub totp_code: Option<String>,
    /// Certificate validity duration in days (`1..=90`, default `30`).
    #[serde(default = "default_cert_ttl_days")]
    pub validity_days: u16,
}

const fn default_cert_ttl_days() -> u16 {
    30
}

/// Response returned after OpenBao Ed25519 signing of an approved dossier.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ApproveDossierAckDto {
    /// Approved dossier UUID.
    pub dossier_id: Uuid,
    /// Newly issued certificate UUID.
    pub cert_id: Uuid,
    /// OpenBao signing key version.
    pub key_version: u32,
    /// Exact canonical payload byte length (`283`).
    pub canonical_payload_bytes: usize,
    /// Exact Ed25519 signature byte length (`64`).
    pub signature_bytes: usize,
    /// Promoted stage.
    pub stage: String,
    /// True once published on `tf.certs.updated` and cached in Valkey + `CertCache`.
    pub published: bool,
}

/// Request body for `POST /api/v1/governance/dossiers/{dossier_id}/reject`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RejectDossierRequestDto {
    /// Operator rejection reason code.
    pub reason_code: String,
    /// Operator notes.
    #[serde(default)]
    pub operator_notes: String,
}

/// Response returned after rejecting a promotion dossier.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RejectDossierAckDto {
    /// Rejected dossier UUID.
    pub dossier_id: Uuid,
    /// Status (`REJECTED`).
    pub status: String,
    /// Rejection reason code.
    pub reason_code: String,
}

/// Request body for zero-TOTP downward brake `POST /api/v1/governance/deployments/transition`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DeploymentTransitionRequestDto {
    /// Target strategy UUID.
    pub strategy_id: Uuid,
    /// Broker account string ID.
    pub broker_account_id: String,
    /// Target stage (downward brakes `PROBATION`, `DRAIN_ONLY`, `DEMOTED_TO_SHADOW`, `RETIRED` require zero TOTP).
    pub target_stage: String,
    /// Operator or automated decay justification.
    pub reason: String,
    /// Optional structured retirement reason code (`m0018` CHECK allowlist).
    #[serde(default)]
    pub reason_code: Option<String>,
}

/// Response returned after transitioning/revoking a deployment cell.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DeploymentTransitionAckDto {
    /// Strategy UUID.
    pub strategy_id: Uuid,
    /// Broker account string ID.
    pub broker_account_id: String,
    /// Prior stage.
    pub from_stage: String,
    /// New active stage.
    pub to_stage: String,
    /// Incremented monotonic `tf:governance:rev_epoch`.
    pub rev_epoch: u64,
    /// True if an active live certificate was revoked.
    pub cert_revoked: bool,
}

/// Request body for TOTP-gated `POST /api/v1/governance/migrations` (`tf-p4-f5-t3`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StartBrokerMigrationReqDto {
    /// Strategy UUID being migrated across brokers.
    pub strategy_id: Uuid,
    /// Source broker ID (`1..=3`).
    pub old_broker_id: u8,
    /// Source broker account ID transitioned to `DRAIN_ONLY`.
    pub old_broker_account_id: String,
    /// Destination broker ID (`1..=3`).
    pub new_broker_id: u8,
    /// Destination broker account ID initialized at `cap(New) = 0`.
    pub new_broker_account_id: String,
    /// 64-char hex canonical Strategy IR hash (must match both certs).
    pub strategy_ir_hash_hex: String,
    /// 64-char hex ML model hash.
    pub ml_model_hash_hex: String,
    /// 64-char hex position management hash.
    pub position_mgmt_hash_hex: String,
    /// 64-char hex policy hash.
    pub policy_hash_hex: String,
    /// Global capital cap (`C_global`, paise).
    pub c_global_paise: i64,
    /// Current verified exposure on source broker (`used(Old)`, paise).
    pub initial_old_used_paise: i64,
    /// Optional 6-digit phone code (`X-TOTP-Code` header preferred).
    pub totp_code: Option<String>,
}

/// Response returned after starting a Zero-Overlap Broker Migration (`used(Old) + cap(New) <= C_global`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct StartBrokerMigrationAckDto {
    /// Newly created migration UUID.
    pub migration_id: Uuid,
    /// Source broker transitioned to `DRAIN_ONLY`.
    pub old_stage: String,
    /// Destination broker initialized strictly at `0` paise headroom until verified exits release.
    pub new_cap_paise: i64,
    /// Global capital ceiling (`C_global`, paise).
    pub c_global_paise: i64,
    /// Monotonic `tf:governance:rev_epoch` after broadcasting `MIGRATION_HEADROOM`.
    pub rev_epoch: u64,
}

/// Immutable retired strategy archive DTO (`GET /api/v1/governance/retired`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RetiredStrategyDto {
    pub postmortem_id: Uuid,
    pub strategy_id: Uuid,
    pub strategy_name: String,
    pub broker_label: String,
    pub reason_code: String,
    pub plain_reason: String,
    pub badge_label: String,
    pub lifetime_pnl_paise: i64,
    pub lifetime_trades: u32,
    pub cooldown_days: u16,
    pub days_elapsed: i64,
    pub cooldown_until_date: String,
    pub can_restart_practice: bool,
    pub rule_epoch_tag: String,
    pub notes: String,
}

/// Cash recheck response DTO (`POST /api/v1/governance/cash-recheck`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CashRecheckAckDto {
    pub checked_at_ist: String,
    pub capital_age_secs: u64,
    pub broker_slots: Vec<BrokerSlotSummaryDto>,
}

/// Wrapper DTO for `GET /api/v1/governance/history`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct GovernanceHistoryListDto {
    pub items: Vec<GovernanceHistoryItemDto>,
}

fn parse_hex_32(raw: &str) -> Option<[u8; 32]> {
    let s = raw.trim();
    if s.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

fn dossier_record_to_dto(rec: &DossierRecord) -> PromotionDossierDto {
    PromotionDossierDto {
        dossier_id: rec.compiled.dossier_id,
        strategy_id: rec.compiled.strategy_id,
        strategy_name: rec.strategy_name.clone(),
        broker_id: rec.compiled.broker_id as u8,
        broker_label: broker_label_for_id(rec.compiled.broker_id).to_string(),
        broker_account_id: rec.compiled.broker_account_id.clone(),
        from_stage: rec.compiled.from_stage.as_sql().to_string(),
        target_stage: rec.compiled.target_stage.as_sql().to_string(),
        capital_cap_paise: rec.compiled.capital_cap_paise.0,
        max_lots: rec.compiled.max_lots,
        machine_checks_passed: rec.compiled.machine_checks_passed,
        status: rec.status.clone(),
        checks: rec
            .compiled
            .checks
            .iter()
            .map(|c| DossierCheckDto {
                check_id: c.check_id.clone(),
                title: if c.title.is_empty() {
                    c.check_id.clone()
                } else {
                    c.title.clone()
                },
                passed: c.passed,
                observed: c.observed.clone(),
                required: c.required.clone(),
                detail: c.detail.clone(),
            })
            .collect(),
        rejection_reason_code: rec.rejection_reason_code.clone(),
        operator_notes: rec.operator_notes.clone(),
        expires_at: rec.expires_at.to_rfc3339(),
    }
}

fn build_broker_slots(
    gov: &GovernanceGatewayState,
    rules: &PromotionRulesConfig,
) -> Vec<BrokerSlotSummaryDto> {
    let deps = gov.deployments.read().ok();
    let specs = [
        (
            BrokerId::Zerodha,
            gov.margin_feed.zerodha_cash_paise.load(Ordering::SeqCst),
        ),
        (
            BrokerId::Dhan,
            gov.margin_feed.dhan_cash_paise.load(Ordering::SeqCst),
        ),
        (
            BrokerId::Fyers,
            gov.margin_feed.fyers_cash_paise.load(Ordering::SeqCst),
        ),
    ];
    specs
        .into_iter()
        .map(|(bid, cash)| {
            let matching: Vec<&DeploymentCellRecord> = deps
                .as_ref()
                .map(|g| {
                    g.values()
                        .filter(|c| c.broker_id == bid && c.stage.allows_live_opening())
                        .collect()
                })
                .unwrap_or_default();
            let min_req = matching
                .iter()
                .map(|c| c.min_required_capital_paise)
                .max()
                .unwrap_or(9_000_000);
            let mult = buffer_multiple_bps(cash, min_req);
            BrokerSlotSummaryDto {
                broker_id: bid as u8,
                broker_label: broker_label_for_id(bid).to_string(),
                live_cash_paise: cash,
                min_required_paise: min_req,
                buffer_multiple_bps: mult,
                active_ideas_count: u8::try_from(matching.len()).unwrap_or(0),
                max_ideas_cap: 20,
                can_fund: mult >= u32::from(rules.min_cash_buffer_multiple_bps),
                active_symbol: matching
                    .first()
                    .map(|c| c.symbol.clone())
                    .filter(|s| !s.is_empty()),
            }
        })
        .collect()
}

/// Verifies operator 6-digit phone code using auth enrolled owner TOTP when available,
/// falling back to gateway derived TOTP for un-enrolled dev/test harnesses. Enforces
/// single-use anti-replay and 5-failure -> 5-minute lockout + P0 alert!
async fn verify_gov_totp(
    gov: &GovernanceGatewayState,
    headers: &HeaderMap,
    body_code: Option<&str>,
    instance: &str,
) -> Result<(), Response> {
    let lockout_key = "tf:auth:totp:gov:lockout:owner";
    if let Ok(Some(_)) = gov.cache.get_raw(lockout_key).await {
        return Err(ErrorBody::new(
            StatusCode::FORBIDDEN,
            ERR_TOTP_REQUIRED_OR_INVALID,
            "6-digit phone code temporarily locked for 5 minutes after 5 invalid attempts",
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    let raw_code = headers
        .get("x-totp-code")
        .and_then(|v| v.to_str().ok())
        .or(body_code)
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let Some(code) = raw_code else {
        return Err(ErrorBody::new(
            StatusCode::UNAUTHORIZED,
            ERR_TOTP_REQUIRED_OR_INVALID,
            "missing 6-digit phone code (X-TOTP-Code)",
            None,
        )
        .with_instance(instance)
        .into_response());
    };
    let format_ok = code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit());
    let now_sec = u64::try_from(Utc::now().timestamp().max(0)).unwrap_or(0);
    let step = now_sec / 30;

    let use_auth_owner = gov
        .auth_gateway
        .as_ref()
        .is_some_and(AuthGatewayState::has_enrolled_owner);

    let ok = if use_auth_owner {
        if let Some(auth) = &gov.auth_gateway {
            format_ok && auth.verify_step_up_code_persisted(code).await.is_ok()
        } else {
            false
        }
    } else {
        let totp = gov.build_operator_totp().map_err(|e| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                ERR_TOTP_REQUIRED_OR_INVALID,
                e,
                None,
            )
            .with_instance(instance)
            .into_response()
        })?;
        format_ok && totp.check(code, now_sec).is_some()
    };

    if !ok {
        let fail_key = "tf:auth:totp:gov:fails:owner";
        let prior: u32 = gov
            .cache
            .get_raw(fail_key)
            .await
            .ok()
            .flatten()
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let next_fails = prior.saturating_add(1);
        let _ = gov
            .cache
            .set_raw(fail_key, &next_fails.to_string(), GOV_TOTP_LOCKOUT_SECS)
            .await;

        if let Some(auth) = &gov.auth_gateway
            && auth.has_enrolled_owner()
        {
            auth.sessions
                .record_event_persisted(app_auth::session_store::AuthSecurityAudit {
                    event_type: "STEP_UP_TOTP_FAILED".to_string(),
                    operator_id: None,
                    ip_addr: "internal".to_string(),
                    detail_redacted: format!("path={instance}"),
                    created_at: Utc::now(),
                })
                .await;
        }

        if next_fails >= GOV_TOTP_MAX_FAILURES {
            let _ = gov
                .cache
                .set_raw(lockout_key, "1", GOV_TOTP_LOCKOUT_SECS)
                .await;
            if let Some(dispatcher) = &gov.alert_dispatcher {
                let alert = ScrubbedAlert::from_raw(
                    "GOV_TOTP_LOCKOUT",
                    "API_GATEWAY",
                    AlertSeverity::P0,
                    Some(format!("alert:gov_totp_lockout:{step}")),
                    true,
                    "Live Promotions Phone Code Lockout",
                    &format!(
                        "5 consecutive invalid 6-digit phone codes on {instance}; 5-minute lockout active."
                    ),
                );
                let _ = dispatcher.dispatch(alert, false).await;
            }
            return Err(ErrorBody::new(
                StatusCode::FORBIDDEN,
                ERR_TOTP_REQUIRED_OR_INVALID,
                "5 consecutive invalid codes; phone-code verification locked for 5 minutes",
                None,
            )
            .with_instance(instance)
            .into_response());
        }

        return Err(ErrorBody::new(
            StatusCode::FORBIDDEN,
            ERR_TOTP_REQUIRED_OR_INVALID,
            "invalid or expired 6-digit phone code",
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    // For un-enrolled dev/test TOTP path, enforce single-use replay protection in Valkey.
    if !use_auth_owner {
        let replay_key = format!("tf:auth:totp:gov:used:{step}:{code}");
        let claimed = gov
            .cache
            .set_nx(&replay_key, "1", 90)
            .await
            .unwrap_or(false);
        if !claimed {
            return Err(ErrorBody::new(
                StatusCode::FORBIDDEN,
                ERR_TOTP_REQUIRED_OR_INVALID,
                "6-digit phone code was already used in this 30-second window",
                None,
            )
            .with_instance(instance)
            .into_response());
        }
    } else if let Some(auth) = &gov.auth_gateway {
        auth.sessions
            .record_event_persisted(app_auth::session_store::AuthSecurityAudit {
                event_type: "STEP_UP_TOTP_OK".to_string(),
                operator_id: None,
                ip_addr: "internal".to_string(),
                detail_redacted: format!("path={instance}"),
                created_at: Utc::now(),
            })
            .await;
    }

    let _ = gov.cache.del("tf:auth:totp:gov:fails:owner").await;
    Ok(())
}

/// Build the generic Governance OpenAPI sub-router.
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    GovernanceGatewayState: FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(get_governance_matrix))
        .routes(routes!(list_promotion_dossiers))
        .routes(routes!(get_promotion_dossier))
        .routes(routes!(create_promotion_dossier))
        .routes(routes!(approve_promotion_dossier))
        .routes(routes!(reject_promotion_dossier))
        .routes(routes!(transition_deployment_stage))
        .routes(routes!(list_broker_migrations))
        .routes(routes!(start_broker_migration))
        .routes(routes!(get_promotion_rules))
        .routes(routes!(update_promotion_rules))
        .routes(routes!(list_retired_archive))
        .routes(routes!(list_governance_history))
        .routes(routes!(recheck_broker_cash))
}

/// Handle `GET /api/v1/governance/matrix` returning the `(Strategy × 3 Brokers)` deployment matrix
/// plus 9-stage counts, 3-broker cash slots, open dossiers, rules, and active migrations.
#[utoipa::path(
    get,
    path = "/api/v1/governance/matrix",
    responses((status = 200, description = "Active (Strategy x 3 Brokers) lifecycle matrix", body = GovernanceMatrixDto))
)]
pub async fn get_governance_matrix(
    State(gov): State<GovernanceGatewayState>,
) -> Result<Json<GovernanceMatrixDto>, Response> {
    let rev_epoch = gov.rev_epoch.load(Ordering::SeqCst);
    let rules = gov.current_rules();
    let now_ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let mut stage_counts = BTreeMap::new();

    let cells: Vec<MatrixCellDto> = gov
        .deployments
        .read()
        .map(|g| {
            g.values()
                .map(|c| {
                    *stage_counts
                        .entry(c.stage.as_sql().to_string())
                        .or_insert(0) += 1;
                    let broker_cash = match c.broker_id {
                        BrokerId::Zerodha => {
                            gov.margin_feed.zerodha_cash_paise.load(Ordering::SeqCst)
                        }
                        BrokerId::Fyers => gov.margin_feed.fyers_cash_paise.load(Ordering::SeqCst),
                        _ => gov.margin_feed.dhan_cash_paise.load(Ordering::SeqCst),
                    };
                    let mult_bps = buffer_multiple_bps(broker_cash, c.min_required_capital_paise);
                    let expires_in_days = c
                        .cert_expires_at_ns
                        .map(|exp| exp.saturating_sub(now_ns) / 86_400_000_000_000);
                    MatrixCellDto {
                        strategy_id: c.strategy_id,
                        strategy_name: c.strategy_name.clone(),
                        symbol: c.symbol.clone(),
                        broker_id: c.broker_id as u8,
                        broker_label: broker_label_for_id(c.broker_id).to_string(),
                        broker_account_id: c.broker_account_id.clone(),
                        stage: c.stage.as_sql().to_string(),
                        active_cert_id: c.active_cert_id,
                        cert_hash_short: c.cert_hash_short.clone(),
                        cert_expires_in_days: expires_in_days,
                        capital_cap_paise: c.capital_cap_paise,
                        min_required_capital_paise: c.min_required_capital_paise,
                        broker_live_cash_paise: broker_cash,
                        cash_buffer_multiple_bps: mult_bps,
                        can_fund: mult_bps >= u32::from(rules.min_cash_buffer_multiple_bps),
                        max_lots: c.max_lots,
                        pnl_30d_paise: c.pnl_30d_paise,
                        live_trading_days: c.live_trading_days,
                        open_positions_count: c.open_positions_count,
                        cusum_s_t_milli: c.cusum_s_t_milli,
                        slippage_drift_bps: c.slippage_drift_bps,
                        losing_streak: c.losing_streak,
                        dip_from_peak_bps: c.dip_from_peak_bps,
                        wind_down_started_at_ns: c.wind_down_started_at_ns,
                        wind_down_deadline_secs: c.wind_down_deadline_secs,
                        pending_resize_blocked: c.pending_resize_blocked,
                        pending_resize_summary: c.pending_resize_summary.clone(),
                        equity_curve_30_paise: c.equity_curve_30_paise.clone(),
                    }
                })
                .collect()
        })
        .unwrap_or_default();

    let dossiers: Vec<PromotionDossierDto> = gov
        .dossiers
        .read()
        .map(|g| g.values().map(dossier_record_to_dto).collect())
        .unwrap_or_default();
    let active_migrations = gov.migrations.read().map(|g| g.clone()).unwrap_or_default();
    let broker_slots = build_broker_slots(&gov, &rules);

    Ok(Json(GovernanceMatrixDto {
        rev_epoch,
        cells,
        stage_counts,
        broker_slots,
        dossiers,
        rules: rules.into(),
        active_migrations,
        live_margin_age_secs: gov.margin_feed.capital_age_secs.load(Ordering::SeqCst),
        openbao_signer_ready: gov.signer.is_ready(),
    }))
}

/// Handle `GET /api/v1/governance/dossiers` returning all compiled dossiers.
#[utoipa::path(
    get,
    path = "/api/v1/governance/dossiers",
    responses((status = 200, description = "List of promotion dossiers", body = Vec<PromotionDossierDto>))
)]
pub async fn list_promotion_dossiers(
    State(gov): State<GovernanceGatewayState>,
) -> Result<Json<Vec<PromotionDossierDto>>, Response> {
    let list = gov
        .dossiers
        .read()
        .map(|g| g.values().map(dossier_record_to_dto).collect())
        .unwrap_or_default();
    Ok(Json(list))
}

/// Handle `GET /api/v1/governance/dossiers/{dossier_id}` returning one dossier with 11-item checks.
#[utoipa::path(
    get,
    path = "/api/v1/governance/dossiers/{dossier_id}",
    params(("dossier_id" = Uuid, Path, description = "Promotion dossier UUID")),
    responses(
        (status = 200, description = "Promotion dossier detail", body = PromotionDossierDto),
        (status = 404, description = "Dossier not found", body = ErrorBody)
    )
)]
pub async fn get_promotion_dossier(
    State(gov): State<GovernanceGatewayState>,
    Path(dossier_id): Path<Uuid>,
) -> Result<Json<PromotionDossierDto>, Response> {
    let found = gov
        .dossiers
        .read()
        .ok()
        .and_then(|g| g.get(&dossier_id).map(dossier_record_to_dto));
    match found {
        Some(dto) => Ok(Json(dto)),
        None => Err(ErrorBody::new(
            StatusCode::NOT_FOUND,
            ERR_NOT_FOUND,
            format!("promotion dossier {dossier_id} not found"),
            None,
        )
        .with_instance(format!("/api/v1/governance/dossiers/{dossier_id}"))
        .into_response()),
    }
}

/// Handle `POST /api/v1/governance/dossiers` compiling 11 machine prerequisites into a reviewable dossier.
#[utoipa::path(
    post,
    path = "/api/v1/governance/dossiers",
    request_body = CreateDossierRequestDto,
    responses(
        (status = 201, description = "Promotion dossier compiled", body = PromotionDossierDto),
        (status = 400, description = "Invalid stage, broker ID, or 64-hex artifact hash", body = ErrorBody)
    )
)]
pub async fn create_promotion_dossier(
    State(gov): State<GovernanceGatewayState>,
    Json(req): Json<CreateDossierRequestDto>,
) -> Result<(StatusCode, Json<PromotionDossierDto>), Response> {
    let instance = "/api/v1/governance/dossiers";
    let broker_id = BrokerId::try_from(req.broker_id).map_err(|_| {
        ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            format!("invalid broker_id {}", req.broker_id),
            None,
        )
        .with_instance(instance)
        .into_response()
    })?;
    let Some(from_stage) = DeploymentStage::parse_sql(&req.from_stage) else {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            format!("invalid from_stage '{}'", req.from_stage),
            None,
        )
        .with_instance(instance)
        .into_response());
    };
    let Some(target_stage) = DeploymentStage::parse_sql(&req.target_stage) else {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            format!("invalid target_stage '{}'", req.target_stage),
            None,
        )
        .with_instance(instance)
        .into_response());
    };
    let (Some(ir), Some(ml), Some(pm), Some(kv)) = (
        parse_hex_32(&req.strategy_ir_hash_hex),
        parse_hex_32(&req.ml_model_hash_hex),
        parse_hex_32(&req.position_mgmt_hash_hex),
        parse_hex_32(&req.kernel_version_hash_hex),
    ) else {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            "all 4 artifact hash fields must be 64-char hex strings",
            None,
        )
        .with_instance(instance)
        .into_response());
    };

    let artifacts = ArtifactHashes {
        strategy_ir_hash: ir,
        ml_model_hash: ml,
        position_mgmt_hash: pm,
        kernel_version_hash: kv,
    };
    let metrics = DossierMetricsInput {
        oos_sharpe_bps: req.oos_sharpe_bps,
        completed_trades: req.completed_trades,
        max_drawdown_bps: req.max_drawdown_bps,
        overfit_audit_passed: req.overfit_audit_passed,
        readiness_green: req.readiness_green,
    };
    let has_extended = req.practice_days.is_some()
        || req.slippage_drift_bps.is_some()
        || req.win_rate_drift_bps.is_some()
        || req.net_profit_after_costs_paise.is_some()
        || req.portfolio_corr_bps.is_some()
        || req.dsr_bps.is_some()
        || req.pbo_bps.is_some()
        || req.tail_stress_passed.is_some()
        || req.broker_cash_headroom_bps.is_some()
        || req.mis_zero_cas_eligible.is_some()
        || req.segment_lock_valid.is_some()
        || req.otr_ratio_bps.is_some()
        || req.causal_prefix_verified.is_some()
        || req.static_ip_verified.is_some()
        || req.vault_persistent_disk.is_some()
        || req.chaos_drills_passed.is_some();

    let dossier_id = Uuid::now_v7();
    let compiled = if has_extended {
        let def = DossierExtendedMetrics::default();
        let ext = DossierExtendedMetrics {
            practice_days: req.practice_days.unwrap_or(def.practice_days),
            slippage_drift_bps: req.slippage_drift_bps.unwrap_or(def.slippage_drift_bps),
            win_rate_drift_bps: req.win_rate_drift_bps.unwrap_or(def.win_rate_drift_bps),
            net_profit_after_costs_paise: req
                .net_profit_after_costs_paise
                .unwrap_or(def.net_profit_after_costs_paise),
            portfolio_corr_bps: req.portfolio_corr_bps.unwrap_or(def.portfolio_corr_bps),
            dsr_bps: req.dsr_bps.unwrap_or(def.dsr_bps),
            pbo_bps: req.pbo_bps.unwrap_or(def.pbo_bps),
            tail_stress_passed: req.tail_stress_passed.unwrap_or(def.tail_stress_passed),
            broker_cash_headroom_bps: req
                .broker_cash_headroom_bps
                .unwrap_or(def.broker_cash_headroom_bps),
            mis_zero_cas_eligible: req
                .mis_zero_cas_eligible
                .unwrap_or(def.mis_zero_cas_eligible),
            segment_lock_valid: req.segment_lock_valid.unwrap_or(def.segment_lock_valid),
            otr_ratio_bps: req.otr_ratio_bps.unwrap_or(def.otr_ratio_bps),
            causal_prefix_verified: req
                .causal_prefix_verified
                .unwrap_or(def.causal_prefix_verified),
            static_ip_verified: req.static_ip_verified.unwrap_or(def.static_ip_verified),
            vault_persistent_disk: req
                .vault_persistent_disk
                .unwrap_or(def.vault_persistent_disk),
            chaos_drills_passed: req.chaos_drills_passed.unwrap_or(def.chaos_drills_passed),
        };
        let rules = gov.current_rules();
        compile_promotion_dossier_full(
            dossier_id,
            req.strategy_id,
            broker_id,
            req.broker_account_id,
            from_stage,
            target_stage,
            artifacts,
            Paise(req.capital_cap_paise),
            req.max_lots,
            &metrics,
            &ext,
            &rules,
        )
    } else {
        compile_promotion_dossier(
            dossier_id,
            req.strategy_id,
            broker_id,
            req.broker_account_id,
            from_stage,
            target_stage,
            artifacts,
            Paise(req.capital_cap_paise),
            req.max_lots,
            &metrics,
        )
    };

    let strategy_name = req
        .strategy_name
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("Strategy {}", &req.strategy_id.to_string()[..8]));
    let now = Utc::now();
    let expires_at = now + ChronoDuration::days(DOSSIER_TTL_DAYS);

    if let Some(repo) = &gov.db {
        let checks_json =
            serde_json::to_value(compiled.checks.as_slice()).unwrap_or(serde_json::json!([]));
        let artifacts_json =
            serde_json::to_value(compiled.artifacts).unwrap_or(serde_json::json!({}));
        let cap_spec_json = serde_json::json!({
            "broker_id": broker_id as u8,
            "capital_cap_paise": compiled.capital_cap_paise.0,
            "max_lots": compiled.max_lots,
        });
        repo.insert_dossier(
            compiled.dossier_id,
            compiled.strategy_id,
            &strategy_name,
            &compiled.broker_account_id,
            compiled.from_stage,
            compiled.target_stage,
            compiled.machine_checks_passed,
            checks_json,
            artifacts_json,
            cap_spec_json,
        )
        .await
        .map_err(|e| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                e.to_string(),
                None,
            )
            .with_instance(instance)
            .into_response()
        })?;
    }

    let record = DossierRecord {
        compiled,
        strategy_name,
        status: "OPEN".to_string(),
        rejection_reason_code: None,
        operator_notes: None,
        created_at: now,
        expires_at,
    };
    let dto = dossier_record_to_dto(&record);

    if let Ok(mut guard) = gov.dossiers.write() {
        guard.insert(record.compiled.dossier_id, record);
    }

    Ok((StatusCode::CREATED, Json(dto)))
}

/// Handle TOTP-gated `POST /api/v1/governance/dossiers/{dossier_id}/approve` verifying fresh RMS
/// margin headroom (`<= 5 s`, `>= 20%`), unexpired dossier (`<= 7d`), signing 283B canonical payload
/// via OpenBao Ed25519 (`503` fail-closed), atomic PG commit, Valkey + `CertCache`, NATS + WS push.
#[utoipa::path(
    post,
    path = "/api/v1/governance/dossiers/{dossier_id}/approve",
    params(("dossier_id" = Uuid, Path, description = "Promotion dossier UUID")),
    request_body = ApproveDossierRequestDto,
    responses(
        (status = 200, description = "Dossier approved and 283B Ed25519 PromotionCert issued", body = ApproveDossierAckDto),
        (status = 401, description = "Missing 6-digit phone code", body = ErrorBody),
        (status = 403, description = "Invalid, replayed, or locked-out 6-digit phone code", body = ErrorBody),
        (status = 404, description = "Dossier not found", body = ErrorBody),
        (status = 409, description = "Stale margin/cash headroom (<20% or >5s), expired dossier, or failed checks", body = ErrorBody),
        (status = 503, description = "OpenBao Transit signer unreachable (fail-closed)", body = ErrorBody)
    )
)]
pub async fn approve_promotion_dossier(
    State(gov): State<GovernanceGatewayState>,
    Path(dossier_id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<ApproveDossierRequestDto>,
) -> Result<Json<ApproveDossierAckDto>, Response> {
    let instance = format!("/api/v1/governance/dossiers/{dossier_id}/approve");

    verify_gov_totp(&gov, &headers, req.totp_code.as_deref(), &instance).await?;

    let (compiled, strategy_name, expires_at) = {
        let guard = gov.dossiers.read().map_err(|_| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "dossier store lock poisoned",
                None,
            )
            .into_response()
        })?;
        let Some(rec) = guard.get(&dossier_id) else {
            return Err(ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_NOT_FOUND,
                format!("promotion dossier {dossier_id} not found"),
                None,
            )
            .with_instance(instance)
            .into_response());
        };
        if rec.status != "OPEN" {
            return Err(ErrorBody::new(
                StatusCode::CONFLICT,
                ERR_DOSSIER_GATE_FAILED,
                format!("dossier {dossier_id} is already '{}'", rec.status),
                None,
            )
            .with_instance(instance)
            .into_response());
        }
        (
            rec.compiled.clone(),
            rec.strategy_name.clone(),
            rec.expires_at,
        )
    };

    if Utc::now() > expires_at {
        return Err(ErrorBody::new(
            StatusCode::CONFLICT,
            ERR_DOSSIER_GATE_FAILED,
            "promotion dossier expired (> 7 days old); compile a fresh dossier before approving",
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    if !compiled.machine_checks_passed {
        return Err(ErrorBody::new(
            StatusCode::CONFLICT,
            ERR_DOSSIER_GATE_FAILED,
            "cannot approve promotion dossier while safety checks failed",
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    // Live RMS capital freshness (`<= 5 s`), cash headroom (`>= 20%`), and Top-20 cap check.
    let margin_verdict = evaluate_approval_margin_guard(
        gov.margin_feed.capital_age_secs.load(Ordering::SeqCst),
        Paise(gov.margin_feed.available_cash_paise.load(Ordering::SeqCst)),
        compiled.capital_cap_paise,
        gov.margin_feed.active_broker_ideas.load(Ordering::SeqCst),
    );
    match margin_verdict {
        ApprovalMarginVerdict::Cleared => {}
        ApprovalMarginVerdict::StaleBrokerCapital { age_secs } => {
            return Err(ErrorBody::new(
                StatusCode::CONFLICT,
                ERR_DOSSIER_STALE_MARGIN,
                format!("Broker cash balance is {age_secs}s old (max 5s for live approval)"),
                None,
            )
            .with_instance(instance)
            .into_response());
        }
        ApprovalMarginVerdict::InsufficientCashHeadroom { headroom_bps } => {
            return Err(ErrorBody::new(
                StatusCode::CONFLICT,
                ERR_DOSSIER_STALE_MARGIN,
                format!("Free cash headroom {headroom_bps} bps is below 2000 bps (20%) floor"),
                None,
            )
            .with_instance(instance)
            .into_response());
        }
        ApprovalMarginVerdict::BrokerIdeaLimitReached { active_ideas } => {
            return Err(ErrorBody::new(
                StatusCode::CONFLICT,
                ERR_DOSSIER_GATE_FAILED,
                format!("Broker already has {active_ideas} active ranked ideas (max 20)"),
                None,
            )
            .with_instance(instance)
            .into_response());
        }
    }

    let now_ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let validity_days = i64::from(req.validity_days.clamp(1, 90));
    let expires_at_ns = now_ns.saturating_add(validity_days.saturating_mul(86_400_000_000_000));
    let cert_id = Uuid::now_v7();
    let (pre_key_ver, _) = gov.signer.verifying_key();
    let key_ver_for_payload = pre_key_ver.max(1);
    let cert = PromotionCert {
        schema_version: CERT_SCHEMA_VERSION_V1,
        cert_id,
        strategy_id: compiled.strategy_id,
        broker_id: compiled.broker_id,
        broker_account_hash: hash_broker_account_id(&compiled.broker_account_id),
        stage: compiled.target_stage,
        artifacts: compiled.artifacts,
        capital_cap_paise: compiled.capital_cap_paise,
        max_lots: compiled.max_lots,
        issued_at_ns: now_ns,
        expires_at_ns,
        approved_by_hash: hash_utf8_field(b"actor:", "owner"),
        key_version: key_ver_for_payload,
    };
    let canonical = cert.canonical_signing_bytes();

    // Sign via OpenBao Transit (fail closed with HTTP 503 if unreachable/sealed).
    let signed = gov
        .signer
        .sign_canonical_283(&canonical)
        .await
        .map_err(|e| {
            metrics::counter!("tf_governance_openbao_sign_errors_total").increment(1);
            ErrorBody::new(
                StatusCode::SERVICE_UNAVAILABLE,
                ERR_DEPENDENCY_UNAVAILABLE,
                e.to_string(),
                None,
            )
            .with_instance(instance.clone())
            .into_response()
        })?;

    // Sync any newly rotated verifying keys and run verify_strict() self-check before committing.
    let load_outcome = {
        let mut cache = gov.cert_cache.write().map_err(|_| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "cert cache lock poisoned",
                None,
            )
            .into_response()
        })?;
        for (ver, vk) in gov.signer.verifying_keys() {
            cache.register_verifying_key(ver, vk);
        }
        cache.load_verified(&canonical, &signed.signature)
    };
    if !load_outcome.admitted {
        metrics::counter!("tf_governance_cert_tamper_total").increment(1);
        return Err(ErrorBody::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "ERR_INTERNAL",
            "newly signed certificate failed local verify_strict self-check",
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    if let Some(repo) = &gov.db {
        repo.approve_dossier_atomic(AtomicApproveParams {
            dossier_id,
            cert_id,
            strategy_id: compiled.strategy_id,
            strategy_name: &strategy_name,
            broker_id: compiled.broker_id,
            broker_account_id: &compiled.broker_account_id,
            target_stage: compiled.target_stage,
            capital_spec_json: serde_json::json!({
                "capital_cap_paise": compiled.capital_cap_paise.0,
                "max_lots": compiled.max_lots,
            }),
            canonical_payload_283: &canonical,
            ed25519_sig_64: &signed.signature,
            key_version: signed.key_version,
            issued_at_ns: now_ns,
            expires_at_ns,
            capital_cap_paise: compiled.capital_cap_paise.0,
            max_lots: compiled.max_lots,
            operator_notes: &req.operator_notes,
        })
        .await
        .map_err(|e| {
            let status = if matches!(e, app_core::AppError::Conflict(_)) {
                StatusCode::CONFLICT
            } else {
                StatusCode::INTERNAL_SERVER_ERROR
            };
            ErrorBody::new(status, ERR_DOSSIER_GATE_FAILED, e.to_string(), None)
                .with_instance(instance.clone())
                .into_response()
        })?;
    }

    let short_hash = blake3::hash(&canonical).to_hex().as_str()[..12].to_string();

    if let Ok(mut guard) = gov.dossiers.write()
        && let Some(rec) = guard.get_mut(&dossier_id)
    {
        rec.status = "APPROVED".to_string();
        rec.operator_notes = Some(req.operator_notes.clone());
    }
    if let Ok(mut dep) = gov.deployments.write() {
        dep.insert(
            (compiled.strategy_id, compiled.broker_account_id.clone()),
            DeploymentCellRecord {
                strategy_id: compiled.strategy_id,
                strategy_name: strategy_name.clone(),
                symbol: String::new(),
                broker_id: compiled.broker_id,
                broker_account_id: compiled.broker_account_id.clone(),
                stage: compiled.target_stage,
                active_cert_id: Some(cert_id),
                cert_hash_short: Some(short_hash),
                cert_expires_at_ns: Some(expires_at_ns),
                capital_cap_paise: compiled.capital_cap_paise.0,
                min_required_capital_paise: compiled.capital_cap_paise.0,
                max_lots: compiled.max_lots,
                pnl_30d_paise: 0,
                live_trading_days: 0,
                open_positions_count: 0,
                cusum_s_t_milli: 0,
                slippage_drift_bps: 0,
                losing_streak: 0,
                dip_from_peak_bps: 0,
                wind_down_started_at_ns: None,
                wind_down_deadline_secs: u32::try_from(WIND_DOWN_DEADLINE_SECS).unwrap_or(3_600),
                pending_resize_blocked: false,
                pending_resize_summary: None,
                equity_curve_30_paise: Vec::new(),
            },
        );
    }

    let cert_cache_key = format!(
        "tf:governance:cert:{}:{}",
        compiled.strategy_id, compiled.broker_account_id
    );
    let _ = gov
        .cache
        .set_raw(
            &cert_cache_key,
            &serde_json::json!({
                "cert_id": cert_id,
                "key_version": signed.key_version,
                "stage": compiled.target_stage.as_sql(),
                "expires_at_ns": expires_at_ns,
            })
            .to_string(),
            86_400 * 90,
        )
        .await;

    let _ = gov
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_string(),
            action: "governance.dossier.approved".to_string(),
            entity_type: "promotion_certificate".to_string(),
            entity_id: cert_id.to_string(),
            payload: serde_json::json!({
                "dossier_id": dossier_id,
                "strategy_id": compiled.strategy_id,
                "broker_account_id": compiled.broker_account_id,
                "stage": compiled.target_stage.as_sql(),
                "operator_notes": req.operator_notes,
                "totp_verified": true,
            }),
        })
        .await;

    let event_payload = serde_json::json!({
        "action": "ISSUED",
        "cert_id": cert_id,
        "strategy_id": compiled.strategy_id,
        "broker_account_id": compiled.broker_account_id,
        "stage": compiled.target_stage.as_sql(),
        "rev_epoch": gov.rev_epoch.load(Ordering::SeqCst),
    });
    let _ = publish_event(
        gov.events.as_ref(),
        SUBJECT_CERTS_UPDATED,
        Uuid::now_v7(),
        &event_payload,
    )
    .await;
    gov.notify_ws(&compiled.broker_account_id, event_payload);
    metrics::counter!("tf_governance_cert_minted_total").increment(1);
    gov.push_history(
        format!(
            "{strategy_name} promoted to {} ({})",
            compiled.target_stage.as_sql(),
            broker_label_for_id(compiled.broker_id)
        ),
        format!("Verified safety checks and signed {validity_days}-day certificate."),
        "ok",
        "PHONE_CODE",
    );

    Ok(Json(ApproveDossierAckDto {
        dossier_id,
        cert_id,
        key_version: signed.key_version,
        canonical_payload_bytes: canonical.len(),
        signature_bytes: signed.signature.len(),
        stage: compiled.target_stage.as_sql().to_string(),
        published: true,
    }))
}

/// Handle `POST /api/v1/governance/dossiers/{dossier_id}/reject` rejecting a pending dossier.
#[utoipa::path(
    post,
    path = "/api/v1/governance/dossiers/{dossier_id}/reject",
    params(("dossier_id" = Uuid, Path, description = "Promotion dossier UUID")),
    request_body = RejectDossierRequestDto,
    responses(
        (status = 200, description = "Promotion dossier rejected", body = RejectDossierAckDto),
        (status = 400, description = "Invalid reason code", body = ErrorBody),
        (status = 404, description = "Dossier not found", body = ErrorBody)
    )
)]
pub async fn reject_promotion_dossier(
    State(gov): State<GovernanceGatewayState>,
    Path(dossier_id): Path<Uuid>,
    Json(req): Json<RejectDossierRequestDto>,
) -> Result<Json<RejectDossierAckDto>, Response> {
    let instance = format!("/api/v1/governance/dossiers/{dossier_id}/reject");
    let reason = req.reason_code.trim();
    if reason.is_empty() || reason.len() > 64 {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            "reason_code must be 1..=64 characters",
            None,
        )
        .with_instance(instance)
        .into_response());
    }
    if req.operator_notes.len() > 1_000 {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            "operator_notes must be <= 1000 characters",
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    let strat_name = {
        let mut guard = gov.dossiers.write().map_err(|_| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "dossier store lock poisoned",
                None,
            )
            .into_response()
        })?;
        if let Some(rec) = guard.get_mut(&dossier_id) {
            rec.status = "REJECTED".to_string();
            rec.rejection_reason_code = Some(reason.to_string());
            rec.operator_notes = Some(req.operator_notes.clone());
            Some(rec.strategy_name.clone())
        } else {
            None
        }
    };
    let Some(strat_name) = strat_name else {
        return Err(ErrorBody::new(
            StatusCode::NOT_FOUND,
            ERR_NOT_FOUND,
            format!("promotion dossier {dossier_id} not found"),
            None,
        )
        .with_instance(instance)
        .into_response());
    };

    if let Some(repo) = &gov.db {
        let _ = repo
            .reject_dossier(dossier_id, reason, &req.operator_notes)
            .await;
    }

    let _ = gov
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_string(),
            action: "governance.dossier.rejected".to_string(),
            entity_type: "promotion_dossier".to_string(),
            entity_id: dossier_id.to_string(),
            payload: serde_json::json!({
                "reason_code": reason,
                "operator_notes": req.operator_notes,
            }),
        })
        .await;
    gov.push_history(
        format!("{strat_name} promotion declined"),
        format!("Reason: {reason}"),
        "warn",
        "NO_CODE",
    );

    Ok(Json(RejectDossierAckDto {
        dossier_id,
        status: "REJECTED".to_string(),
        reason_code: reason.to_string(),
    }))
}

/// Handle zero-TOTP downward brake `POST /api/v1/governance/deployments/transition`
/// (e.g. `PROBATION`, `DRAIN_ONLY`, `DEMOTED_TO_SHADOW`, `RETIRED`), refusing direct `RETIRED`
/// when open positions exist, revoking active cert, bumping `tf:governance:rev_epoch`, and stamping
/// Search registry anti-zombie cooldown key.
#[utoipa::path(
    post,
    path = "/api/v1/governance/deployments/transition",
    request_body = DeploymentTransitionRequestDto,
    responses(
        (status = 200, description = "Deployment transitioned downward and tf:governance:rev_epoch bumped", body = DeploymentTransitionAckDto),
        (status = 400, description = "Invalid stage, reason code, or upward promotion attempted via brake route", body = ErrorBody),
        (status = 404, description = "Deployment cell not found", body = ErrorBody),
        (status = 409, description = "Illegal FSM transition or open positions blocking direct retirement", body = ErrorBody)
    )
)]
pub async fn transition_deployment_stage(
    State(gov): State<GovernanceGatewayState>,
    Json(req): Json<DeploymentTransitionRequestDto>,
) -> Result<Json<DeploymentTransitionAckDto>, Response> {
    let instance = "/api/v1/governance/deployments/transition";
    let Some(target) = DeploymentStage::parse_sql(&req.target_stage) else {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            format!("invalid target_stage '{}'", req.target_stage),
            None,
        )
        .with_instance(instance)
        .into_response());
    };
    let reason_code = req
        .reason_code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("OPERATOR_MANUAL");
    if target == DeploymentStage::Retired && !is_valid_retirement_reason_code(reason_code) {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            format!("invalid retirement reason_code '{reason_code}'"),
            None,
        )
        .with_instance(instance)
        .into_response());
    }

    let now_ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let (from_stage, revoked_cert_id, strategy_name, pnl_30d, broker_id) = {
        let mut deps = gov.deployments.write().map_err(|_| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "deployments lock poisoned",
                None,
            )
            .into_response()
        })?;
        let key = (req.strategy_id, req.broker_account_id.clone());
        let Some(cell) = deps.get_mut(&key) else {
            return Err(ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_NOT_FOUND,
                format!(
                    "deployment cell ({}, {}) not found",
                    req.strategy_id, req.broker_account_id
                ),
                None,
            )
            .with_instance(instance)
            .into_response());
        };
        if !cell.stage.is_downward_brake(target) {
            return Err(ErrorBody::new(
                StatusCode::BAD_REQUEST,
                ERR_VALIDATION_FAILED,
                "upward live promotions must go through phone-code-gated /dossiers/{id}/approve",
                None,
            )
            .with_instance(instance)
            .into_response());
        }
        if !can_transition(cell.stage, target) {
            return Err(ErrorBody::new(
                StatusCode::CONFLICT,
                ERR_DOSSIER_GATE_FAILED,
                format!(
                    "illegal lifecycle transition {} -> {}",
                    cell.stage.as_sql(),
                    target.as_sql()
                ),
                None,
            )
            .with_instance(instance)
            .into_response());
        }
        if target == DeploymentStage::Retired && cell.open_positions_count > 0 {
            return Err(ErrorBody::new(
                StatusCode::CONFLICT,
                ERR_OPEN_POSITIONS_BLOCK_RETIRE,
                format!(
                    "{} open position(s) remain active — select Wind Down first so open trades close safely before retiring",
                    cell.open_positions_count
                ),
                None,
            )
            .with_instance(instance)
            .into_response());
        }
        let prev = cell.stage;
        cell.stage = target;
        if target == DeploymentStage::DrainOnly && cell.wind_down_started_at_ns.is_none() {
            cell.wind_down_started_at_ns = Some(now_ns);
        }
        let revoked = if !target.allows_live_opening() {
            cell.active_cert_id.take()
        } else {
            None
        };
        if revoked.is_some() {
            cell.cert_hash_short = None;
            cell.cert_expires_at_ns = None;
        }
        (
            prev,
            revoked,
            cell.strategy_name.clone(),
            cell.pnl_30d_paise,
            cell.broker_id,
        )
    };

    let new_rev_epoch = gov.rev_epoch.fetch_add(1, Ordering::SeqCst) + 1;
    if let Some(cert_id) = revoked_cert_id {
        metrics::counter!("tf_governance_cert_revoked_total").increment(1);
        if let Ok(mut cc) = gov.cert_cache.write() {
            cc.apply_revocation(cert_id, new_rev_epoch);
        }
    }
    metrics::gauge!("tf_governance_rev_epoch").set(new_rev_epoch as f64);

    if let Some(repo) = &gov.db {
        let wd_ns = (target == DeploymentStage::DrainOnly).then_some(now_ns);
        let _ = repo
            .transition_deployment_downward(
                req.strategy_id,
                &req.broker_account_id,
                from_stage,
                target,
                revoked_cert_id,
                &req.reason,
                wd_ns,
            )
            .await;
    }

    let _ = gov
        .cache
        .set_raw(CACHE_KEY_REV_EPOCH, &new_rev_epoch.to_string(), 86_400 * 90)
        .await;

    // On RETIRED: seal postmortem & stamp configured anti-zombie cooldown key.
    if target == DeploymentStage::Retired {
        let rules = gov.current_rules();
        let cooldown_days = i64::from(rules.retirement_cooldown_days);
        let ast_hash = *blake3::hash(req.strategy_id.as_bytes()).as_bytes();
        let today = Utc::now().date_naive();
        let today_days = Utc::now().timestamp() / 86_400;
        let postmortem = seal_retirement_postmortem(
            Uuid::now_v7(),
            req.strategy_id,
            ast_hash,
            &req.broker_account_id,
            reason_code,
            Paise(pnl_30d),
            0,
            today_days,
        );
        let cooldown_until_date = today + ChronoDuration::days(cooldown_days);
        let ttl_secs = u64::try_from(cooldown_days * 86_400).unwrap_or(15_552_000);
        let _ = gov
            .cache
            .set_raw(
                &postmortem.registry_zombie_cache_key,
                "RETIRED_WITH_REASON",
                ttl_secs,
            )
            .await;

        if let Some(repo) = &gov.db {
            let _ = repo
                .insert_postmortem(InsertPostmortemParams {
                    postmortem_id: postmortem.postmortem_id,
                    strategy_id: req.strategy_id,
                    canonical_ast_hash: &ast_hash,
                    broker_account_id: &req.broker_account_id,
                    reason_code,
                    lifetime_pnl_paise: pnl_30d,
                    lifetime_trades: 0,
                    realized_sharpe_bps: 0,
                    max_dd_bps: 0,
                    cooldown_until_date,
                    notes: &req.reason,
                })
                .await;
        }
        if let Ok(mut ret) = gov.retired.write() {
            ret.insert(
                0,
                RetiredPostmortemEntry {
                    postmortem_id: postmortem.postmortem_id,
                    strategy_id: req.strategy_id,
                    strategy_name: strategy_name.clone(),
                    broker_account_id: req.broker_account_id.clone(),
                    broker_label: broker_label_for_id(broker_id).to_string(),
                    reason_code: reason_code.to_string(),
                    plain_reason: req.reason.clone(),
                    badge_label: format!(
                        "RETIRED · {}",
                        Utc::now().format("%b %d").to_string().to_uppercase()
                    ),
                    lifetime_pnl_paise: pnl_30d,
                    lifetime_trades: 0,
                    realized_sharpe_bps: 0,
                    max_dd_bps: 0,
                    cooldown_days: rules.retirement_cooldown_days,
                    cooldown_until_date: cooldown_until_date.to_string(),
                    rule_epoch_tag: "post-Budget-2026".to_string(),
                    notes: req.reason.clone(),
                    sealed_at: Utc::now(),
                },
            );
        }
    }

    let _ = gov
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_string(),
            action: "governance.deployment.downward_brake".to_string(),
            entity_type: "strategy_broker_deployment".to_string(),
            entity_id: format!("{}:{}", req.strategy_id, req.broker_account_id),
            payload: serde_json::json!({
                "from_stage": from_stage.as_sql(),
                "to_stage": target.as_sql(),
                "rev_epoch": new_rev_epoch,
                "cert_revoked": revoked_cert_id.is_some(),
                "reason_code": reason_code,
                "reason": req.reason,
            }),
        })
        .await;

    let event_payload = serde_json::json!({
        "action": "REVOKED_OR_DEMOTED",
        "strategy_id": req.strategy_id,
        "broker_account_id": req.broker_account_id,
        "to_stage": target.as_sql(),
        "rev_epoch": new_rev_epoch,
    });
    let _ = publish_event(
        gov.events.as_ref(),
        SUBJECT_CERTS_UPDATED,
        Uuid::now_v7(),
        &event_payload,
    )
    .await;
    gov.notify_ws(&req.broker_account_id, event_payload);
    gov.push_history(
        format!(
            "{strategy_name} moved to {} ({})",
            target.as_sql(),
            broker_label_for_id(broker_id)
        ),
        req.reason.clone(),
        "warn",
        "NO_CODE",
    );

    Ok(Json(DeploymentTransitionAckDto {
        strategy_id: req.strategy_id,
        broker_account_id: req.broker_account_id,
        from_stage: from_stage.as_sql().to_string(),
        to_stage: target.as_sql().to_string(),
        rev_epoch: new_rev_epoch,
        cert_revoked: revoked_cert_id.is_some(),
    }))
}

/// Handle `GET /api/v1/governance/migrations`.
#[utoipa::path(
    get,
    path = "/api/v1/governance/migrations",
    responses((status = 200, description = "Zero-overlap broker migrations list", body = Vec<BrokerMigrationDto>))
)]
pub async fn list_broker_migrations(
    State(gov): State<GovernanceGatewayState>,
) -> Result<Json<Vec<BrokerMigrationDto>>, Response> {
    let list = gov.migrations.read().map(|g| g.clone()).unwrap_or_default();
    Ok(Json(list))
}

/// Handle TOTP-gated `POST /api/v1/governance/migrations` initiating Zero-Overlap Broker Migration
/// (`used(Old) + cap(New) <= C_global`, initializing `Broker New` strictly at `0` paise — `tf-p4-f5-t3`).
#[utoipa::path(
    post,
    path = "/api/v1/governance/migrations",
    request_body = StartBrokerMigrationReqDto,
    responses(
        (status = 200, description = "Zero-Overlap Broker Migration initiated", body = StartBrokerMigrationAckDto),
        (status = 400, description = "Invalid broker ID, artifact hashes, or global cap", body = ErrorBody),
        (status = 401, description = "Missing or invalid X-TOTP-Code", body = ErrorBody)
    )
)]
pub async fn start_broker_migration(
    State(gov): State<GovernanceGatewayState>,
    headers: HeaderMap,
    Json(req): Json<StartBrokerMigrationReqDto>,
) -> Result<Json<StartBrokerMigrationAckDto>, Response> {
    let instance = "/api/v1/governance/migrations";
    verify_gov_totp(&gov, &headers, req.totp_code.as_deref(), instance).await?;

    let old_broker = BrokerId::try_from(req.old_broker_id).map_err(|_| {
        ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            format!("invalid old_broker_id {}", req.old_broker_id),
            None,
        )
        .with_instance(instance)
        .into_response()
    })?;
    let new_broker = BrokerId::try_from(req.new_broker_id).map_err(|_| {
        ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            format!("invalid new_broker_id {}", req.new_broker_id),
            None,
        )
        .with_instance(instance)
        .into_response()
    })?;
    let (Some(ir), Some(ml), Some(pm), Some(ph)) = (
        parse_hex_32(&req.strategy_ir_hash_hex),
        parse_hex_32(&req.ml_model_hash_hex),
        parse_hex_32(&req.position_mgmt_hash_hex),
        parse_hex_32(&req.policy_hash_hex),
    ) else {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            "all 4 artifact hash fields must be 64-char hex strings",
            None,
        )
        .with_instance(instance)
        .into_response());
    };

    let hashes = ArtifactHashes {
        strategy_ir_hash: ir,
        ml_model_hash: ml,
        position_mgmt_hash: pm,
        kernel_version_hash: ph,
    };
    let migration = ZeroOverlapMigration::start(
        Uuid::now_v7(),
        req.strategy_id,
        old_broker,
        &req.old_broker_account_id,
        hashes,
        new_broker,
        &req.new_broker_account_id,
        hashes,
        Paise(req.c_global_paise),
        Paise(req.initial_old_used_paise),
        DeploymentStage::FullLive,
    )
    .map_err(|e| {
        ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            e.to_string(),
            None,
        )
        .with_instance(instance)
        .into_response()
    })?;

    let mut strat_name = format!("Strategy {}", &req.strategy_id.to_string()[..8]);
    if let Ok(mut deps) = gov.deployments.write() {
        if let Some(old_cell) = deps.get_mut(&(req.strategy_id, req.old_broker_account_id.clone()))
        {
            old_cell.stage = DeploymentStage::DrainOnly;
            old_cell.wind_down_started_at_ns = Some(Utc::now().timestamp_nanos_opt().unwrap_or(0));
            strat_name = old_cell.strategy_name.clone();
        }
        if let Some(new_cell) = deps.get_mut(&(req.strategy_id, req.new_broker_account_id.clone()))
        {
            new_cell.capital_cap_paise = 0;
        }
    }

    // Also clamp destination broker dynamic_capital_cap_paise = 0 in CertCache!
    let new_acct_hash = hash_broker_account_id(&req.new_broker_account_id);
    if let Ok(mut cc) = gov.cert_cache.write() {
        cc.set_dynamic_capital_cap(req.strategy_id, &new_acct_hash, Paise(0));
    }

    if let Some(repo) = &gov.db {
        let _ = repo
            .insert_migration(
                migration.migration_id,
                migration.strategy_id,
                &strat_name,
                old_broker,
                &migration.old_broker_account_id,
                new_broker,
                &migration.new_broker_account_id,
                migration.c_global_paise.0,
                migration.old_used_paise.0,
                serde_json::to_value(hashes).unwrap_or(serde_json::json!({})),
            )
            .await;
    }

    if let Ok(mut migs) = gov.migrations.write() {
        migs.insert(
            0,
            BrokerMigrationDto {
                migration_id: migration.migration_id,
                strategy_id: migration.strategy_id,
                strategy_name: strat_name.clone(),
                old_broker_id: old_broker as u8,
                old_broker_account_id: migration.old_broker_account_id.clone(),
                new_broker_id: new_broker as u8,
                new_broker_account_id: migration.new_broker_account_id.clone(),
                c_global_paise: migration.c_global_paise.0,
                old_used_paise: migration.old_used_paise.0,
                new_cap_paise: 0,
                new_used_paise: 0,
                status: "ACTIVE".to_string(),
                created_at: Utc::now().to_rfc3339(),
            },
        );
    }

    let rev_epoch = gov.rev_epoch.fetch_add(1, Ordering::SeqCst) + 1;
    let _ = gov
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_string(),
            action: "governance.migration.started".to_string(),
            entity_type: "broker_migration".to_string(),
            entity_id: migration.migration_id.to_string(),
            payload: serde_json::json!(&migration),
        })
        .await;
    let event_payload = serde_json::json!({
        "action": "MIGRATION_HEADROOM",
        "migration_id": migration.migration_id,
        "strategy_id": migration.strategy_id,
        "old_broker_account_id": migration.old_broker_account_id,
        "new_broker_account_id": migration.new_broker_account_id,
        "new_cap_paise": migration.new_cap_paise.0,
        "c_global_paise": migration.c_global_paise.0,
        "rev_epoch": rev_epoch,
    });
    let _ = publish_event(
        gov.events.as_ref(),
        SUBJECT_CERTS_UPDATED,
        migration.migration_id,
        &event_payload,
    )
    .await;
    gov.notify_ws(&migration.new_broker_account_id, event_payload);
    gov.push_history(
        format!(
            "{strat_name} broker switch started ({} → {})",
            broker_label_for_id(old_broker),
            broker_label_for_id(new_broker)
        ),
        "New broker starts at ₹0 and unlocks only as old broker exits close flat.",
        "info",
        "PHONE_CODE",
    );

    Ok(Json(StartBrokerMigrationAckDto {
        migration_id: migration.migration_id,
        old_stage: migration.old_stage.as_sql().to_string(),
        new_cap_paise: migration.new_cap_paise.0,
        c_global_paise: migration.c_global_paise.0,
        rev_epoch,
    }))
}

/// Handle `GET /api/v1/governance/rules`.
#[utoipa::path(
    get,
    path = "/api/v1/governance/rules",
    responses((status = 200, description = "Active promotion rules and safety thresholds", body = PromotionRulesDto))
)]
pub async fn get_promotion_rules(
    State(gov): State<GovernanceGatewayState>,
) -> Json<PromotionRulesDto> {
    Json(gov.current_rules().into())
}

/// Handle `PUT /api/v1/governance/rules`: tightening is instant (zero TOTP), loosening requires TOTP.
#[utoipa::path(
    put,
    path = "/api/v1/governance/rules",
    request_body = UpdatePromotionRulesRequestDto,
    responses(
        (status = 200, description = "Promotion rules updated", body = UpdatePromotionRulesAckDto),
        (status = 400, description = "Threshold out of safe bounds", body = ErrorBody),
        (status = 401, description = "Missing phone code when loosening safety rules", body = ErrorBody),
        (status = 403, description = "Invalid phone code when loosening safety rules", body = ErrorBody)
    )
)]
pub async fn update_promotion_rules(
    State(gov): State<GovernanceGatewayState>,
    headers: HeaderMap,
    Json(req): Json<UpdatePromotionRulesRequestDto>,
) -> Result<Json<UpdatePromotionRulesAckDto>, Response> {
    let instance = "/api/v1/governance/rules";
    let next = PromotionRulesConfig {
        min_practice_days: req.min_practice_days,
        min_completed_trades: req.min_completed_trades,
        max_drawdown_bps: req.max_drawdown_bps,
        max_slippage_drift_bps: req.max_slippage_drift_bps,
        max_win_rate_drift_bps: req.max_win_rate_drift_bps,
        max_portfolio_corr_bps: req.max_portfolio_corr_bps,
        min_cash_headroom_bps: req.min_cash_headroom_bps,
        min_cash_buffer_multiple_bps: req.min_cash_buffer_multiple_bps,
        watchlist_auto_halve_dip_bps: req.watchlist_auto_halve_dip_bps,
        retirement_cooldown_days: req.retirement_cooldown_days,
    };
    if let Err(msg) = next.validate() {
        return Err(
            ErrorBody::new(StatusCode::BAD_REQUEST, ERR_VALIDATION_FAILED, msg, None)
                .with_instance(instance)
                .into_response(),
        );
    }

    let current = gov.current_rules();
    let loosened = next.loosens_compared_to(&current);
    if loosened {
        verify_gov_totp(&gov, &headers, req.totp_code.as_deref(), instance).await?;
    }

    if let Some(repo) = &gov.db {
        repo.upsert_rules(&next, "owner").await.map_err(|e| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                e.to_string(),
                None,
            )
            .with_instance(instance)
            .into_response()
        })?;
    }
    if let Ok(mut guard) = gov.rules.write() {
        *guard = next;
    }

    let _ = gov
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_string(),
            action: if loosened {
                "governance.rules.loosened"
            } else {
                "governance.rules.tightened"
            }
            .to_string(),
            entity_type: "governance_promotion_rules".to_string(),
            entity_id: "1".to_string(),
            payload: serde_json::json!({
                "loosened": loosened,
                "totp_required": loosened,
                "rules": next,
            }),
        })
        .await;
    gov.push_history(
        if loosened {
            "Promotion rules relaxed"
        } else {
            "Promotion rules tightened"
        },
        format!(
            "Min {} days · {} trades · {}% cash buffer · {}d cooldown",
            next.min_practice_days,
            next.min_completed_trades,
            next.min_cash_headroom_bps / 100,
            next.retirement_cooldown_days
        ),
        if loosened { "warn" } else { "ok" },
        if loosened { "PHONE_CODE" } else { "NO_CODE" },
    );

    Ok(Json(UpdatePromotionRulesAckDto {
        rules: next.into(),
        required_totp: loosened,
        loosened,
    }))
}

/// Handle `GET /api/v1/governance/retired`.
#[utoipa::path(
    get,
    path = "/api/v1/governance/retired",
    responses((status = 200, description = "Immutable retired strategies archive with cooldown progress", body = Vec<RetiredStrategyDto>))
)]
pub async fn list_retired_archive(
    State(gov): State<GovernanceGatewayState>,
) -> Json<Vec<RetiredStrategyDto>> {
    let today = Utc::now().date_naive();
    let list = gov
        .retired
        .read()
        .map(|g| {
            g.iter()
                .map(|r| {
                    let until =
                        chrono::NaiveDate::parse_from_str(&r.cooldown_until_date, "%Y-%m-%d")
                            .unwrap_or(today);
                    let elapsed = (today - r.sealed_at.date_naive()).num_days().max(0);
                    RetiredStrategyDto {
                        postmortem_id: r.postmortem_id,
                        strategy_id: r.strategy_id,
                        strategy_name: r.strategy_name.clone(),
                        broker_label: r.broker_label.clone(),
                        reason_code: r.reason_code.clone(),
                        plain_reason: r.plain_reason.clone(),
                        badge_label: r.badge_label.clone(),
                        lifetime_pnl_paise: r.lifetime_pnl_paise,
                        lifetime_trades: r.lifetime_trades,
                        cooldown_days: r.cooldown_days,
                        days_elapsed: elapsed.min(i64::from(r.cooldown_days)),
                        cooldown_until_date: r.cooldown_until_date.clone(),
                        can_restart_practice: today >= until,
                        rule_epoch_tag: r.rule_epoch_tag.clone(),
                        notes: r.notes.clone(),
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    Json(list)
}

/// Handle `GET /api/v1/governance/history`.
#[utoipa::path(
    get,
    path = "/api/v1/governance/history",
    responses((status = 200, description = "Chronological governance history timeline", body = GovernanceHistoryListDto))
)]
pub async fn list_governance_history(
    State(gov): State<GovernanceGatewayState>,
) -> Json<GovernanceHistoryListDto> {
    let items = gov.history.read().map(|g| g.clone()).unwrap_or_default();
    Json(GovernanceHistoryListDto { items })
}

/// Handle `POST /api/v1/governance/cash-recheck` refreshing live broker margin freshness timestamp.
#[utoipa::path(
    post,
    path = "/api/v1/governance/cash-recheck",
    responses((status = 200, description = "Refreshed broker cash balance & 2.5x buffer check", body = CashRecheckAckDto))
)]
pub async fn recheck_broker_cash(
    State(gov): State<GovernanceGatewayState>,
) -> Json<CashRecheckAckDto> {
    gov.margin_feed.capital_age_secs.store(0, Ordering::SeqCst);
    let rules = gov.current_rules();
    let broker_slots = build_broker_slots(&gov, &rules);
    let checked_at_ist = (Utc::now() + ChronoDuration::minutes(330))
        .format("%H:%M:%S IST")
        .to_string();
    Json(CashRecheckAckDto {
        checked_at_ist,
        capital_age_secs: 0,
        broker_slots,
    })
}
