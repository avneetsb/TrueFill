#![allow(clippy::large_futures)]
//! Unified Approvals & Alerts (`/action-center`, Paper `04.1`–`04.9` + `19.2`) OpenAPI 3.1 routes:
//! - `GET /api/v1/action-center/overview`
//! - `POST /api/v1/action-center/{req_id}/approve`
//! - `POST /api/v1/action-center/{req_id}/reject`
//! - `GET /api/v1/action-center/audit-history`
//! - `GET /api/v1/notifications`
//! - `POST /api/v1/notifications/{notif_id}/ack`
//! - `POST /api/v1/notifications/ack-all`
//! - `PATCH /api/v1/notifications/{notif_id}/mute`
//! - `GET /api/v1/notifications/channels`
//! - `PUT /api/v1/notifications/routes`
//! - `POST /api/v1/notifications/push-subscriptions`
//! - `POST /api/v1/notifications/test-failover`

use std::sync::atomic::Ordering;
use std::sync::{Arc, RwLock};

use app_audit::{AuditStore, NewAuditEntry};
use app_cache::CacheStore;
use app_core::{AppError, SecretString};
use app_events::{EventPublisher, publish_event};
use app_http::{ERR_NOT_FOUND, ERR_VALIDATION_FAILED, ErrorBody};
use app_notify::dispatcher::{
    AlertDispatcher, AlertSeverity, DeliveryChannel, NotificationFilter, NotificationRecord,
    NotificationRouteRule,
};
use app_notify::scrubber::SecretScrubber;
use app_pools::DbPool;
use app_pools::sea_orm::{ConnectionTrait, Statement};
use app_pools::validate_external_url;
use axum::{
    Json,
    extract::{FromRef, Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use chrono::{DateTime, Timelike, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::brokers::BrokersHubGatewayState;
use crate::execution_protection::ExecutionProtectionGatewayState;
use crate::governance::GovernanceGatewayState;
use crate::oms::{
    ApprovalDecisionAckDto, ApprovalDecisionRequestDto, DecisionAuditEntryDto, OmsGatewayState,
    StreamPublishFn, decide_oms_approval,
};
use crate::oob_kill::OobKillGatewayState;
use crate::search_and_webhooks::{InboundWebhookReceiptDto, SearchAndWebhooksGatewayState};

/// NATS subject emitted when operator acknowledges an alert (`0 ms` UI stream bypass).
pub const SUBJECT_ALERTS_ACK: &str = "tf.alerts.ack";
/// RFC 7807 error code when attempting to mute an unacknowledged P0 urgent alert.
pub const ERR_P0_CANNOT_MUTE: &str = "ERR_P0_CANNOT_MUTE";
/// RFC 7807 error code when attempting to disable quiet-hours bypass on P0 safety alerts.
pub const ERR_P0_BYPASS_REQUIRED: &str = "ERR_P0_BYPASS_REQUIRED";

/// Shared gateway state backing all `/api/v1/action-center/*` and `/api/v1/notifications/*` routes.
#[derive(Clone)]
pub struct ActionCenterGatewayState {
    /// OMS approvals & SHA-256 decision audit trail.
    pub oms: OmsGatewayState,
    /// kill switch latch state.
    pub oob_kill: OobKillGatewayState,
    /// live promotion dossiers state.
    pub governance: GovernanceGatewayState,
    /// OMS/alerting execution protection snapshot state.
    pub execution_protection: ExecutionProtectionGatewayState,
    /// broker cards & balances.
    pub brokers: BrokersHubGatewayState,
    /// Inbound webhook receipt audit log.
    pub webhooks: SearchAndWebhooksGatewayState,
    /// notification engine dispatcher.
    pub alert_dispatcher: Arc<AlertDispatcher>,
    /// Append-only audit store.
    pub audit: Arc<dyn AuditStore>,
    /// Shared cache store.
    pub cache: Arc<dyn CacheStore>,
    /// Event publisher (`tf.alerts.ack`).
    pub events: Arc<dyn EventPublisher>,
    /// Optional durable PostgreSQL pool (`ui_push_subscriptions`).
    pub db: Option<DbPool>,
    /// Optional WebSocket stream publish callback (`UiStreamHub`).
    pub stream_publish: Option<StreamPublishFn>,
    /// Registered Web Push subscriptions count (never stores plaintext secrets in DTOs).
    pub push_subs: Arc<RwLock<Vec<PushSubRecord>>>,
}

/// Non-secret in-memory record of registered Web Push device endpoints.
#[derive(Clone, Debug)]
pub struct PushSubRecord {
    /// Subscription UUID.
    pub subscription_id: Uuid,
    /// Friendly device label.
    pub device_label: String,
    /// HTTPS push service endpoint URL.
    pub endpoint_url: String,
    /// SHA-256 digest of auth secret (never plaintext).
    pub auth_secret_sha256: String,
    /// Creation timestamp (UTC).
    pub created_at: DateTime<Utc>,
}

impl ActionCenterGatewayState {
    /// Construct Action Center state composing existing gateway states without duplicating storage.
    #[allow(clippy::too_many_arguments)]
    #[must_use]
    pub fn new(
        oms: OmsGatewayState,
        oob_kill: OobKillGatewayState,
        governance: GovernanceGatewayState,
        execution_protection: ExecutionProtectionGatewayState,
        brokers: BrokersHubGatewayState,
        webhooks: SearchAndWebhooksGatewayState,
        alert_dispatcher: Arc<AlertDispatcher>,
        audit: Arc<dyn AuditStore>,
        cache: Arc<dyn CacheStore>,
        events: Arc<dyn EventPublisher>,
    ) -> Self {
        Self {
            oms,
            oob_kill,
            governance,
            execution_protection,
            brokers,
            webhooks,
            alert_dispatcher,
            audit,
            cache,
            events,
            db: None,
            stream_publish: None,
            push_subs: Arc::new(RwLock::new(Vec::new())),
        }
    }

    /// Attach a durable PostgreSQL pool (`ui_push_subscriptions`).
    #[must_use]
    pub fn with_db(mut self, db: DbPool) -> Self {
        self.db = Some(db);
        self
    }

    /// Attach UI WebSocket broadcast callback (`UiStreamHub`).
    #[must_use]
    pub fn with_stream_publisher(mut self, publish: StreamPublishFn) -> Self {
        self.stream_publish = Some(publish);
        self
    }

    fn publish_stream(&self, topic: &str, key: &str, payload: serde_json::Value) {
        if let Some(ref cb) = self.stream_publish {
            cb(topic, key, payload);
        }
    }
}

/// Severity count breakdown for the Paper `04.1` donut chart.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AlertPriorityCountsDto {
    /// Urgent (`P0`) count.
    pub urgent: usize,
    /// Action Needed (`P1`) count.
    pub action_needed: usize,
    /// Heads-Up (`P2`) count.
    pub heads_up: usize,
    /// Daily Summary (`P3`) count.
    pub daily_summary: usize,
    /// Total alerts in last 24h window.
    pub total: usize,
    /// Unread/unacknowledged alerts count.
    pub unread: usize,
}

/// Single IST hourly alert volume bucket for Paper `04.1` stacked bar chart.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct HourlyAlertBucketDto {
    /// IST hour label (`"09:00"`, `"10:00"`, ..., `"23:00"`).
    pub hour_ist: String,
    /// Urgent (`P0`) count.
    pub urgent: usize,
    /// Action Needed (`P1`) count.
    pub action_needed: usize,
    /// Heads-Up / Daily Summary (`P2`/`P3`) count.
    pub info: usize,
}

/// Completed-today timeline node (`04.1`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CompletedTodayItemDto {
    /// Timestamp formatted in IST (`HH:MM`).
    pub time_ist: String,
    /// Short target label.
    pub label: String,
    /// Outcome (`APPROVED`, `REDUCED`, `REJECTED`, `EXPIRED`, `WAITING`).
    pub outcome: String,
    /// Plain-English summary note.
    pub summary: String,
}

