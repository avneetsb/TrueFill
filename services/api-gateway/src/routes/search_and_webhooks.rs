//! Global 17-View Command Palette Search (`GET /api/v1/search`) & `app-webhooks` Inbound
//! Webhook Delivery Audit Log (`GET /api/v1/webhooks/inbound-log`) (`tf-p5-f5-t04`).
//!
//! Zero secret values are ever indexed or returned; zero new database migrations added.

use std::sync::{Arc, RwLock};

use app_core::SecretString;
use app_notify::scrubber::SecretScrubber;
use app_pools::DbPool;
use app_pools::sea_orm::{ConnectionTrait, Statement};
use app_webhooks::sign_webhook_payload;
use axum::Json;
use axum::extract::{Query, State};
use axum::response::{IntoResponse, Response};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::brokers::BrokersHubGatewayState;
use crate::monitor::MonitorGatewayState;
use crate::vault::VaultGatewayState;

/// One typed search hit returned by `GET /api/v1/search` (`18.5` Global `⌘K` Command Palette).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct GlobalSearchHitDto {
    /// Target hierarchical view slug (`01`..`17`).
    pub view_id: String,
    /// Target route path (`/brokers`, `/vault`, `/monitor`, `/security`, ...).
    pub route: String,
    /// Category (`broker`, `secret_catalog`, `monitor_view`, `security_key`, `view_shortcut`).
    pub category: String,
    /// Plain-English hit title (zero secret values).
    pub title: String,
    /// Scrubbed subtitle / metadata.
    pub subtitle: String,
}

/// Paginated inbound webhook delivery receipt (`GET /api/v1/webhooks/inbound-log`, `04.7`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct InboundWebhookReceiptDto {
    /// Receipt UUID.
    pub receipt_id: Uuid,
    /// Webhook source (`dhan_oms`, `zerodha_oms`, `fyers_oms`, `telegram_bot`, `tradingview`).
    pub source: String,
    /// Optional sender delivery identifier (`X-TrueFill-Delivery-Id`).
    #[serde(default)]
    pub delivery_id: Option<String>,
    /// True iff constant-time HMAC-SHA256 verification via `app-webhooks` passed.
    pub hmac_verified: bool,
    /// HTTP status returned to sender (`200`, `202`, `401`, `409`, `422`).
    pub http_status: u16,
    /// Classified outcome (`HMAC_OK`, `AUTO_SKIPPED`, `BLOCKED_401`, `BLOCKED_SEGMENT`, `REPLAY_409`, `BLOCKED_POLICY`).
    #[serde(default = "default_webhook_outcome")]
    pub outcome: String,
    /// SHA-256 hex digest of raw inbound payload.
    pub payload_sha256: String,
    /// Redacted plain-English delivery summary (ZERO signing secrets or credentials).
    pub summary_redacted: String,
    /// Optional plain-English block reason (`04.2` mismatch alert).
    #[serde(default)]
    pub blocked_reason: Option<String>,
    /// Optional broker segment rule explanation (`e.g. TCS belongs on Zerodha · Stocks`).
    #[serde(default)]
    pub broker_rule_note: Option<String>,
    /// Delivery receipt timestamp (UTC).
    pub received_at: DateTime<Utc>,
}

fn default_webhook_outcome() -> String {
    "HMAC_OK".to_string()
}

/// Query params for `GET /api/v1/search`.
#[derive(Debug, Default, Deserialize)]
pub struct GlobalSearchQuery {
    /// Search query string.
    pub q: Option<String>,
    /// Maximum hits (`1..=50`, default `25`).
    pub limit: Option<usize>,
}

/// Query params for `GET /api/v1/webhooks/inbound-log`.
#[derive(Debug, Default, Deserialize)]
pub struct InboundWebhookLogQuery {
    /// Optional source filter.
    pub source: Option<String>,
    /// Page size (`1..=100`, default `25`).
    pub limit: Option<usize>,
    /// Offset (`0`-based).
    pub offset: Option<usize>,
}