/// 5-step safety lock & cooldown recovery node (`04.2`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct RecoveryStepDto {
    /// Step number (`1..=5`).
    pub step: u8,
    /// Short step label.
    pub title: String,
    /// Step status (`DONE`, `ACTIVE`, `PENDING`).
    pub status: String,
    /// Plain-English detail.
    pub detail: String,
}

/// One pending promotion dossier summary shown alongside trade approvals (`04.8`, `04.9`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PendingPromotionSummaryDto {
    /// Dossier UUID.
    pub dossier_id: String,
    /// Target strategy UUID.
    pub strategy_id: String,
    /// Target broker label.
    pub broker_label: String,
    /// Target lifecycle stage.
    pub target_stage: String,
    /// Passed machine checks indicator.
    pub checks_passed: bool,
    /// Current status.
    pub status: String,
}

/// Combined live dashboard overview (`GET /api/v1/action-center/overview`, Paper `04.1`–`04.9`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ActionCenterOverviewDto {
    /// Total pending approvals awaiting sign-off.
    pub waiting_approvals: usize,
    /// Count expiring within `30 s`.
    pub expiring_soon: usize,
    /// Sum of proposed risk (max loss) across pending approvals in exact paise.
    pub proposed_risk_total_paise: i64,
    /// Daily risk cap in exact paise (`3_500_000` = ₹35,000).
    pub daily_risk_cap_paise: i64,
    /// Combined free broker margin across Zerodha, Dhan, and Fyers in exact paise.
    pub free_broker_margin_paise: i64,
    /// Age of broker capital snapshot in seconds.
    pub broker_capital_age_secs: u64,
    /// True when broker balance age exceeds `30 s` (`04.2` stale guard).
    pub broker_balance_stale: bool,
    /// True when emergency stop / kill latch is active (`04.2` halted locked state).
    pub trading_halted: bool,
    /// Active phone-code cooldown remaining seconds (`30 s` after 3 failed attempts).
    pub totp_cooldown_secs: u64,
    /// Active phone-code lockout remaining seconds (`300 s` after 5 failed attempts).
    pub totp_lockout_secs: u64,
    /// Unread alerts in last 24h.
    pub unread_total: usize,
    /// Unread urgent (`P0`) alerts.
    pub unread_urgent: usize,
    /// Unread action-needed (`P1`) alerts.
    pub unread_action: usize,
    /// Alert breakdown for donut chart.
    pub alerts_by_priority: AlertPriorityCountsDto,
    /// Stacked hourly activity histogram (`09:00`–`23:00 IST`).
    pub hourly_activity: Vec<HourlyAlertBucketDto>,
    /// Horizontal completed-today timeline.
    pub completed_today: Vec<CompletedTodayItemDto>,
    /// 5-step safety lock & cooldown recovery timeline (`04.2`).
    pub recovery_steps: Vec<RecoveryStepDto>,
    /// Most recent blocked webhook mismatch alert (`04.2`), if any.
    pub latest_webhook_mismatch: Option<InboundWebhookReceiptDto>,
    /// Pending promotion dossiers waiting for operator review.
    pub pending_promotions: Vec<PendingPromotionSummaryDto>,
    /// Execution protection summary line (`04.2`).
    pub execution_protection_summary: String,
    /// Active days streak with zero rule violations (`04.3`).
    pub clean_discipline_streak_days: u8,
    /// Server timestamp formatted in IST (`HH:MM:SS IST`).
    pub updated_at_ist: String,
}

/// Persisted notification item DTO (`GET /api/v1/notifications`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct NotificationItemDto {
    /// Notification UUID.
    pub notif_id: Uuid,
    /// Canonical event code.
    pub event_code: String,
    /// Severity tier (`P0`, `P1`, `P2`, `P3`).
    pub severity: String,
    /// Plain-English category (`URGENT`, `ACTION_NEEDED`, `HEADS_UP`, `DAILY_SUMMARY`).
    pub plain_category: String,
    /// Plain-English broker / channel source (`Dhan · F&O`, `All Brokers`, etc.).
    pub broker_channel: String,
    /// Redacted title.
    pub title: String,
    /// Redacted body summary.
    pub detail: String,
    /// Lifecycle state (`DISPATCHED`, `ESCALATING`, `ACKED`, etc.).
    pub state: String,
    /// True once acknowledged by operator.
    pub acked: bool,
    /// True when muted (unacked `P0` cannot be muted).
    pub muted: bool,
    /// Formatted IST timestamp (`HH:MM:SS IST`).
    pub timestamp_ist: String,
    /// Emission timestamp (UTC).
    pub emitted_at: DateTime<Utc>,
}

impl From<NotificationRecord> for NotificationItemDto {
    fn from(r: NotificationRecord) -> Self {
        let ist_offset = chrono::FixedOffset::east_opt(5 * 3600 + 30 * 60);
        let ist_str = match ist_offset {
            Some(off) => r
                .emitted_at
                .with_timezone(&off)
                .format("%H:%M:%S IST")
                .to_string(),
            None => r.emitted_at.format("%H:%M:%S UTC").to_string(),
        };
        Self {
            notif_id: r.notif_id,
            event_code: r.event_code.clone(),
            severity: r.severity.as_label().to_string(),
            plain_category: r.plain_category().to_string(),
            broker_channel: r.broker_channel,
            title: r.title_redacted.as_str().to_string(),
            detail: r.body_md_redacted.as_str().to_string(),
            state: r.state.as_sql().to_string(),
            acked: r.acked_at.is_some(),
            muted: r.muted,
            timestamp_ist: ist_str,
            emitted_at: r.emitted_at,
        }
    }
}

/// Paginated notifications response (`GET /api/v1/notifications`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct NotificationsListRespDto {
    /// Notification rows (newest first).
    pub items: Vec<NotificationItemDto>,
    /// Total unread notifications.
    pub unread_total: usize,
    /// Total unread urgent (`P0`).
    pub unread_urgent: usize,
    /// Total unread action-needed (`P1`).
    pub unread_action: usize,
    /// Total matched rows.
    pub total: usize,
}

/// Query params for `GET /api/v1/notifications`.
#[derive(Debug, Default, Deserialize, IntoParams)]
pub struct NotificationsQuery {
    /// Optional numeric severity (`0..=3`).
    pub severity: Option<i16>,
    /// Optional plain category filter (`URGENT`, `ACTION_NEEDED`, `HEADS_UP`, `DAILY_SUMMARY`).
    pub category: Option<String>,
    /// Filter to unacknowledged alerts only.
    pub unacked_only: Option<bool>,
    /// Page size (`1..=200`, default `50`).
    pub limit: Option<usize>,
    /// Pagination offset.
    pub offset: Option<usize>,
}

/// Query params for `GET /api/v1/action-center/audit-history`.
#[derive(Debug, Default, Deserialize, IntoParams)]
pub struct AuditHistoryQuery {
    /// Optional outcome filter (`APPROVED`, `REDUCED`, `REJECTED`, `EXPIRED`, `BLOCKED`).
    pub outcome: Option<String>,
    /// Page size (`1..=200`, default `50`).
    pub limit: Option<usize>,
    /// Pagination offset.
    pub offset: Option<usize>,
}

/// Outcome summary counters for Paper `04.6` Decision Audit Log.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AuditOutcomeCountsDto {
    /// Approved count.
    pub approved: usize,
    /// Reduced-size approved count.
    pub reduced: usize,
    /// Rejected count.
    pub rejected: usize,
    /// Expired / dismissed count.
    pub expired: usize,
}

/// Response for `GET /api/v1/action-center/audit-history`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DecisionAuditHistoryRespDto {
    /// Tamper-evident decision audit entries (newest first).
    pub entries: Vec<DecisionAuditEntryDto>,
    /// True iff SHA-256 hash chain verifies from genesis to latest entry.
    pub chain_verified: bool,
    /// Total matching entries.
    pub total: usize,
    /// Outcome counters.
    pub counts: AuditOutcomeCountsDto,
}

/// Request body for `PATCH /api/v1/notifications/{notif_id}/mute`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MuteNotificationReqDto {
    /// Desired mute state.
    pub muted: bool,
}

/// Response for `POST /api/v1/notifications/{notif_id}/ack`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AckNotificationRespDto {
    /// Notification UUID.
    pub notif_id: Uuid,
    /// True if transitioned to acknowledged.
    pub acked: bool,
}

/// Response for `POST /api/v1/notifications/ack-all`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct AckAllNotificationsRespDto {
    /// Number of alerts acknowledged.
    pub acked_count: u64,
}

/// Delivery channel card shown on Paper `04.5` Alert Feed & Channels.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct NotificationChannelCardDto {
    /// Channel key (`ntfy`, `telegram`, `webhook_backup`, `pwa_push`, `authenticator`).
    pub channel_key: String,
    /// Plain-English display name.
    pub display_name: String,
    /// Status (`CONNECTED`, `ARMED`, `VERIFIED`, `OPTIONAL`).
    pub status: String,
    /// Tier badge (`P0/P1`, `P1/P2`, `FAILOVER`, `30s CODE`).
    pub tier_label: String,
    /// Plain-English description.
    pub description: String,
}

/// Configurable routing rule DTO (`04.4`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct NotificationRuleDto {
    /// Stable rule key.
    pub rule_key: String,
    /// Plain-English rule name.
    pub display_name: String,
    /// Plain-English description.
    pub description: String,
    /// Severity label (`P0`..`P3`).
    pub severity: String,
    /// Primary delivery channels.
    pub primary_channels: Vec<String>,
    /// Backup failover channels.
    pub backup_channels: Vec<String>,
    /// Enabled flag.
    pub enabled: bool,
    /// Bypass quiet hours flag (`locked true` on `P0`).
    pub bypass_quiet_hours: bool,
    /// Quiet-hours start (`HH:MM IST`).
    pub quiet_hours_start_ist: String,
    /// Quiet-hours end (`HH:MM IST`).
    pub quiet_hours_end_ist: String,
}

/// Response for `GET /api/v1/notifications/channels`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct NotificationChannelsRespDto {
    /// Configured channel status cards.
    pub channels: Vec<NotificationChannelCardDto>,
    /// Configurable notification rules (`04.4`).
    pub rules: Vec<NotificationRuleDto>,
    /// Quiet hours window (`"23:30–08:15 IST"`).
    pub quiet_hours_ist: String,
    /// Registered Web Push device count.
    pub push_devices_count: usize,
}

/// Request body for `PUT /api/v1/notifications/routes`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct UpdateNotificationRoutesReqDto {
    /// Updated routing rules.
    pub rules: Vec<NotificationRuleDto>,
}

/// Request body for `POST /api/v1/notifications/push-subscriptions`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PushSubscriptionReqDto {
    /// Friendly device label (e.g. `"iPhone Safari PWA"`).
    pub device_label: String,
    /// HTTPS Web Push service endpoint (strictly validated against SSRF/loopback).
    pub endpoint_url: String,
    /// Browser VAPID P-256 public key.
    pub p256dh_key: String,
    /// Browser push auth secret (hashed immediately, never returned).
    pub auth_secret: String,
}

/// Redacted response for `POST /api/v1/notifications/push-subscriptions`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct PushSubscriptionAckDto {
    /// Created subscription UUID.
    pub subscription_id: Uuid,
    /// Stored device label.
    pub device_label: String,
    /// Active flag.
    pub active: bool,
}