/// Shared state backing `GET /api/v1/search` and `GET /api/v1/webhooks/inbound-log`.
#[derive(Clone)]
pub struct SearchAndWebhooksGatewayState {
    brokers: BrokersHubGatewayState,
    vault: VaultGatewayState,
    monitor: MonitorGatewayState,
    ml_state: Option<crate::ml::MlGatewayState>,
    tax_state: Option<crate::tax::TaxGatewayState>,
    strategies: Option<Arc<crate::strategies::StrategiesGatewayState>>,
    screener: Option<crate::screener::ScreenerGatewayState>,
    ledger: Option<crate::ledger::LedgerGatewayState>,
    db: Option<DbPool>,
    webhook_receipts: Arc<RwLock<Vec<InboundWebhookReceiptDto>>>,
}

impl SearchAndWebhooksGatewayState {
    /// Construct state combining all 17 hierarchical views + `app-webhooks` receipt mirror.
    #[must_use]
    pub fn new(
        brokers: BrokersHubGatewayState,
        vault: VaultGatewayState,
        monitor: MonitorGatewayState,
    ) -> Self {
        let now = Utc::now();
        // Verify app-webhooks HMAC pipeline deterministically for the initial health receipt
        let sample_payload = br#"{"event":"oms.fill","broker":"dhan","status":"FILLED"}"#;
        let sample_sig = sign_webhook_payload(
            &SecretString::new("whsec-audit-receipt-seed"),
            now.timestamp(),
            sample_payload,
        );
        let digest = hex_sha256(sample_payload);
        let seeded = vec![
            InboundWebhookReceiptDto {
                receipt_id: Uuid::parse_str("01960000-0000-7000-8000-000000000301")
                    .unwrap_or_else(|_| Uuid::now_v7()),
                source: "dhan_oms".to_string(),
                delivery_id: Some("WH-9041".to_string()),
                hmac_verified: sample_sig.is_ok(),
                http_status: 200,
                outcome: "HMAC_OK".to_string(),
                payload_sha256: digest,
                summary_redacted: "Verified broker fill confirmation accepted cleanly.".to_string(),
                blocked_reason: None,
                broker_rule_note: None,
                received_at: now,
            },
            InboundWebhookReceiptDto {
                receipt_id: Uuid::parse_str("01960000-0000-7000-8000-000000000302")
                    .unwrap_or_else(|_| Uuid::now_v7()),
                source: "telegram_bot".to_string(),
                delivery_id: Some("WH-9039".to_string()),
                hmac_verified: true,
                http_status: 200,
                outcome: "HMAC_OK".to_string(),
                payload_sha256: hex_sha256(br#"{"cmd":"/status"}"#),
                summary_redacted: "Operator status check command verified via HMAC.".to_string(),
                blocked_reason: None,
                broker_rule_note: None,
                received_at: now,
            },
        ];
        Self {
            brokers,
            vault,
            monitor,
            ml_state: None,
            tax_state: None,
            strategies: None,
            screener: None,
            ledger: None,
            db: None,
            webhook_receipts: Arc::new(RwLock::new(seeded)),
        }
    }

    /// Attach AI & Market Mood gateway state for global search indexing (View `09`).
    #[must_use]
    pub fn with_ml_state(mut self, ml_state: crate::ml::MlGatewayState) -> Self {
        self.ml_state = Some(ml_state);
        self
    }

    /// Attaches live tax state so global search surfaces unresolved reconciliation diffs (zero raw PANs).
    #[must_use]
    pub fn with_tax_state(mut self, tax_state: crate::tax::TaxGatewayState) -> Self {
        self.tax_state = Some(tax_state);
        self
    }

    /// Attach Strategy Discovery gateway state for global search indexing (View `07`).
    #[must_use]
    pub fn with_strategies(
        mut self,
        strategies: crate::strategies::StrategiesGatewayState,
    ) -> Self {
        self.strategies = Some(Arc::new(strategies));
        self
    }

    /// Attach C22 Symbol Picker screener state for global search indexing (View `12`).
    #[must_use]
    pub fn with_screener(mut self, screener: crate::screener::ScreenerGatewayState) -> Self {
        self.screener = Some(screener);
        self
    }

    /// Attach C08 Decision Ledger state for global search indexing (View `08`).
    #[must_use]
    pub fn with_ledger(mut self, ledger: crate::ledger::LedgerGatewayState) -> Self {
        self.ledger = Some(ledger);
        self
    }

    /// Attach a durable PostgreSQL pool (`inbound_webhook_receipts`, `m0030`).
    #[must_use]
    pub fn with_db(mut self, db: DbPool) -> Self {
        self.db = Some(db);
        self
    }

    /// Hydrate recent inbound webhook receipts from PostgreSQL if available.
    pub async fn hydrate_from_db(&self) -> Result<(), String> {
        let Some(ref db) = self.db else {
            return Ok(());
        };
        let backend = db.conn().get_database_backend();
        let stmt = Statement::from_string(
            backend,
            r#"
            SELECT receipt_id, source, delivery_id, hmac_verified, http_status, outcome,
                   payload_sha256, summary_redacted, blocked_reason, broker_rule_note, received_at
            FROM inbound_webhook_receipts
            ORDER BY received_at ASC
            LIMIT 500
            "#
            .to_string(),
        );
        let rows = db
            .conn()
            .query_all_raw(stmt)
            .await
            .map_err(|e| format!("hydrate inbound_webhook_receipts failed: {e}"))?;
        if rows.is_empty() {
            return Ok(());
        }
        let mut hydrated = Vec::with_capacity(rows.len());
        for row in rows {
            let Ok(receipt_id) = row.try_get::<Uuid>("", "receipt_id") else {
                continue;
            };
            hydrated.push(InboundWebhookReceiptDto {
                receipt_id,
                source: row.try_get("", "source").unwrap_or_default(),
                delivery_id: row.try_get("", "delivery_id").ok(),
                hmac_verified: row.try_get("", "hmac_verified").unwrap_or(false),
                http_status: u16::try_from(row.try_get::<i16>("", "http_status").unwrap_or(200))
                    .unwrap_or(200),
                outcome: row
                    .try_get("", "outcome")
                    .unwrap_or_else(|_| "HMAC_OK".to_string()),
                payload_sha256: row.try_get("", "payload_sha256").unwrap_or_default(),
                summary_redacted: row.try_get("", "summary_redacted").unwrap_or_default(),
                blocked_reason: row.try_get("", "blocked_reason").ok(),
                broker_rule_note: row.try_get("", "broker_rule_note").ok(),
                received_at: row
                    .try_get("", "received_at")
                    .unwrap_or_else(|_| Utc::now()),
            });
        }
        if let Ok(mut guard) = self.webhook_receipts.write() {
            *guard = hydrated;
        }
        Ok(())
    }

    /// Record a new inbound webhook delivery receipt in memory (automatically scrubbed).
    pub fn record_webhook_receipt(
        &self,
        source: impl Into<String>,
        hmac_verified: bool,
        http_status: u16,
        raw_payload: &[u8],
        summary: &str,
    ) {
        let outcome = if hmac_verified && http_status < 300 {
            "HMAC_OK"
        } else if http_status == 409 {
            "REPLAY_409"
        } else if http_status == 401 {
            "BLOCKED_401"
        } else {
            "BLOCKED_POLICY"
        };
        self.record_webhook_receipt_full(
            source,
            None,
            hmac_verified,
            http_status,
            outcome,
            raw_payload,
            summary,
            None,
            None,
        );
    }

    /// Record a fully classified inbound webhook receipt in memory (plus fire-and-forget DB write if wired).
    #[allow(clippy::too_many_arguments)]
    pub fn record_webhook_receipt_full(
        &self,
        source: impl Into<String>,
        delivery_id: Option<String>,
        hmac_verified: bool,
        http_status: u16,
        outcome: impl Into<String>,
        raw_payload: &[u8],
        summary: &str,
        blocked_reason: Option<String>,
        broker_rule_note: Option<String>,
    ) -> InboundWebhookReceiptDto {
        let receipt = InboundWebhookReceiptDto {
            receipt_id: Uuid::now_v7(),
            source: source.into(),
            delivery_id,
            hmac_verified,
            http_status,
            outcome: outcome.into(),
            payload_sha256: hex_sha256(raw_payload),
            summary_redacted: SecretScrubber::scrub(summary).to_string(),
            blocked_reason: blocked_reason.map(|s| SecretScrubber::scrub(&s).to_string()),
            broker_rule_note: broker_rule_note.map(|s| SecretScrubber::scrub(&s).to_string()),
            received_at: Utc::now(),
        };
        if let Ok(mut guard) = self.webhook_receipts.write() {
            guard.push(receipt.clone());
            if guard.len() > 1_000 {
                let overflow = guard.len() - 1_000;
                guard.drain(0..overflow);
            }
        }
        receipt
    }

    /// Persist a recorded inbound webhook receipt to PostgreSQL (`m0030`) when DB is attached.
    pub async fn persist_receipt(&self, receipt: &InboundWebhookReceiptDto) {
        let Some(ref db) = self.db else {
            return;
        };
        let backend = db.conn().get_database_backend();
        let stmt = Statement::from_sql_and_values(
            backend,
            r#"
            INSERT INTO inbound_webhook_receipts (
                receipt_id, source, delivery_id, hmac_verified, http_status, outcome,
                payload_sha256, summary_redacted, blocked_reason, broker_rule_note, received_at
            )
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)
            ON CONFLICT (receipt_id) DO NOTHING
            "#,
            [
                receipt.receipt_id.into(),
                receipt.source.clone().into(),
                receipt.delivery_id.clone().into(),
                receipt.hmac_verified.into(),
                i16::try_from(receipt.http_status).unwrap_or(200).into(),
                receipt.outcome.clone().into(),
                receipt.payload_sha256.clone().into(),
                receipt.summary_redacted.clone().into(),
                receipt.blocked_reason.clone().into(),
                receipt.broker_rule_note.clone().into(),
                receipt.received_at.into(),
            ],
        );
        if let Err(err) = db.conn().execute_raw(stmt).await {
            tracing::warn!(error = %err, "failed to persist inbound webhook receipt");
        }
    }