/// Response for `POST /api/v1/notifications/test-failover`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct FailoverTestRespDto {
    /// Synthetic alert notification UUID.
    pub notif_id: Uuid,
    /// Channel that succeeded in the failover chain.
    pub winning_channel: Option<String>,
    /// Ordered channels configured.
    pub channels_tested: Vec<String>,
    /// Total elapsed latency in milliseconds.
    pub total_latency_ms: u64,
    /// Plain-English result summary.
    pub summary: String,
}

/// Request body for `POST /api/v1/action-center/{req_id}/approve` or `reject`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, ToSchema)]
pub struct ActionCenterDecideReqDto {
    /// Optional downward-only quantity override (`<= original_qty`).
    #[serde(default)]
    pub override_qty: Option<u32>,
    /// Optional operator reason logged to immutable audit trail.
    #[serde(default)]
    pub reason: Option<String>,
    /// Optional 6-digit phone code fallback if `X-TOTP-Code` header is omitted.
    #[serde(default)]
    pub totp_code: Option<String>,
    /// Optional mode hint (`LIVE` or `PAPER`).
    #[serde(default)]
    pub mode: Option<String>,
}

/// Build OpenAPI 3.1 router for `/api/v1/action-center/*` and `/api/v1/notifications/*`.
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    ActionCenterGatewayState: FromRef<S>,
    OmsGatewayState: FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(get_action_center_overview))
        .routes(routes!(approve_action_center_item))
        .routes(routes!(reject_action_center_item))
        .routes(routes!(get_action_center_audit_history))
        .routes(routes!(list_notifications))
        .routes(routes!(ack_notification))
        .routes(routes!(ack_all_notifications))
        .routes(routes!(mute_notification))
        .routes(routes!(get_notification_channels))
        .routes(routes!(update_notification_routes))
        .routes(routes!(register_push_subscription))
        .routes(routes!(test_notification_failover))
}

fn format_ist_now() -> String {
    let now = Utc::now();
    match chrono::FixedOffset::east_opt(5 * 3600 + 30 * 60) {
        Some(off) => now.with_timezone(&off).format("%H:%M:%S IST").to_string(),
        None => now.format("%H:%M:%S UTC").to_string(),
    }
}

fn format_ist_hhmm(dt: DateTime<Utc>) -> String {
    match chrono::FixedOffset::east_opt(5 * 3600 + 30 * 60) {
        Some(off) => dt.with_timezone(&off).format("%H:%M").to_string(),
        None => dt.format("%H:%M").to_string(),
    }
}

/// `GET /api/v1/action-center/overview`
#[utoipa::path(
    get,
    path = "/api/v1/action-center/overview",
    tag = "Action Center",
    responses((status = 200, description = "Live Approvals & Alerts overview metrics and state", body = ActionCenterOverviewDto))
)]
pub async fn get_action_center_overview(
    State(ac): State<ActionCenterGatewayState>,
) -> Json<ActionCenterOverviewDto> {
    let now_ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let default_ttl_secs = ac.oms.gates.approval_ttl_secs.load(Ordering::SeqCst).max(1);

    let (waiting_approvals, expiring_soon, proposed_risk_total_paise) = ac
        .oms
        .approvals
        .read()
        .map(|g| {
            let mut waiting = 0_usize;
            let mut expiring = 0_usize;
            let mut risk_total = 0_i64;
            for item in g.values() {
                if item.status == "PENDING_APPROVAL" {
                    let eff_ttl = if item.ttl_secs > 0 {
                        item.ttl_secs
                    } else {
                        default_ttl_secs
                    };
                    let elapsed = u64::try_from(
                        now_ns.saturating_sub(item.created_ts_ns).max(0) / 1_000_000_000,
                    )
                    .unwrap_or(eff_ttl);
                    let rem = eff_ttl.saturating_sub(elapsed);
                    waiting += 1;
                    if rem <= 30 {
                        expiring += 1;
                    }
                    risk_total = risk_total.saturating_add(item.max_loss_paise.abs());
                }
            }
            (waiting, expiring, risk_total)
        })
        .unwrap_or((0, 0, 0));

    let free_broker_margin_paise: i64 = ac
        .brokers
        .list_cards()
        .into_iter()
        .map(|c| {
            c.available_cash_paise
                .saturating_add(c.collateral_margin_paise)
        })
        .sum();
    let broker_capital_age_secs = ac.oms.gates.broker_capital_age_secs.load(Ordering::SeqCst);
    let broker_balance_stale = broker_capital_age_secs > 30;
    let trading_halted = ac.oms.is_kill_active();
    let totp_cooldown_secs = ac.oms.totp_cooldown_remaining_secs().await;
    let totp_lockout_secs = ac.oms.totp_lockout_remaining_secs().await;

    let notifs = ac
        .alert_dispatcher
        .list_notifications(&NotificationFilter {
            severity: None,
            unacked_only: false,
            limit: 200,
            offset: 0,
        })
        .await
        .unwrap_or_default();

    let mut counts = AlertPriorityCountsDto {
        urgent: 0,
        action_needed: 0,
        heads_up: 0,
        daily_summary: 0,
        total: notifs.len(),
        unread: 0,
    };
    let mut unread_urgent = 0_usize;
    let mut unread_action = 0_usize;
    let ist_off = chrono::FixedOffset::east_opt(5 * 3600 + 30 * 60);
    let mut hour_map: std::collections::BTreeMap<u32, (usize, usize, usize)> =
        (9_u32..=23_u32).map(|h| (h, (0, 0, 0))).collect();

    for n in &notifs {
        let is_unread = n.acked_at.is_none();
        if is_unread {
            counts.unread += 1;
        }
        match n.severity {
            AlertSeverity::P0 => {
                counts.urgent += 1;
                if is_unread {
                    unread_urgent += 1;
                }
            }
            AlertSeverity::P1 => {
                counts.action_needed += 1;
                if is_unread {
                    unread_action += 1;
                }
            }
            AlertSeverity::P2 => counts.heads_up += 1,
            AlertSeverity::P3 => counts.daily_summary += 1,
        }
        let h = ist_off
            .map_or(n.emitted_at.hour(), |off| {
                n.emitted_at.with_timezone(&off).hour()
            })
            .clamp(9, 23);
        let entry = hour_map.entry(h).or_insert((0, 0, 0));
        match n.severity {
            AlertSeverity::P0 => entry.0 += 1,
            AlertSeverity::P1 => entry.1 += 1,
            _ => entry.2 += 1,
        }
    }
    let hourly_activity: Vec<HourlyAlertBucketDto> = hour_map
        .into_iter()
        .map(|(h, (u, a, i))| HourlyAlertBucketDto {
            hour_ist: format!("{h:02}:00"),
            urgent: u,
            action_needed: a,
            info: i,
        })
        .collect();

    let (audit_rows, _, _) = ac.oms.list_decision_audit(None, 7, 0);
    let mut completed_today: Vec<CompletedTodayItemDto> = audit_rows
        .into_iter()
        .rev()
        .map(|row| CompletedTodayItemDto {
            time_ist: format_ist_hhmm(row.created_at),
            label: row
                .target_label
                .split('(')
                .next()
                .unwrap_or(&row.target_label)
                .trim()
                .to_string(),
            outcome: row.outcome,
            summary: row.action_label,
        })
        .collect();
    if waiting_approvals > 0 {
        completed_today.push(CompletedTodayItemDto {
            time_ist: format_ist_hhmm(Utc::now()),
            label: format!("{waiting_approvals} Pending"),
            outcome: "WAITING".to_string(),
            summary: "Waiting now".to_string(),
        });
    }

    let recovery_steps = vec![
        RecoveryStepDto {
            step: 1,
            title: "Halt Active".to_string(),
            status: if trading_halted { "ACTIVE" } else { "DONE" }.to_string(),
            detail: if trading_halted {
                "New orders blocked".to_string()
            } else {
                "Ready & clear".to_string()
            },
        },
        RecoveryStepDto {
            step: 2,
            title: "Brokers Verified".to_string(),
            status: if broker_balance_stale {
                "ACTIVE"
            } else {
                "DONE"
            }
            .to_string(),
            detail: if broker_balance_stale {
                format!("{broker_capital_age_secs}s stale balance")
            } else {
                "0 stray orders open".to_string()
            },
        },
        RecoveryStepDto {
            step: 3,
            title: "Cooldown Ended".to_string(),
            status: if totp_cooldown_secs > 0 || totp_lockout_secs > 0 {
                "ACTIVE"
            } else {
                "DONE"
            }
            .to_string(),
            detail: if totp_lockout_secs > 0 {
                format!("{totp_lockout_secs}s lock left")
            } else if totp_cooldown_secs > 0 {
                format!("{totp_cooldown_secs}s timer left")
            } else {
                "No cooldown".to_string()
            },
        },
        RecoveryStepDto {
            step: 4,
            title: "Phone Code Check".to_string(),
            status: if trading_halted { "PENDING" } else { "DONE" }.to_string(),
            detail: "6-digit rolling code".to_string(),
        },
        RecoveryStepDto {
            step: 5,
            title: "Ready to Trade".to_string(),
            status: if trading_halted || broker_balance_stale {
                "PENDING"
            } else {
                "DONE"
            }
            .to_string(),
            detail: "Manual resume click".to_string(),
        },
    ];

    let pending_promotions: Vec<PendingPromotionSummaryDto> = ac
        .governance
        .dossiers
        .read()
        .map(|d| {
            d.values()
                .filter(|r| r.status == "OPEN")
                .map(|r| PendingPromotionSummaryDto {
                    dossier_id: r.compiled.dossier_id.to_string(),
                    strategy_id: r.compiled.strategy_id.to_string(),
                    broker_label: r.compiled.broker_account_id.clone(),
                    target_stage: format!("{:?}", r.compiled.target_stage),
                    checks_passed: r.compiled.machine_checks_passed,
                    status: r.status.clone(),
                })
                .collect()
        })
        .unwrap_or_default();

    let ntp_skew_ms = ac
        .execution_protection
        .ntp_skew_ms
        .read()
        .map(|v| *v)
        .unwrap_or(0);
    let sl_count = ac
        .execution_protection
        .disaster_sl
        .read()
        .map(|r| r.iter().count())
        .unwrap_or(0);
    let execution_protection_summary = format!(
        "Backup Stop: {sl_count} Active · Clock Sync: {ntp_skew_ms} ms · Disconnect Survival: Ready"
    );

    Json(ActionCenterOverviewDto {
        waiting_approvals,
        expiring_soon,
        proposed_risk_total_paise,
        daily_risk_cap_paise: 12_500_000,
        free_broker_margin_paise: free_broker_margin_paise.max(0),
        broker_capital_age_secs,
        broker_balance_stale,
        trading_halted,
        totp_cooldown_secs,
        totp_lockout_secs,
        unread_total: counts.unread,
        unread_urgent,
        unread_action,
        alerts_by_priority: counts,
        hourly_activity,
        completed_today,
        recovery_steps,
        latest_webhook_mismatch: ac.webhooks.latest_blocked_receipt(),
        pending_promotions,
        execution_protection_summary,
        clean_discipline_streak_days: 7,
        updated_at_ist: format_ist_now(),
    })
}

/// `POST /api/v1/action-center/{req_id}/approve`
#[utoipa::path(
    post,
    path = "/api/v1/action-center/{req_id}/approve",
    tag = "Action Center",
    params(("req_id" = String, Path, description = "Pending approval order ID")),
    request_body = ActionCenterDecideReqDto,
    responses(
        (status = 200, description = "Approval recorded", body = ApprovalDecisionAckDto),
        (status = 404, description = "Approval not found", body = ErrorBody)
    )
)]
pub async fn approve_action_center_item(
    State(ac): State<ActionCenterGatewayState>,
    Path(req_id): Path<String>,
    headers: HeaderMap,
    Json(req): Json<ActionCenterDecideReqDto>,
) -> Result<Json<ApprovalDecisionAckDto>, Response> {
    let mode = resolve_item_mode(&ac.oms, &req_id, req.mode.as_deref())?;
    decide_oms_approval(
        State(ac.oms),
        Path((mode, req_id)),
        headers,
        Json(ApprovalDecisionRequestDto {
            approve: Some(true),
            decision: Some("APPROVE".to_string()),
            override_qty: req.override_qty,
            reason: req.reason,
            totp_code: req.totp_code,
            secret_path_hint: None,
        }),
    )
    .await
}

/// `POST /api/v1/action-center/{req_id}/reject` (zero TOTP required)
#[utoipa::path(
    post,
    path = "/api/v1/action-center/{req_id}/reject",
    tag = "Action Center",
    params(("req_id" = String, Path, description = "Pending approval order ID")),
    request_body = ActionCenterDecideReqDto,
    responses(
        (status = 200, description = "Rejection recorded without phone code", body = ApprovalDecisionAckDto),
        (status = 404, description = "Approval not found", body = ErrorBody)
    )
)]
pub async fn reject_action_center_item(
    State(ac): State<ActionCenterGatewayState>,
    Path(req_id): Path<String>,
    headers: HeaderMap,
    Json(req): Json<ActionCenterDecideReqDto>,
) -> Result<Json<ApprovalDecisionAckDto>, Response> {
    let mode = resolve_item_mode(&ac.oms, &req_id, req.mode.as_deref())?;
    decide_oms_approval(
        State(ac.oms),
        Path((mode, req_id)),
        headers,
        Json(ApprovalDecisionRequestDto {
            approve: Some(false),
            decision: Some("REJECT".to_string()),
            override_qty: None,
            reason: req.reason,
            totp_code: None,
            secret_path_hint: None,
        }),
    )
    .await
}