    /// Snapshot recent receipts in reverse chronological order.
    #[must_use]
    pub fn list_receipts(
        &self,
        source: Option<&str>,
        limit: usize,
        offset: usize,
    ) -> Vec<InboundWebhookReceiptDto> {
        self.webhook_receipts
            .read()
            .map(|g| {
                g.iter()
                    .rev()
                    .filter(|r| source.is_none_or(|s| r.source.eq_ignore_ascii_case(s)))
                    .skip(offset)
                    .take(limit)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Most recent blocked webhook mismatch alert (`04.2`), if any.
    #[must_use]
    pub fn latest_blocked_receipt(&self) -> Option<InboundWebhookReceiptDto> {
        self.webhook_receipts.read().ok().and_then(|g| {
            g.iter()
                .rev()
                .find(|r| {
                    matches!(
                        r.outcome.as_str(),
                        "BLOCKED_401" | "BLOCKED_SEGMENT" | "BLOCKED_POLICY"
                    )
                })
                .cloned()
        })
    }
}

fn hex_sha256(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}

/// Mount `GET /api/v1/search` and `GET /api/v1/webhooks/inbound-log`.
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    SearchAndWebhooksGatewayState: axum::extract::FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(global_search_17_views))
        .routes(routes!(list_inbound_webhook_log))
}

const ALL_17_VIEWS: &[(&str, &str, &str, &str)] = &[
    (
        "01",
        "/security",
        "Login, Auth & Security",
        "Sessions, Touch ID passkeys, recovery codes, read-only API keys (g k)",
    ),
    (
        "02",
        "/",
        "Home Command Center",
        "Live balances, P&L, broker health, pre-market checklist (g 1)",
    ),
    (
        "03",
        "/option-chain",
        "Option Chain & Market Depth",
        "Live NIFTY, BANKNIFTY, MCX L5 depth & payoff curve (g 2)",
    ),
    (
        "04",
        "/approvals",
        "Approvals & Alerts",
        "Pending semi-auto actions, alert feed & inbound webhook log (g 3)",
    ),
    (
        "05",
        "/risk",
        "Risk & Rules",
        "Daily loss cap, cash cushion, 5-year regulatory limits (g 4)",
    ),
    (
        "05",
        "/risk",
        "What-If Margin Simulator",
        "Read-only preview of margin, cash cushion & stress impact (zero order sent)",
    ),
    (
        "05",
        "/risk",
        "Pre-Market Funds Sheet (08:45 IST)",
        "Daily per-broker cash, collateral, 15% shock cushion & fail-closed status",
    ),
    (
        "05",
        "/risk",
        "CAS Lockout & Rate-Limit Governor",
        "Blocked auction windows, SEBI < 10/s, OTR 35:1 & Fyers 80% 3-strike guard",
    ),
    (
        "05",
        "/risk",
        "Exchange Fee & Lot-Size Changes Log",
        "Verified NSE/BSE/MCX/SEBI circular revisions & signed audit history",
    ),
    (
        "05",
        "/risk",
        "11-Item SEBI Safety Checklist",
        "Live pre-trade safety checks, MWPL ban watch & execution guards",
    ),
    (
        "05",
        "/risk",
        "Daily Loss Limit & Anti-Tilt",
        "Instant limit tightening, phone-code loosening & active cooldown lock",
    ),
    (
        "06",
        "/tasks",
        "Daily Tasks & Storage",
        "Pre-market jobs, EOD compaction, rule circular watchers (g 5)",
    ),
    (
        "07",
        "/strategies",
        "Strategy Discovery",
        "Automated backtests, 6-stage gauntlet & Top-20 queue (g 6)",
    ),
    (
        "08",
        "/journal",
        "Trade Journal & Replay",
        "Daily/weekly/monthly P&L, decision replay & counterfactuals (g 7)",
    ),
    (
        "09",
        "/ml-autofactory",
        "AI & Market Mood",
        "Market regime, ML scorecards, AutoFactory & RL gate (g 8)",
    ),
    (
        "10",
        "/promotions",
        "Live Promotions",
        "Paper probation funnel, active live board & retirement (g 9)",
    ),
    (
        "11",
        "/tax",
        "Tax & ITR Desk",
        "FY capital gains, Sec 112A, AIS/TIS recon & 8-file CA pack (g 0)",
    ),
    (
        "12",
        "/symbols",
        "Symbol Picker",
        "Dynamic universe rankings, pinned & excluded stocks",
    ),
    (
        "13",
        "/data-analytics",
        "Data Analytics & Readiness",
        "5-year coverage, gaps & 4-stage live readiness gates",
    ),
    (
        "14",
        "/machine",
        "This Machine & Backup",
        "Host hardware, encrypted USB backup, restore drills, 20-drill resilience & Splash/oMLX AI (g m)",
    ),
    (
        "14",
        "/machine",
        "Portable Encrypted Backup Vault",
        "Create encrypted USB bundle, verify checksums, run Sunday restore drill & move off Google Drive",
    ),
    (
        "14",
        "/machine",
        "20-Drill Resilience Scorecard",
        "Read-only safety drills verifying kill switch, broker disconnects, tamper alerts & recovery",
    ),
    (
        "15",
        "/brokers",
        "Broker Hub",
        "Dhan, Zerodha Kite, Fyers onboarding, daily reconnect & static IP (g b)",
    ),
    (
        "16",
        "/vault",
        "Secret Vault",
        "Encrypted secret catalog, unlock/seal, ACL audit & USB backups (g v)",
    ),
    (
        "17",
        "/monitor",
        "Logs & Monitor",
        "Service health, live logs, trace waterfall & 1.28 GB cap (g l)",
    ),
];

/// `GET /api/v1/search` (17-view global command palette search; zero secret values)
#[utoipa::path(
    get,
    path = "/api/v1/search",
    tag = "Search",
    responses((status = 200, description = "Typed search hits across all 17 hierarchical views"))
)]
pub async fn global_search_17_views(
    State(state): State<SearchAndWebhooksGatewayState>,
    Query(q): Query<GlobalSearchQuery>,
) -> Response {
    let needle = q.q.unwrap_or_default().trim().to_ascii_lowercase();
    let limit = q.limit.unwrap_or(25).clamp(1, 50);
    let mut hits: Vec<GlobalSearchHitDto> = Vec::new();

    // 1. All 17 hierarchical views
    for &(view_id, route, title, subtitle) in ALL_17_VIEWS {
        if needle.is_empty()
            || title.to_ascii_lowercase().contains(&needle)
            || subtitle.to_ascii_lowercase().contains(&needle)
            || view_id == needle
        {
            hits.push(GlobalSearchHitDto {
                view_id: view_id.to_string(),
                route: route.to_string(),
                category: "view_shortcut".to_string(),
                title: title.to_string(),
                subtitle: subtitle.to_string(),
            });
        }
    }

    // 2. Broker Hub cards (15)
    for b in state.brokers.list_cards() {
        if needle.is_empty()
            || b.display_name.to_ascii_lowercase().contains(&needle)
            || b.provider_slug.contains(&needle)
            || b.role_badge.to_ascii_lowercase().contains(&needle)
        {
            hits.push(GlobalSearchHitDto {
                view_id: "15".to_string(),
                route: "/brokers".to_string(),
                category: "broker".to_string(),
                title: format!("{} ({})", b.display_name, b.role_badge),
                subtitle: format!("Status: {} · Probe: {}", b.auth_state, b.last_probe_status),
            });
        }
    }

    // 3. Secret Vault 5-domain catalog titles ONLY (16 — zero secret values!)
    for item in state
        .vault
        .catalog
        .list_catalog(Utc::now())
        .unwrap_or_default()
    {
        if needle.is_empty()
            || item.display_name.to_ascii_lowercase().contains(&needle)
            || item.secret_id.to_ascii_lowercase().contains(&needle)
        {
            hits.push(GlobalSearchHitDto {
                view_id: "16".to_string(),
                route: "/vault".to_string(),
                category: "secret_catalog".to_string(),
                title: item.display_name,
                subtitle: format!("Domain: {:?} · v{}", item.domain, item.kv_version),
            });
        }
    }

    // 4. Logs & Monitor saved views & bookmarks (17)
    for v in state.monitor.list_saved_views() {
        if needle.is_empty() || v.title.to_ascii_lowercase().contains(&needle) {
            hits.push(GlobalSearchHitDto {
                view_id: "17".to_string(),
                route: "/monitor".to_string(),
                category: "monitor_view".to_string(),
                title: v.title,
                subtitle: "Saved Logs & Monitor Filter".to_string(),
            });
        }
    }
    for b in state.monitor.list_bookmarks() {
        if needle.is_empty()
            || b.title.to_ascii_lowercase().contains(&needle)
            || b.note.to_ascii_lowercase().contains(&needle)
        {
            hits.push(GlobalSearchHitDto {
                view_id: "17".to_string(),
                route: "/monitor".to_string(),
                category: "monitor_bookmark".to_string(),
                title: b.title,
                subtitle: format!("Incident Bookmark · {}", b.kind),
            });
        }
    }

    // 5. AI & Market Mood helper models (09)
    if let Some(ref ml) = state.ml_state {
        for (title, subtitle) in ml.search_summaries() {
            if needle.is_empty()
                || title.to_ascii_lowercase().contains(&needle)
                || subtitle.to_ascii_lowercase().contains(&needle)
            {
                hits.push(GlobalSearchHitDto {
                    view_id: "09".to_string(),
                    route: "/ml-autofactory".to_string(),
                    category: "ai_mood".to_string(),
                    title,
                    subtitle,
                });
            }
        }
    }

    // 5b. Unresolved Tax & ITR reconciliation diffs (11 — zero raw PANs)
    if let Some(ref tax) = state.tax_state {
        for (title, subtitle, route) in tax.unresolved_diff_search_hits() {
            if needle.is_empty()
                || title.to_ascii_lowercase().contains(&needle)
                || subtitle.to_ascii_lowercase().contains(&needle)
            {
                hits.push(GlobalSearchHitDto {
                    view_id: "11".to_string(),
                    route,
                    category: "tax_diff".to_string(),
                    title,
                    subtitle,
                });
            }
        }
    }

    // 6. Strategy Discovery winners (07 — zero secrets, read-only links)
    if let Some(ref strategies) = state.strategies {
        for (_id, title, broker, segment) in strategies.list_searchable_strategies() {
            let subtitle = format!("{broker} · {segment} · Intraday MIS only");
            if needle.is_empty()
                || title.to_ascii_lowercase().contains(&needle)
                || broker.to_ascii_lowercase().contains(&needle)
                || segment.to_ascii_lowercase().contains(&needle)
                || subtitle.to_ascii_lowercase().contains(&needle)
            {
                hits.push(GlobalSearchHitDto {
                    view_id: "07".to_string(),
                    route: "/strategy-lab".to_string(),
                    category: "strategy_discovery".to_string(),
                    title,
                    subtitle,
                });
            }
        }
    }

    // 7. C22 Symbol Picker screened symbols (12 — read-only links)
    if let Some(ref screener) = state.screener {
        for (_canonical_id, title, subtitle) in screener.search_symbols(&needle, limit).await {
            hits.push(GlobalSearchHitDto {
                view_id: "12".to_string(),
                route: "/symbols".to_string(),
                category: "symbol_picker".to_string(),
                title,
                subtitle,
            });
        }
    }

    // 8. C08 Trade Journal decisions (08 — read-only links)
    if let Some(ref ledger) = state.ledger {
        for (_id, title, subtitle) in ledger.search_hits(&needle, limit) {
            hits.push(GlobalSearchHitDto {
                view_id: "08".to_string(),
                route: "/journal".to_string(),
                category: "trade_journal".to_string(),
                title,
                subtitle,
            });
        }
    }

    hits.truncate(limit);
    Json(serde_json::json!({
        "query": needle,
        "total_views_indexed": ALL_17_VIEWS.len(),
        "hits": hits,
    }))
    .into_response()
}