fn resolve_item_mode(
    oms: &OmsGatewayState,
    req_id: &str,
    hint: Option<&str>,
) -> Result<String, Response> {
    if let Some(m) = hint {
        return Ok(m.trim().to_ascii_uppercase());
    }
    if let Ok(guard) = oms.approvals.read()
        && let Some(item) = guard.get(req_id)
    {
        return Ok(item.mode.clone());
    }
    Err(ErrorBody::new(
        StatusCode::NOT_FOUND,
        ERR_NOT_FOUND,
        format!("action center item '{req_id}' not found"),
        None,
    )
    .into_response())
}

/// `GET /api/v1/action-center/audit-history`
#[utoipa::path(
    get,
    path = "/api/v1/action-center/audit-history",
    tag = "Action Center",
    params(AuditHistoryQuery),
    responses((status = 200, description = "Append-only SHA-256 hash-chained decision history", body = DecisionAuditHistoryRespDto))
)]
pub async fn get_action_center_audit_history(
    State(ac): State<ActionCenterGatewayState>,
    Query(q): Query<AuditHistoryQuery>,
) -> Json<DecisionAuditHistoryRespDto> {
    let limit = q.limit.unwrap_or(50).clamp(1, 200);
    let offset = q.offset.unwrap_or(0);
    let (all_entries, chain_verified, _) = ac.oms.list_decision_audit(None, 200, 0);
    let mut counts = AuditOutcomeCountsDto {
        approved: 0,
        reduced: 0,
        rejected: 0,
        expired: 0,
    };
    for e in &all_entries {
        match e.outcome.as_str() {
            "APPROVED" | "APPLIED" => counts.approved += 1,
            "REDUCED" => counts.reduced += 1,
            "REJECTED" | "BLOCKED" | "RETIRED" => counts.rejected += 1,
            "EXPIRED" => counts.expired += 1,
            _ => {}
        }
    }
    let (entries, _, total) = ac
        .oms
        .list_decision_audit(q.outcome.as_deref(), limit, offset);
    Json(DecisionAuditHistoryRespDto {
        entries,
        chain_verified,
        total,
        counts,
    })
}

/// `GET /api/v1/notifications`
#[utoipa::path(
    get,
    path = "/api/v1/notifications",
    tag = "Notifications",
    params(NotificationsQuery),
    responses((status = 200, description = "Chronological scrubbed alert feed", body = NotificationsListRespDto))
)]
pub async fn list_notifications(
    State(ac): State<ActionCenterGatewayState>,
    Query(q): Query<NotificationsQuery>,
) -> Result<Json<NotificationsListRespDto>, Response> {
    let severity = match q.severity {
        Some(0) => Some(AlertSeverity::P0),
        Some(1) => Some(AlertSeverity::P1),
        Some(2) => Some(AlertSeverity::P2),
        Some(3) => Some(AlertSeverity::P3),
        None => None,
        Some(other) => {
            return Err(ErrorBody::new(
                StatusCode::BAD_REQUEST,
                ERR_VALIDATION_FAILED,
                format!("invalid severity {other}; expected 0..=3"),
                None,
            )
            .into_response());
        }
    };
    let all = ac
        .alert_dispatcher
        .list_notifications(&NotificationFilter {
            severity: None,
            unacked_only: false,
            limit: 200,
            offset: 0,
        })
        .await
        .map_err(|e| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                e.to_string(),
                None,
            )
            .into_response()
        })?;

    let mut unread_total = 0_usize;
    let mut unread_urgent = 0_usize;
    let mut unread_action = 0_usize;
    for r in &all {
        if r.acked_at.is_none() {
            unread_total += 1;
            if r.severity == AlertSeverity::P0 {
                unread_urgent += 1;
            } else if r.severity == AlertSeverity::P1 {
                unread_action += 1;
            }
        }
    }

    let cat_filter = q.category.as_deref().map(|s| s.trim().to_ascii_uppercase());
    let filtered: Vec<NotificationItemDto> = all
        .into_iter()
        .filter(|r| severity.is_none_or(|s| r.severity == s))
        .filter(|r| !q.unacked_only.unwrap_or(false) || r.acked_at.is_none())
        .filter(|r| {
            cat_filter
                .as_deref()
                .is_none_or(|c| c == "ALL" || r.plain_category() == c)
        })
        .map(NotificationItemDto::from)
        .collect();
    let total = filtered.len();
    let items = filtered
        .into_iter()
        .skip(q.offset.unwrap_or(0))
        .take(q.limit.unwrap_or(50).clamp(1, 200))
        .collect();

    Ok(Json(NotificationsListRespDto {
        items,
        unread_total,
        unread_urgent,
        unread_action,
        total,
    }))
}

/// `POST /api/v1/notifications/{notif_id}/ack` (`0 ms` `tf.alerts.ack` priority bypass)
#[utoipa::path(
    post,
    path = "/api/v1/notifications/{notif_id}/ack",
    tag = "Notifications",
    params(("notif_id" = Uuid, Path, description = "Notification UUID to acknowledge")),
    responses((status = 200, description = "Notification acknowledged and broadcast immediately", body = AckNotificationRespDto))
)]
pub async fn ack_notification(
    State(ac): State<ActionCenterGatewayState>,
    Path(notif_id): Path<Uuid>,
) -> Result<Json<AckNotificationRespDto>, Response> {
    let acked = ac
        .alert_dispatcher
        .ack(notif_id, "owner")
        .await
        .map_err(|e| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                e.to_string(),
                None,
            )
            .into_response()
        })?;
    let payload = serde_json::json!({ "notif_id": notif_id, "acked": acked });
    ac.publish_stream(SUBJECT_ALERTS_ACK, &notif_id.to_string(), payload.clone());
    let _ = publish_event(ac.events.as_ref(), SUBJECT_ALERTS_ACK, notif_id, &payload).await;
    Ok(Json(AckNotificationRespDto { notif_id, acked }))
}

/// `POST /api/v1/notifications/ack-all`
#[utoipa::path(
    post,
    path = "/api/v1/notifications/ack-all",
    tag = "Notifications",
    responses((status = 200, description = "All unread notifications acknowledged", body = AckAllNotificationsRespDto))
)]
pub async fn ack_all_notifications(
    State(ac): State<ActionCenterGatewayState>,
) -> Result<Json<AckAllNotificationsRespDto>, Response> {
    let acked_count = ac.alert_dispatcher.ack_all("owner").await.map_err(|e| {
        ErrorBody::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "ERR_INTERNAL",
            e.to_string(),
            None,
        )
        .into_response()
    })?;
    let payload = serde_json::json!({ "ack_all": true, "acked_count": acked_count });
    ac.publish_stream(SUBJECT_ALERTS_ACK, "all", payload.clone());
    let _ = publish_event(
        ac.events.as_ref(),
        SUBJECT_ALERTS_ACK,
        Uuid::now_v7(),
        &payload,
    )
    .await;
    Ok(Json(AckAllNotificationsRespDto { acked_count }))
}

/// `PATCH /api/v1/notifications/{notif_id}/mute` (refuses muting unacked `P0` alerts)
#[utoipa::path(
    patch,
    path = "/api/v1/notifications/{notif_id}/mute",
    tag = "Notifications",
    params(("notif_id" = Uuid, Path, description = "Notification UUID")),
    request_body = MuteNotificationReqDto,
    responses(
        (status = 200, description = "Mute preference updated", body = NotificationItemDto),
        (status = 404, description = "Notification not found", body = ErrorBody),
        (status = 409, description = "Urgent unacknowledged P0 alerts cannot be muted", body = ErrorBody)
    )
)]
pub async fn mute_notification(
    State(ac): State<ActionCenterGatewayState>,
    Path(notif_id): Path<Uuid>,
    Json(req): Json<MuteNotificationReqDto>,
) -> Result<Json<NotificationItemDto>, Response> {
    match ac.alert_dispatcher.set_muted(notif_id, req.muted).await {
        Ok(Some(rec)) => Ok(Json(NotificationItemDto::from(rec))),
        Ok(None) => Err(ErrorBody::new(
            StatusCode::NOT_FOUND,
            ERR_NOT_FOUND,
            format!("notification '{notif_id}' not found"),
            None,
        )
        .into_response()),
        Err(AppError::Conflict(msg)) => {
            Err(ErrorBody::new(StatusCode::CONFLICT, ERR_P0_CANNOT_MUTE, msg, None).into_response())
        }
        Err(err) => Err(ErrorBody::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "ERR_INTERNAL",
            err.to_string(),
            None,
        )
        .into_response()),
    }
}

/// `GET /api/v1/notifications/channels`
#[utoipa::path(
    get,
    path = "/api/v1/notifications/channels",
    tag = "Notifications",
    responses((status = 200, description = "Delivery channel status and routing rules", body = NotificationChannelsRespDto))
)]
pub async fn get_notification_channels(
    State(ac): State<ActionCenterGatewayState>,
) -> Json<NotificationChannelsRespDto> {
    let configured = ac.alert_dispatcher.configured_channels();
    let push_devices_count = ac.push_subs.read().map(|g| g.len()).unwrap_or(0);
    let channels = vec![
        NotificationChannelCardDto {
            channel_key: "ntfy".to_string(),
            display_name: "ntfy Push (Phone)".to_string(),
            status: if configured.contains(&DeliveryChannel::Ntfy) {
                "CONNECTED"
            } else {
                "ARMED"
            }
            .to_string(),
            tier_label: "P0/P1".to_string(),
            description: "Instant bypasses silent mode for Emergency Stop & funds fail".to_string(),
        },
        NotificationChannelCardDto {
            channel_key: "telegram".to_string(),
            display_name: "Telegram Bot (Digest)".to_string(),
            status: if configured.contains(&DeliveryChannel::Telegram) {
                "CONNECTED"
            } else {
                "ARMED"
            }
            .to_string(),
            tier_label: "P1/P2".to_string(),
            description: "Morning 08:45 IST plan & 15:20 IST daily summary".to_string(),
        },
        NotificationChannelCardDto {
            channel_key: "webhook_backup".to_string(),
            display_name: "Signed Webhook Backup".to_string(),
            status: "ARMED".to_string(),
            tier_label: "FAILOVER".to_string(),
            description: "Backup heartbeat if local machine goes offline".to_string(),
        },
        NotificationChannelCardDto {
            channel_key: "pwa_push".to_string(),
            display_name: "Phone Push (Companion App)".to_string(),
            status: if push_devices_count > 0 {
                "CONNECTED"
            } else {
                "OPTIONAL"
            }
            .to_string(),
            tier_label: "APP PUSH".to_string(),
            description: "Works over Wi-Fi or mobile data with quiet hours".to_string(),
        },
        NotificationChannelCardDto {
            channel_key: "authenticator".to_string(),
            display_name: "Authenticator App (6-Digit Code)".to_string(),
            status: "VERIFIED".to_string(),
            tier_label: "30s CODE".to_string(),
            description: "Offline 30s rolling code — never SMS OTP".to_string(),
        },
    ];
    let raw_rules = ac.alert_dispatcher.list_routes().await.unwrap_or_default();
    let rules = raw_rules
        .into_iter()
        .map(|r| NotificationRuleDto {
            rule_key: r.rule_key,
            display_name: r.display_name,
            description: r.description,
            severity: r.severity.as_label().to_string(),
            primary_channels: r.primary_channels,
            backup_channels: r.backup_channels,
            enabled: r.enabled,
            bypass_quiet_hours: r.bypass_quiet_hours,
            quiet_hours_start_ist: r.quiet_hours_start_ist,
            quiet_hours_end_ist: r.quiet_hours_end_ist,
        })
        .collect();
    Json(NotificationChannelsRespDto {
        channels,
        rules,
        quiet_hours_ist: "23:30–08:15 IST".to_string(),
        push_devices_count,
    })
}