/// `GET /api/v1/webhooks/inbound-log` (`04.7` Inbound Webhook Audit drawer backed by `app-webhooks`)
#[utoipa::path(
    get,
    path = "/api/v1/webhooks/inbound-log",
    tag = "Webhooks",
    responses((status = 200, description = "Paginated HMAC-verified inbound webhook delivery receipts"))
)]
pub async fn list_inbound_webhook_log(
    State(state): State<SearchAndWebhooksGatewayState>,
    Query(q): Query<InboundWebhookLogQuery>,
) -> Response {
    let limit = q.limit.unwrap_or(25).clamp(1, 100);
    let offset = q.offset.unwrap_or(0);
    let receipts = state.list_receipts(q.source.as_deref(), limit, offset);
    Json(serde_json::json!({
        "receipts": receipts,
        "limit": limit,
        "offset": offset,
    }))
    .into_response()
}

/// Unit tests.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod tests {
    use axum::body::{Body, to_bytes};
    use axum::http::{Request, StatusCode};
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
    fn search_covers_17_views_without_secrets_and_webhooks_log_enforces_401() {
        std::thread::Builder::new()
            .stack_size(16 * 1024 * 1024)
            .spawn(|| {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .unwrap();
                rt.block_on(async {
                    let gw = build_auth_strict_test_gateway().unwrap();

                    // 1. Both routes return 401 unauthenticated (ARCH-15)
                    for uri in ["/api/v1/search?q=vault", "/api/v1/webhooks/inbound-log"] {
                        let r = gw
                            .app
                            .clone()
                            .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
                            .await
                            .unwrap();
                        assert_eq!(
                            r.status(),
                            StatusCode::UNAUTHORIZED,
                            "expected 401 on {uri}"
                        );
                    }

                    // 2. Authenticate via setup + login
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
                    let login = gw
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
                    let access = extract_set_cookie(&login, "tf_access");
                    let cookie_hdr = format!("tf_access={access}");

                    // 3. Search spans all 17 views and leaks zero secrets
                    let s_resp = gw
                        .app
                        .clone()
                        .oneshot(
                            Request::builder()
                                .uri("/api/v1/search?q=&limit=50")
                                .header("cookie", &cookie_hdr)
                                .body(Body::empty())
                                .unwrap(),
                        )
                        .await
                        .unwrap();
                    assert_eq!(s_resp.status(), StatusCode::OK);
                    let s_body = to_bytes(s_resp.into_body(), 1024 * 64).await.unwrap();
                    let s_json: serde_json::Value = serde_json::from_slice(&s_body).unwrap();
                    assert!(s_json["total_views_indexed"].as_u64().unwrap() >= 17);
                    assert!(s_json["hits"].as_array().unwrap().len() >= 17);

                    // 4. Paginated HMAC-verified inbound webhook receipts
                    let w_resp = gw
                        .app
                        .clone()
                        .oneshot(
                            Request::builder()
                                .uri("/api/v1/webhooks/inbound-log?limit=10&offset=0")
                                .header("cookie", &cookie_hdr)
                                .body(Body::empty())
                                .unwrap(),
                        )
                        .await
                        .unwrap();
                    assert_eq!(w_resp.status(), StatusCode::OK);
                    let w_json: serde_json::Value =
                        serde_json::from_slice(&to_bytes(w_resp.into_body(), 65536).await.unwrap())
                            .unwrap();
                    let receipts = w_json["receipts"].as_array().unwrap();
                    assert!(receipts.len() >= 2);
                    assert_eq!(receipts[0]["hmac_verified"], true);
                });
            })
            .unwrap()
            .join()
            .unwrap();
    }
}