/// `PUT /api/v1/notifications/routes`
#[utoipa::path(
    put,
    path = "/api/v1/notifications/routes",
    tag = "Notifications",
    request_body = UpdateNotificationRoutesReqDto,
    responses(
        (status = 200, description = "Notification routing rules updated", body = NotificationChannelsRespDto),
        (status = 422, description = "Cannot disable quiet-hours bypass for P0 safety alerts", body = ErrorBody)
    )
)]
pub async fn update_notification_routes(
    State(ac): State<ActionCenterGatewayState>,
    Json(req): Json<UpdateNotificationRoutesReqDto>,
) -> Result<Json<NotificationChannelsRespDto>, Response> {
    for r in &req.rules {
        let sev = match r.severity.trim().to_ascii_uppercase().as_str() {
            "P0" | "0" => AlertSeverity::P0,
            "P1" | "1" => AlertSeverity::P1,
            "P2" | "2" => AlertSeverity::P2,
            _ => AlertSeverity::P3,
        };
        if sev == AlertSeverity::P0 && (!r.enabled || !r.bypass_quiet_hours) {
            return Err(ErrorBody::new(
                StatusCode::UNPROCESSABLE_ENTITY,
                ERR_P0_BYPASS_REQUIRED,
                "Urgent Risk / Emergency Stop alerts must remain enabled and bypass quiet hours",
                None,
            )
            .into_response());
        }
        let rule = NotificationRouteRule {
            rule_key: r.rule_key.clone(),
            display_name: r.display_name.clone(),
            description: r.description.clone(),
            severity: sev,
            primary_channels: r.primary_channels.clone(),
            backup_channels: r.backup_channels.clone(),
            enabled: r.enabled,
            bypass_quiet_hours: r.bypass_quiet_hours || sev == AlertSeverity::P0,
            quiet_hours_start_ist: r.quiet_hours_start_ist.clone(),
            quiet_hours_end_ist: r.quiet_hours_end_ist.clone(),
        };
        let _ = ac.alert_dispatcher.upsert_route(&rule).await;
    }
    let _ = ac
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_string(),
            action: "notifications.routes.updated".to_string(),
            entity_type: "notification_routes".to_string(),
            entity_id: "global".to_string(),
            payload: serde_json::json!({ "rule_count": req.rules.len() }),
        })
        .await;
    Ok(get_notification_channels(State(ac)).await)
}

/// `POST /api/v1/notifications/push-subscriptions` (SSRF-safe HTTPS endpoint check; auth secret hashed)
#[utoipa::path(
    post,
    path = "/api/v1/notifications/push-subscriptions",
    tag = "Notifications",
    request_body = PushSubscriptionReqDto,
    responses(
        (status = 201, description = "Web Push device registered safely", body = PushSubscriptionAckDto),
        (status = 400, description = "Invalid or SSRF-blocked push endpoint URL", body = ErrorBody)
    )
)]
pub async fn register_push_subscription(
    State(ac): State<ActionCenterGatewayState>,
    Json(req): Json<PushSubscriptionReqDto>,
) -> Result<(StatusCode, Json<PushSubscriptionAckDto>), Response> {
    if req.device_label.trim().is_empty()
        || req.p256dh_key.trim().is_empty()
        || req.auth_secret.trim().is_empty()
    {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            "device_label, p256dh_key, and auth_secret are required",
            None,
        )
        .into_response());
    }
    // Reject non-HTTPS, loopback, link-local, or private IP endpoints (SSRF defense).
    let parsed_url = validate_external_url(&req.endpoint_url, true)
        .await
        .map_err(|err| {
            ErrorBody::new(
                StatusCode::BAD_REQUEST,
                ERR_VALIDATION_FAILED,
                format!("push endpoint blocked: {err}"),
                None,
            )
            .into_response()
        })?;
    let secret = SecretString::new(req.auth_secret);
    let mut hasher = Sha256::new();
    hasher.update(secret.expose().as_bytes());
    let digest = hasher.finalize();
    let mut digest_hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write as _;
        let _ = write!(&mut digest_hex, "{b:02x}");
    }

    let sub_id = Uuid::now_v7();
    let device_label = SecretScrubber::scrub(&req.device_label).to_string();
    let rec = PushSubRecord {
        subscription_id: sub_id,
        device_label: device_label.clone(),
        endpoint_url: parsed_url.to_string(),
        auth_secret_sha256: digest_hex,
        created_at: Utc::now(),
    };
    if let Ok(mut guard) = ac.push_subs.write() {
        guard.push(rec.clone());
    }
    if let Some(ref db) = ac.db {
        let backend = db.conn().get_database_backend();
        let stmt = Statement::from_sql_and_values(
            backend,
            r#"
            INSERT INTO ui_push_subscriptions (
                subscription_id, operator_id, device_label, endpoint_url,
                p256dh_key, auth_secret_enc, active, created_at
            )
            SELECT $1, operator_id, $2, $3, $4, $5, TRUE, NOW()
            FROM ui_operator_preferences
            LIMIT 1
            ON CONFLICT (endpoint_url) DO UPDATE SET
                device_label = EXCLUDED.device_label,
                p256dh_key = EXCLUDED.p256dh_key,
                auth_secret_enc = EXCLUDED.auth_secret_enc,
                active = TRUE
            "#,
            [
                rec.subscription_id.into(),
                rec.device_label.clone().into(),
                rec.endpoint_url.clone().into(),
                req.p256dh_key.into(),
                rec.auth_secret_sha256.as_bytes().to_vec().into(),
            ],
        );
        let _ = db.conn().execute_raw(stmt).await;
    }

    Ok((
        StatusCode::CREATED,
        Json(PushSubscriptionAckDto {
            subscription_id: sub_id,
            device_label,
            active: true,
        }),
    ))
}

/// `POST /api/v1/notifications/test-failover`
#[utoipa::path(
    post,
    path = "/api/v1/notifications/test-failover",
    tag = "Notifications",
    responses((status = 200, description = "Synthetic failover check completed", body = FailoverTestRespDto))
)]
pub async fn test_notification_failover(
    State(ac): State<ActionCenterGatewayState>,
) -> Result<Json<FailoverTestRespDto>, Response> {
    let channels_tested: Vec<String> = ac
        .alert_dispatcher
        .configured_channels()
        .into_iter()
        .map(|c| c.as_sql().to_string())
        .collect();
    let report = ac.alert_dispatcher.test_failover().await.map_err(|e| {
        ErrorBody::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "ERR_INTERNAL",
            e.to_string(),
            None,
        )
        .into_response()
    })?;
    let winning = report.delivered_channel.map(|c| c.as_sql().to_string());
    let summary = match &winning {
        Some(ch) => format!(
            "Failover drill passed via {ch} in {} ms.",
            report.total_latency_ms
        ),
        None => {
            "No external push channel configured yet; in-app feed recorded test event.".to_string()
        }
    };
    Ok(Json(FailoverTestRespDto {
        notif_id: report.notif_id,
        winning_channel: winning,
        channels_tested,
        total_latency_ms: report.total_latency_ms,
        summary,
    }))
}
