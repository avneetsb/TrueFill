//! Alerting `< 2 s` `P0` in-memory direct-fire failover cascade (`Telegram -> PWA -> ntfy -> Email`),
//! `120 s` unacked repeat escalation bypassing quiet hours, `P1/P2` burst coalescing, and `P3`
//! quiet-hours digest buffering (`m0010`).

use crate::channels::ChannelAdapter;
use crate::scrubber::{RedactedText, SecretScrubber};
use app_core::{AppError, AppResult};
use app_pools::DbPool;
use async_trait::async_trait;
use chrono::{DateTime, Duration as ChronoDuration, Utc};
use sea_orm::{ConnectionTrait, Statement};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use thiserror::Error;
use tokio::sync::RwLock;
use uuid::Uuid;

/// Primary channel timeout (`alert.channel.primary_timeout_ms = 3000`).
pub const PRIMARY_CHANNEL_TIMEOUT_MS: u64 = 3_000;

/// Backup channel timeout (`alert.channel.backup_timeout_ms = 5000`).
pub const BACKUP_CHANNEL_TIMEOUT_MS: u64 = 5_000;

/// Unacknowledged `P0` repeat escalation cadence (`120 s`).
pub const P0_ESCALATION_REPEAT_SECS: i64 = 120;

/// Maximum `P0` escalation repeat alerts before marking `FAILED_EXHAUSTED`.
pub const P0_MAX_ESCALATION_REPEATS: i16 = 10;

/// Default `P1` coalescing window (`3 s`).
pub const P1_COALESCE_WINDOW_SECS: i64 = 3;

/// Default `P2` coalescing window (`8 s`).
pub const P2_COALESCE_WINDOW_SECS: i64 = 8;

/// 4-tier operational alert severity (`m0010` `notifications.severity`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[repr(i16)]
pub enum AlertSeverity {
    /// Immediate phone siren bypassing job queues and quiet hours (`< 2 s` direct fire).
    P0 = 0,
    /// Actionable high-priority operator alert (`3 s` coalescing).
    P1 = 1,
    /// Operational summary / fill alert (`8 s` coalescing).
    P2 = 2,
    /// Research / informational digest buffered during quiet hours.
    P3 = 3,
}

impl AlertSeverity {
    /// Integer value matching `m0010` `notifications.severity`.
    #[must_use]
    pub const fn as_i16(self) -> i16 {
        self as i16
    }

    /// Canonical label (`P0`..`P3`).
    #[must_use]
    pub const fn as_label(self) -> &'static str {
        match self {
            Self::P0 => "P0",
            Self::P1 => "P1",
            Self::P2 => "P2",
            Self::P3 => "P3",
        }
    }

    /// Priority header string for `ntfy`.
    #[must_use]
    pub const fn ntfy_priority(self) -> &'static str {
        match self {
            Self::P0 => "5",
            Self::P1 => "4",
            Self::P2 => "3",
            Self::P3 => "2",
        }
    }

    /// Default coalescing window in seconds.
    #[must_use]
    pub const fn coalesce_window_secs(self) -> i64 {
        match self {
            Self::P0 => 0,
            Self::P1 => P1_COALESCE_WINDOW_SECS,
            Self::P2 => P2_COALESCE_WINDOW_SECS,
            Self::P3 => 0,
        }
    }
}

/// Outbound delivery channel identifier matching `m0010` `notification_deliveries.channel`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DeliveryChannel {
    /// Primary Telegram Bot API.
    Telegram,
    /// Web Push / PWA Push notification.
    PwaPush,
    /// Self-hosted or cloud `ntfy` push topic.
    Ntfy,
    /// Backup SMTP email transport.
    EmailSmtp,
    /// Optional Discord webhook.
    Discord,
    /// Optional Slack webhook.
    Slack,
    /// Generic HMAC-signed outbound webhook.
    OutboundWebhook,
}

impl DeliveryChannel {
    /// Canonical SQL token for `notification_deliveries.channel`.
    #[must_use]
    pub const fn as_sql(self) -> &'static str {
        match self {
            Self::Telegram => "TELEGRAM",
            Self::PwaPush => "PWA_PUSH",
            Self::Ntfy => "NTFY",
            Self::EmailSmtp => "EMAIL_SMTP",
            Self::Discord => "DISCORD",
            Self::Slack => "SLACK",
            Self::OutboundWebhook => "OUTBOUND_WEBHOOK",
        }
    }
}

/// Delivery attempt status matching `m0010` `notification_deliveries.status`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DeliveryStatus {
    /// Accepted with HTTP `2xx`.
    Sent,
    /// Request exceeded configured channel timeout.
    Timeout,
    /// Upstream returned HTTP `429`.
    RateLimited,
    /// Upstream returned non-2xx HTTP status or transport error.
    HttpError,
    /// Configuration or validation failure (no retry).
    PermanentFail,
}

impl DeliveryStatus {
    /// Canonical SQL token.
    #[must_use]
    pub const fn as_sql(self) -> &'static str {
        match self {
            Self::Sent => "SENT",
            Self::Timeout => "TIMEOUT",
            Self::RateLimited => "RATE_LIMITED",
            Self::HttpError => "HTTP_ERROR",
            Self::PermanentFail => "PERMANENT_FAIL",
        }
    }
}

/// Notification lifecycle state matching `m0010` `notifications.state`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum NotificationState {
    /// Newly created.
    Pending,
    /// Aggregating burst events inside coalesce window.
    Coalescing,
    /// Delivered to at least one channel.
    Dispatched,
    /// `P0` alert awaiting operator acknowledgment (`120 s` repeat cadence).
    Escalating,
    /// Operator acknowledged alert.
    Acked,
    /// Buffered during quiet hours or routed to digest.
    SuppressedQuiet,
    /// All configured channels failed.
    FailedExhausted,
}

impl NotificationState {
    /// Canonical SQL token.
    #[must_use]
    pub const fn as_sql(self) -> &'static str {
        match self {
            Self::Pending => "PENDING",
            Self::Coalescing => "COALESCING",
            Self::Dispatched => "DISPATCHED",
            Self::Escalating => "ESCALATING",
            Self::Acked => "ACKED",
            Self::SuppressedQuiet => "SUPPRESSED_QUIET",
            Self::FailedExhausted => "FAILED_EXHAUSTED",
        }
    }
}

/// Typed delivery error returned by [`ChannelAdapter`].
#[derive(Debug, Error)]
pub enum ChannelDeliveryError {
    /// Upstream timed out.
    #[error("channel timeout: {0}")]
    Timeout(String),
    /// Upstream rate-limited (`429`).
    #[error("channel rate limited: {0}")]
    RateLimited(String),
    /// Upstream returned non-2xx or network error.
    #[error("channel HTTP error: {0}")]
    HttpError(String),
    /// Permanent misconfiguration / SSRF rejection.
    #[error("channel permanent failure: {0}")]
    PermanentFail(String),
}

impl ChannelDeliveryError {
    /// Classify into SQL [`DeliveryStatus`].
    #[must_use]
    pub const fn status(&self) -> DeliveryStatus {
        match self {
            Self::Timeout(_) => DeliveryStatus::Timeout,
            Self::RateLimited(_) => DeliveryStatus::RateLimited,
            Self::HttpError(_) => DeliveryStatus::HttpError,
            Self::PermanentFail(_) => DeliveryStatus::PermanentFail,
        }
    }
}

/// Pre-scrubbed alert envelope (`title` and `body` are strictly [`RedactedText`]).
#[derive(Debug, Clone)]
pub struct ScrubbedAlert {
    /// Primary notification UUID.
    pub notif_id: Uuid,
    /// Canonical event code (e.g. `RMS_MAX_LOSS_BREACH`).
    pub event_code: String,
    /// Emitting component identifier (e.g. RMS, `INFRA`).
    pub source_component: String,
    /// Alerting severity tier (`P0`..`P3`).
    pub severity: AlertSeverity,
    /// Optional deduplication / coalescing key (e.g. `am:{fingerprint}:{status}`).
    pub dedup_key: Option<String>,
    /// Whether this alert bypasses market rules quiet hours (`always true` for `P0`).
    pub bypass_quiet_hours: bool,
    /// Scrubbed notification title.
    pub title: RedactedText,
    /// Scrubbed notification markdown body.
    pub body: RedactedText,
    /// Emission timestamp (UTC).
    pub emitted_at: DateTime<Utc>,
}

impl ScrubbedAlert {
    /// Construct a [`ScrubbedAlert`] by scrubbing raw title and body through [`SecretScrubber`].
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn from_raw(
        event_code: impl Into<String>,
        source_component: impl Into<String>,
        severity: AlertSeverity,
        dedup_key: Option<String>,
        bypass_quiet_hours: bool,
        raw_title: &str,
        raw_body: &str,
    ) -> Self {
        Self {
            notif_id: Uuid::now_v7(),
            event_code: event_code.into(),
            source_component: source_component.into(),
            severity,
            dedup_key,
            bypass_quiet_hours: bypass_quiet_hours || severity == AlertSeverity::P0,
            title: SecretScrubber::scrub(raw_title),
            body: SecretScrubber::scrub(raw_body),
            emitted_at: Utc::now(),
        }
    }
}

/// Persisted notification record matching `m0010` `notifications`.
#[derive(Debug, Clone)]
pub struct NotificationRecord {
    /// Notification UUID.
    pub notif_id: Uuid,
    /// Canonical event code.
    pub event_code: String,
    /// Source component.
    pub source_component: String,
    /// Severity tier.
    pub severity: AlertSeverity,
    /// Dedup / group key.
    pub group_key: Option<String>,
    /// Quiet-hours override flag.
    pub bypass_quiet_hours: bool,
    /// Scrubbed title text.
    pub title_redacted: RedactedText,
    /// Scrubbed body text.
    pub body_md_redacted: RedactedText,
    /// Lifecycle state.
    pub state: NotificationState,
    /// Number of coalesced occurrences.
    pub coalesced_count: i32,
    /// Escalation repeats already fired.
    pub escalation_repeats: i16,
    /// Next `P0` escalation timestamp (`emitted_at + 120 s`).
    pub next_escalation_at: Option<DateTime<Utc>>,
    /// Operator acknowledgment timestamp.
    pub acked_at: Option<DateTime<Utc>>,
    /// Operator acknowledgment actor.
    pub acked_by: Option<String>,
    /// Emission timestamp.
    pub emitted_at: DateTime<Utc>,
    /// Whether this alert is muted by the operator (unacked `P0` alerts cannot be muted).
    pub muted: bool,
    /// Plain-English broker / channel label (e.g. `"Dhan · F&O"`, `"All Brokers"`).
    pub broker_channel: String,
}

impl NotificationRecord {
    /// Plain-English category mapping matching Paper `04.1` / `04.5`.
    #[must_use]
    pub const fn plain_category(&self) -> &'static str {
        match self.severity {
            AlertSeverity::P0 => "URGENT",
            AlertSeverity::P1 => "ACTION_NEEDED",
            AlertSeverity::P2 => "HEADS_UP",
            AlertSeverity::P3 => "DAILY_SUMMARY",
        }
    }
}

/// Filter parameters for listing notifications in Approvals & Alerts (`04.1`, `04.5`).
#[derive(Debug, Clone, Default)]
pub struct NotificationFilter {
    /// Optional severity tier (`P0`..`P3`).
    pub severity: Option<AlertSeverity>,
    /// When true, return only unacknowledged alerts.
    pub unacked_only: bool,
    /// Maximum rows returned (`1..=200`, default `50`).
    pub limit: usize,
    /// Zero-based pagination offset.
    pub offset: usize,
}

/// Configurable notification channel rule matching Paper `04.4` (`notification_routes` + `m0030`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotificationRouteRule {
    /// Stable rule key (`urgent_risk`, `trade_approval`, `daily_summary`, `external_webhook`).
    pub rule_key: String,
    /// Plain-English rule title.
    pub display_name: String,
    /// Plain-English rule description.
    pub description: String,
    /// Severity tier (`P0`..`P3`).
    pub severity: AlertSeverity,
    /// Primary delivery channels (`["PWA_PUSH", "TELEGRAM"]`).
    pub primary_channels: Vec<String>,
    /// Failover backup channels (`["NTFY", "EMAIL_SMTP"]`).
    pub backup_channels: Vec<String>,
    /// Whether this rule is active.
    pub enabled: bool,
    /// Whether this rule bypasses quiet hours (`always true` for `P0`).
    pub bypass_quiet_hours: bool,
    /// Quiet-hours start time in IST (`HH:MM`, default `"23:30"`).
    pub quiet_hours_start_ist: String,
    /// Quiet-hours end time in IST (`HH:MM`, default `"08:15"`).
    pub quiet_hours_end_ist: String,
}

/// Default 4 notification rules seeded for Paper `04.4` when no routes exist yet.
#[must_use]
pub fn default_notification_routes() -> Vec<NotificationRouteRule> {
    vec![
        NotificationRouteRule {
            rule_key: "urgent_risk".to_string(),
            display_name: "Urgent Risk / Emergency Stop".to_string(),
            description: "Phone Push + Telegram + Sound (bypass quiet hours locked on)".to_string(),
            severity: AlertSeverity::P0,
            primary_channels: vec!["TELEGRAM".to_string(), "PWA_PUSH".to_string()],
            backup_channels: vec!["NTFY".to_string(), "EMAIL_SMTP".to_string()],
            enabled: true,
            bypass_quiet_hours: true,
            quiet_hours_start_ist: "23:30".to_string(),
            quiet_hours_end_ist: "08:15".to_string(),
        },
        NotificationRouteRule {
            rule_key: "trade_approval".to_string(),
            display_name: "New Trade Approval Needed".to_string(),
            description: "Phone Push + Telegram during market hours".to_string(),
            severity: AlertSeverity::P1,
            primary_channels: vec!["PWA_PUSH".to_string(), "TELEGRAM".to_string()],
            backup_channels: vec!["NTFY".to_string()],
            enabled: true,
            bypass_quiet_hours: false,
            quiet_hours_start_ist: "23:30".to_string(),
            quiet_hours_end_ist: "08:15".to_string(),
        },
        NotificationRouteRule {
            rule_key: "daily_summary".to_string(),
            display_name: "Daily Profit / Loss Summary".to_string(),
            description: "In-app + Email digest at 16:00 IST (no push noise)".to_string(),
            severity: AlertSeverity::P3,
            primary_channels: vec!["EMAIL_SMTP".to_string()],
            backup_channels: vec![],
            enabled: true,
            bypass_quiet_hours: false,
            quiet_hours_start_ist: "23:30".to_string(),
            quiet_hours_end_ist: "08:15".to_string(),
        },
        NotificationRouteRule {
            rule_key: "external_webhook".to_string(),
            display_name: "External Charting Webhook".to_string(),
            description: "Requires matching signature key and segment-locked broker".to_string(),
            severity: AlertSeverity::P2,
            primary_channels: vec!["PWA_PUSH".to_string()],
            backup_channels: vec!["TELEGRAM".to_string()],
            enabled: true,
            bypass_quiet_hours: false,
            quiet_hours_start_ist: "23:30".to_string(),
            quiet_hours_end_ist: "08:15".to_string(),
        },
    ]
}

fn map_plain_broker_channel(source_component: &str) -> String {
    match source_component.trim().to_ascii_uppercase().as_str() {
        "DHAN" | "OMS" | "FNO" => "Dhan · F&O".to_string(),
        "ZERODHA" | "EQ" => "Zerodha · Stocks".to_string(),
        "FYERS" | "MCX" | "COM" => "Fyers · Commodities".to_string(),
        "API_GATEWAY" | "ALERTING" | "SECURITY" => "Security Guard".to_string(),
        "WORKFLOW" | "EVENT_WORKER" => "Daily Tasks".to_string(),
        "TELEGRAM" => "Telegram + App".to_string(),
        _ => "All Brokers".to_string(),
    }
}

fn severity_from_i16(raw: i16) -> AlertSeverity {
    match raw {
        0 => AlertSeverity::P0,
        1 => AlertSeverity::P1,
        2 => AlertSeverity::P2,
        _ => AlertSeverity::P3,
    }
}

fn state_from_sql(raw: &str) -> NotificationState {
    match raw {
        "PENDING" => NotificationState::Pending,
        "COALESCING" => NotificationState::Coalescing,
        "DISPATCHED" => NotificationState::Dispatched,
        "ESCALATING" => NotificationState::Escalating,
        "ACKED" => NotificationState::Acked,
        "SUPPRESSED_QUIET" => NotificationState::SuppressedQuiet,
        _ => NotificationState::FailedExhausted,
    }
}

fn channel_from_sql(raw: &str) -> DeliveryChannel {
    match raw {
        "TELEGRAM" => DeliveryChannel::Telegram,
        "PWA_PUSH" => DeliveryChannel::PwaPush,
        "NTFY" => DeliveryChannel::Ntfy,
        "EMAIL_SMTP" => DeliveryChannel::EmailSmtp,
        "DISCORD" => DeliveryChannel::Discord,
        "SLACK" => DeliveryChannel::Slack,
        _ => DeliveryChannel::OutboundWebhook,
    }
}

fn status_from_sql(raw: &str) -> DeliveryStatus {
    match raw {
        "SENT" => DeliveryStatus::Sent,
        "TIMEOUT" => DeliveryStatus::Timeout,
        "RATE_LIMITED" => DeliveryStatus::RateLimited,
        "HTTP_ERROR" => DeliveryStatus::HttpError,
        _ => DeliveryStatus::PermanentFail,
    }
}

/// Persisted channel attempt record matching `m0010` `notification_deliveries`.
#[derive(Debug, Clone)]
pub struct DeliveryAttemptRecord {
    /// Delivery UUID.
    pub delivery_id: Uuid,
    /// Parent notification UUID.
    pub notif_id: Uuid,
    /// Attempted channel.
    pub channel: DeliveryChannel,
    /// 1-based attempt number.
    pub attempt: i16,
    /// `true` when executed after a primary channel failed.
    pub is_failover: bool,
    /// Delivery outcome.
    pub status: DeliveryStatus,
    /// Optional upstream provider message ID.
    pub provider_msg_id: Option<String>,
    /// Elapsed milliseconds.
    pub latency_ms: i32,
    /// Scrubbed error message if failed.
    pub error_redacted: Option<RedactedText>,
    /// Attempt timestamp.
    pub sent_at: DateTime<Utc>,
}

/// Buffered digest row matching `m0010` `notification_digest_buffer`.
#[derive(Debug, Clone)]
pub struct DigestBufferEntry {
    /// Buffer UUID.
    pub buffer_id: Uuid,
    /// Digest bucket (`MORNING_DEFERRED` or `WEEKLY_DIGEST`).
    pub digest_bucket: String,
    /// Referenced notification UUID.
    pub notif_id: Uuid,
    /// Flush timestamp (`None` while queued).
    pub flushed_at: Option<DateTime<Utc>>,
    /// Insertion timestamp.
    pub created_at: DateTime<Utc>,
}

/// Persistence port for `m0010` alert tables.
#[async_trait]
pub trait NotificationStore: Send + Sync {
    /// Insert or update a scrubbed notification record.
    async fn upsert_notification(&self, record: &NotificationRecord) -> AppResult<()>;

    /// Append a channel delivery attempt.
    async fn record_delivery(&self, attempt: &DeliveryAttemptRecord) -> AppResult<()>;

    /// Buffer a `P3` or quiet-hours deferred notification into `notification_digest_buffer`.
    async fn enqueue_digest(&self, notif_id: Uuid, digest_bucket: &str) -> AppResult<()>;

    /// Record operator acknowledgment for a `P0` escalating alert.
    async fn ack_notification(
        &self,
        notif_id: Uuid,
        actor: &str,
        now: DateTime<Utc>,
    ) -> AppResult<bool>;

    /// Fetch unacknowledged `P0` alerts whose `next_escalation_at <= now`.
    async fn due_p0_escalations(&self, now: DateTime<Utc>) -> AppResult<Vec<NotificationRecord>>;

    /// List recent notifications matching `filter` (newest first).
    async fn list_notifications(
        &self,
        filter: &NotificationFilter,
    ) -> AppResult<Vec<NotificationRecord>>;

    /// Acknowledge all unacknowledged notifications and return rows updated.
    async fn ack_all(&self, actor: &str, now: DateTime<Utc>) -> AppResult<u64>;

    /// Toggle the muted flag on a notification. Rejects muting unacked `P0` with `AppError::Conflict`.
    async fn set_muted(&self, notif_id: Uuid, muted: bool)
    -> AppResult<Option<NotificationRecord>>;

    /// List configured notification route rules.
    async fn list_routes(&self) -> AppResult<Vec<NotificationRouteRule>>;

    /// Insert or update a notification route rule.
    async fn upsert_route(&self, rule: &NotificationRouteRule) -> AppResult<()>;

    /// Fetch recent outbound channel delivery attempts (newest first).
    async fn recent_deliveries(&self, limit: usize) -> AppResult<Vec<DeliveryAttemptRecord>>;
}

/// PostgreSQL adapter writing scrubbed alerts to `m0010` `notifications*` tables.
#[derive(Clone)]
pub struct SeaOrmNotificationStore {
    db: DbPool,
}

impl SeaOrmNotificationStore {
    /// Create a PostgreSQL notification store over [`DbPool`].
    #[must_use]
    pub fn new(db: DbPool) -> Self {
        Self { db }
    }
}

#[async_trait]
impl NotificationStore for SeaOrmNotificationStore {
    async fn upsert_notification(&self, record: &NotificationRecord) -> AppResult<()> {
        let backend = self.db.conn().get_database_backend();
        let stmt = Statement::from_sql_and_values(
            backend,
            r#"
            INSERT INTO notifications (
                notif_id, event_code, source_component, severity, group_key,
                bypass_quiet_hours, title_redacted, body_md_redacted, state,
                coalesced_count, escalation_repeats, next_escalation_at,
                acked_at, acked_by, emitted_at, muted, broker_channel, plain_category
            )
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18)
            ON CONFLICT (notif_id) DO UPDATE SET
                state              = EXCLUDED.state,
                coalesced_count    = EXCLUDED.coalesced_count,
                escalation_repeats = EXCLUDED.escalation_repeats,
                next_escalation_at = EXCLUDED.next_escalation_at,
                acked_at           = EXCLUDED.acked_at,
                acked_by           = EXCLUDED.acked_by,
                muted              = EXCLUDED.muted,
                broker_channel     = EXCLUDED.broker_channel,
                plain_category     = EXCLUDED.plain_category
            "#,
            [
                record.notif_id.into(),
                record.event_code.clone().into(),
                record.source_component.clone().into(),
                record.severity.as_i16().into(),
                record.group_key.clone().into(),
                record.bypass_quiet_hours.into(),
                record.title_redacted.as_str().to_string().into(),
                record.body_md_redacted.as_str().to_string().into(),
                record.state.as_sql().into(),
                record.coalesced_count.into(),
                record.escalation_repeats.into(),
                record.next_escalation_at.into(),
                record.acked_at.into(),
                record.acked_by.clone().into(),
                record.emitted_at.into(),
                record.muted.into(),
                record.broker_channel.clone().into(),
                record.plain_category().to_string().into(),
            ],
        );
        self.db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("upsert notification failed: {e}")))?;
        Ok(())
    }

    async fn record_delivery(&self, attempt: &DeliveryAttemptRecord) -> AppResult<()> {
        let backend = self.db.conn().get_database_backend();
        let stmt = Statement::from_sql_and_values(
            backend,
            r#"
            INSERT INTO notification_deliveries (
                delivery_id, notif_id, channel, attempt, is_failover,
                status, provider_msg_id, latency_ms, error_redacted, sent_at
            )
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)
            "#,
            [
                attempt.delivery_id.into(),
                attempt.notif_id.into(),
                attempt.channel.as_sql().into(),
                attempt.attempt.into(),
                attempt.is_failover.into(),
                attempt.status.as_sql().into(),
                attempt.provider_msg_id.clone().into(),
                attempt.latency_ms.into(),
                attempt
                    .error_redacted
                    .as_ref()
                    .map(|e| e.as_str().to_string())
                    .into(),
                attempt.sent_at.into(),
            ],
        );
        self.db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("record delivery failed: {e}")))?;
        Ok(())
    }

    async fn enqueue_digest(&self, notif_id: Uuid, digest_bucket: &str) -> AppResult<()> {
        let backend = self.db.conn().get_database_backend();
        let stmt = Statement::from_sql_and_values(
            backend,
            r#"
            INSERT INTO notification_digest_buffer (buffer_id, digest_bucket, notif_id)
            VALUES ($1, $2, $3)
            "#,
            [
                Uuid::now_v7().into(),
                digest_bucket.to_string().into(),
                notif_id.into(),
            ],
        );
        self.db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("enqueue digest failed: {e}")))?;
        Ok(())
    }

    async fn ack_notification(
        &self,
        notif_id: Uuid,
        actor: &str,
        now: DateTime<Utc>,
    ) -> AppResult<bool> {
        let backend = self.db.conn().get_database_backend();
        let stmt = Statement::from_sql_and_values(
            backend,
            r#"
            UPDATE notifications
            SET state = 'ACKED', acked_at = $2, acked_by = $3, next_escalation_at = NULL
            WHERE notif_id = $1 AND acked_at IS NULL
            "#,
            [notif_id.into(), now.into(), actor.to_string().into()],
        );
        let res = self
            .db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("ack notification failed: {e}")))?;
        Ok(res.rows_affected() > 0)
    }

    async fn due_p0_escalations(&self, now: DateTime<Utc>) -> AppResult<Vec<NotificationRecord>> {
        let backend = self.db.conn().get_database_backend();
        let stmt = Statement::from_sql_and_values(
            backend,
            r#"
            SELECT notif_id, event_code, source_component, severity, group_key,
                   bypass_quiet_hours, title_redacted, body_md_redacted, state,
                   coalesced_count, escalation_repeats, next_escalation_at,
                   acked_at, acked_by, emitted_at, muted, broker_channel
            FROM notifications
            WHERE severity = 0
              AND state = 'ESCALATING'
              AND acked_at IS NULL
              AND escalation_repeats < $1
              AND next_escalation_at IS NOT NULL
              AND next_escalation_at <= $2
            ORDER BY next_escalation_at ASC
            LIMIT 100
            "#,
            [P0_MAX_ESCALATION_REPEATS.into(), now.into()],
        );
        let rows = self
            .db
            .conn()
            .query_all_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("query due p0 escalations failed: {e}")))?;
        Ok(rows.iter().filter_map(row_to_notification_record).collect())
    }

    async fn list_notifications(
        &self,
        filter: &NotificationFilter,
    ) -> AppResult<Vec<NotificationRecord>> {
        let backend = self.db.conn().get_database_backend();
        let limit = i64::try_from(filter.limit.clamp(1, 200)).unwrap_or(50);
        let offset = i64::try_from(filter.offset).unwrap_or(0);
        let sev = filter.severity.map(AlertSeverity::as_i16);
        let stmt = Statement::from_sql_and_values(
            backend,
            r#"
            SELECT notif_id, event_code, source_component, severity, group_key,
                   bypass_quiet_hours, title_redacted, body_md_redacted, state,
                   coalesced_count, escalation_repeats, next_escalation_at,
                   acked_at, acked_by, emitted_at, muted, broker_channel
            FROM notifications
            WHERE ($1::smallint IS NULL OR severity = $1)
              AND ($2::boolean = FALSE OR acked_at IS NULL)
            ORDER BY emitted_at DESC, severity ASC
            LIMIT $3 OFFSET $4
            "#,
            [
                sev.into(),
                filter.unacked_only.into(),
                limit.into(),
                offset.into(),
            ],
        );
        let rows = self
            .db
            .conn()
            .query_all_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("list notifications failed: {e}")))?;
        Ok(rows.iter().filter_map(row_to_notification_record).collect())
    }

    async fn ack_all(&self, actor: &str, now: DateTime<Utc>) -> AppResult<u64> {
        let backend = self.db.conn().get_database_backend();
        let stmt = Statement::from_sql_and_values(
            backend,
            r#"
            UPDATE notifications
            SET state = 'ACKED', acked_at = $1, acked_by = $2, next_escalation_at = NULL
            WHERE acked_at IS NULL
            "#,
            [now.into(), actor.to_string().into()],
        );
        let res = self
            .db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("ack all notifications failed: {e}")))?;
        Ok(res.rows_affected())
    }

    async fn set_muted(
        &self,
        notif_id: Uuid,
        muted: bool,
    ) -> AppResult<Option<NotificationRecord>> {
        let backend = self.db.conn().get_database_backend();
        let fetch = Statement::from_sql_and_values(
            backend,
            r#"
            SELECT notif_id, event_code, source_component, severity, group_key,
                   bypass_quiet_hours, title_redacted, body_md_redacted, state,
                   coalesced_count, escalation_repeats, next_escalation_at,
                   acked_at, acked_by, emitted_at, muted, broker_channel
            FROM notifications
            WHERE notif_id = $1
            "#,
            [notif_id.into()],
        );
        let Some(row) = self
            .db
            .conn()
            .query_one_raw(fetch)
            .await
            .map_err(|e| AppError::Database(format!("fetch notification failed: {e}")))?
        else {
            return Ok(None);
        };
        let Some(mut rec) = row_to_notification_record(&row) else {
            return Ok(None);
        };
        if muted && rec.severity == AlertSeverity::P0 && rec.acked_at.is_none() {
            return Err(AppError::Conflict(
                "urgent safety alerts cannot be muted before acknowledgement".to_string(),
            ));
        }
        let upd = Statement::from_sql_and_values(
            backend,
            "UPDATE notifications SET muted = $2 WHERE notif_id = $1",
            [notif_id.into(), muted.into()],
        );
        self.db
            .conn()
            .execute_raw(upd)
            .await
            .map_err(|e| AppError::Database(format!("mute notification failed: {e}")))?;
        rec.muted = muted;
        Ok(Some(rec))
    }

    async fn list_routes(&self) -> AppResult<Vec<NotificationRouteRule>> {
        let backend = self.db.conn().get_database_backend();
        let stmt = Statement::from_string(
            backend,
            r#"
            SELECT rule_key, display_name, description, severity, primary_channels,
                   backup_channels, enabled, bypass_quiet_hours, quiet_hours_start_ist,
                   quiet_hours_end_ist
            FROM notification_routes
            ORDER BY severity ASC, COALESCE(rule_key, event_code_pattern) ASC
            "#
            .to_string(),
        );
        let rows = self
            .db
            .conn()
            .query_all_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("list notification routes failed: {e}")))?;
        if rows.is_empty() {
            return Ok(default_notification_routes());
        }
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let sev_raw: i16 = row.try_get("", "severity").unwrap_or(2);
            let rule_key: Option<String> = row.try_get("", "rule_key").ok();
            let display_name: String = row.try_get("", "display_name").unwrap_or_default();
            let description: String = row.try_get("", "description").unwrap_or_default();
            let primary_channels: Vec<String> =
                row.try_get("", "primary_channels").unwrap_or_default();
            let backup_channels: Vec<String> =
                row.try_get("", "backup_channels").unwrap_or_default();
            let enabled: bool = row.try_get("", "enabled").unwrap_or(true);
            let bypass_quiet_hours: bool = row
                .try_get("", "bypass_quiet_hours")
                .unwrap_or(sev_raw == 0);
            let quiet_hours_start_ist: String = row
                .try_get("", "quiet_hours_start_ist")
                .unwrap_or_else(|_| "23:30".to_string());
            let quiet_hours_end_ist: String = row
                .try_get("", "quiet_hours_end_ist")
                .unwrap_or_else(|_| "08:15".to_string());
            out.push(NotificationRouteRule {
                rule_key: rule_key.unwrap_or_else(|| format!("sev_{sev_raw}")),
                display_name,
                description,
                severity: severity_from_i16(sev_raw),
                primary_channels,
                backup_channels,
                enabled,
                bypass_quiet_hours: bypass_quiet_hours || sev_raw == 0,
                quiet_hours_start_ist,
                quiet_hours_end_ist,
            });
        }
        Ok(out)
    }

    async fn upsert_route(&self, rule: &NotificationRouteRule) -> AppResult<()> {
        let backend = self.db.conn().get_database_backend();
        let pattern = rule.rule_key.clone();
        let primary = if rule.primary_channels.is_empty() {
            vec!["PWA_PUSH".to_string()]
        } else {
            rule.primary_channels.clone()
        };
        let bypass = rule.bypass_quiet_hours || rule.severity == AlertSeverity::P0;
        let stmt = Statement::from_sql_and_values(
            backend,
            r#"
            INSERT INTO notification_routes (
                route_id, severity, event_code_pattern, primary_channels, backup_channels,
                enabled, updated_at, rule_key, display_name, description, bypass_quiet_hours,
                quiet_hours_start_ist, quiet_hours_end_ist
            )
            VALUES ($1,$2,$3,$4,$5,$6,NOW(),$7,$8,$9,$10,$11,$12)
            ON CONFLICT (severity, event_code_pattern) DO UPDATE SET
                primary_channels      = EXCLUDED.primary_channels,
                backup_channels       = EXCLUDED.backup_channels,
                enabled               = EXCLUDED.enabled,
                updated_at            = NOW(),
                rule_key              = EXCLUDED.rule_key,
                display_name          = EXCLUDED.display_name,
                description           = EXCLUDED.description,
                bypass_quiet_hours    = EXCLUDED.bypass_quiet_hours,
                quiet_hours_start_ist = EXCLUDED.quiet_hours_start_ist,
                quiet_hours_end_ist   = EXCLUDED.quiet_hours_end_ist
            "#,
            [
                Uuid::now_v7().into(),
                rule.severity.as_i16().into(),
                pattern.into(),
                primary.into(),
                rule.backup_channels.clone().into(),
                rule.enabled.into(),
                rule.rule_key.clone().into(),
                rule.display_name.clone().into(),
                rule.description.clone().into(),
                bypass.into(),
                rule.quiet_hours_start_ist.clone().into(),
                rule.quiet_hours_end_ist.clone().into(),
            ],
        );
        self.db
            .conn()
            .execute_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("upsert notification route failed: {e}")))?;
        Ok(())
    }

    async fn recent_deliveries(&self, limit: usize) -> AppResult<Vec<DeliveryAttemptRecord>> {
        let backend = self.db.conn().get_database_backend();
        let lim = i64::try_from(limit.clamp(1, 200)).unwrap_or(50);
        let stmt = Statement::from_sql_and_values(
            backend,
            r#"
            SELECT delivery_id, notif_id, channel, attempt, is_failover, status,
                   provider_msg_id, latency_ms, error_redacted, sent_at
            FROM notification_deliveries
            ORDER BY sent_at DESC
            LIMIT $1
            "#,
            [lim.into()],
        );
        let rows = self
            .db
            .conn()
            .query_all_raw(stmt)
            .await
            .map_err(|e| AppError::Database(format!("recent deliveries failed: {e}")))?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let Ok(delivery_id) = row.try_get::<Uuid>("", "delivery_id") else {
                continue;
            };
            let Ok(notif_id) = row.try_get::<Uuid>("", "notif_id") else {
                continue;
            };
            let channel_raw: String = row.try_get("", "channel").unwrap_or_default();
            let attempt: i16 = row.try_get("", "attempt").unwrap_or(1);
            let is_failover: bool = row.try_get("", "is_failover").unwrap_or(false);
            let status_raw: String = row.try_get("", "status").unwrap_or_default();
            let provider_msg_id: Option<String> = row.try_get("", "provider_msg_id").ok();
            let latency_ms: i32 = row.try_get("", "latency_ms").unwrap_or(0);
            let error_raw: Option<String> = row.try_get("", "error_redacted").ok();
            let sent_at: DateTime<Utc> = row.try_get("", "sent_at").unwrap_or_else(|_| Utc::now());
            out.push(DeliveryAttemptRecord {
                delivery_id,
                notif_id,
                channel: channel_from_sql(&channel_raw),
                attempt,
                is_failover,
                status: status_from_sql(&status_raw),
                provider_msg_id,
                latency_ms,
                error_redacted: error_raw.map(|s| SecretScrubber::scrub(&s)),
                sent_at,
            });
        }
        Ok(out)
    }
}

fn row_to_notification_record(row: &sea_orm::QueryResult) -> Option<NotificationRecord> {
    let notif_id: Uuid = row.try_get("", "notif_id").ok()?;
    let event_code: String = row.try_get("", "event_code").unwrap_or_default();
    let source_component: String = row.try_get("", "source_component").unwrap_or_default();
    let sev_raw: i16 = row.try_get("", "severity").unwrap_or(2);
    let group_key: Option<String> = row.try_get("", "group_key").ok();
    let bypass_quiet_hours: bool = row.try_get("", "bypass_quiet_hours").unwrap_or(false);
    let title_raw: String = row.try_get("", "title_redacted").unwrap_or_default();
    let body_raw: String = row.try_get("", "body_md_redacted").unwrap_or_default();
    let state_raw: String = row.try_get("", "state").unwrap_or_default();
    let coalesced_count: i32 = row.try_get("", "coalesced_count").unwrap_or(1);
    let escalation_repeats: i16 = row.try_get("", "escalation_repeats").unwrap_or(0);
    let next_escalation_at: Option<DateTime<Utc>> = row.try_get("", "next_escalation_at").ok();
    let acked_at: Option<DateTime<Utc>> = row.try_get("", "acked_at").ok();
    let acked_by: Option<String> = row.try_get("", "acked_by").ok();
    let emitted_at: DateTime<Utc> = row.try_get("", "emitted_at").unwrap_or_else(|_| Utc::now());
    let muted: bool = row.try_get("", "muted").unwrap_or(false);
    let broker_channel: String = row
        .try_get("", "broker_channel")
        .unwrap_or_else(|_| map_plain_broker_channel(&source_component));
    Some(NotificationRecord {
        notif_id,
        event_code,
        source_component,
        severity: severity_from_i16(sev_raw),
        group_key,
        bypass_quiet_hours,
        title_redacted: SecretScrubber::scrub(&title_raw),
        body_md_redacted: SecretScrubber::scrub(&body_raw),
        state: state_from_sql(&state_raw),
        coalesced_count,
        escalation_repeats,
        next_escalation_at,
        acked_at,
        acked_by,
        emitted_at,
        muted,
        broker_channel,
    })
}

/// Deterministic in-memory alert store used by tests and local/offline gateways.
#[derive(Clone)]
pub struct InMemoryNotificationStore {
    notifications: Arc<RwLock<HashMap<Uuid, NotificationRecord>>>,
    deliveries: Arc<RwLock<Vec<DeliveryAttemptRecord>>>,
    digest_buffer: Arc<RwLock<Vec<DigestBufferEntry>>>,
    routes: Arc<RwLock<Vec<NotificationRouteRule>>>,
}

impl Default for InMemoryNotificationStore {
    fn default() -> Self {
        Self {
            notifications: Arc::new(RwLock::new(HashMap::new())),
            deliveries: Arc::new(RwLock::new(Vec::new())),
            digest_buffer: Arc::new(RwLock::new(Vec::new())),
            routes: Arc::new(RwLock::new(default_notification_routes())),
        }
    }
}

impl InMemoryNotificationStore {
    /// Snapshot all persisted notification records.
    pub async fn notifications(&self) -> Vec<NotificationRecord> {
        self.notifications.read().await.values().cloned().collect()
    }

    /// Snapshot all persisted delivery attempts.
    pub async fn deliveries(&self) -> Vec<DeliveryAttemptRecord> {
        self.deliveries.read().await.clone()
    }

    /// Snapshot all buffered digest entries.
    pub async fn digest_entries(&self) -> Vec<DigestBufferEntry> {
        self.digest_buffer.read().await.clone()
    }
}

#[async_trait]
impl NotificationStore for InMemoryNotificationStore {
    async fn upsert_notification(&self, record: &NotificationRecord) -> AppResult<()> {
        self.notifications
            .write()
            .await
            .insert(record.notif_id, record.clone());
        Ok(())
    }

    async fn record_delivery(&self, attempt: &DeliveryAttemptRecord) -> AppResult<()> {
        self.deliveries.write().await.push(attempt.clone());
        Ok(())
    }

    async fn enqueue_digest(&self, notif_id: Uuid, digest_bucket: &str) -> AppResult<()> {
        self.digest_buffer.write().await.push(DigestBufferEntry {
            buffer_id: Uuid::now_v7(),
            digest_bucket: digest_bucket.to_string(),
            notif_id,
            flushed_at: None,
            created_at: Utc::now(),
        });
        Ok(())
    }

    async fn ack_notification(
        &self,
        notif_id: Uuid,
        actor: &str,
        now: DateTime<Utc>,
    ) -> AppResult<bool> {
        let mut map = self.notifications.write().await;
        let Some(rec) = map.get_mut(&notif_id) else {
            return Ok(false);
        };
        if rec.acked_at.is_some() {
            return Ok(false);
        }
        rec.state = NotificationState::Acked;
        rec.acked_at = Some(now);
        rec.acked_by = Some(actor.to_string());
        rec.next_escalation_at = None;
        Ok(true)
    }

    async fn due_p0_escalations(&self, now: DateTime<Utc>) -> AppResult<Vec<NotificationRecord>> {
        let map = self.notifications.read().await;
        Ok(map
            .values()
            .filter(|r| {
                r.severity == AlertSeverity::P0
                    && r.state == NotificationState::Escalating
                    && r.acked_at.is_none()
                    && r.escalation_repeats < P0_MAX_ESCALATION_REPEATS
                    && r.next_escalation_at.is_some_and(|t| t <= now)
            })
            .cloned()
            .collect())
    }

    async fn list_notifications(
        &self,
        filter: &NotificationFilter,
    ) -> AppResult<Vec<NotificationRecord>> {
        let mut rows: Vec<NotificationRecord> = self
            .notifications
            .read()
            .await
            .values()
            .filter(|r| filter.severity.is_none_or(|s| r.severity == s))
            .filter(|r| !filter.unacked_only || r.acked_at.is_none())
            .cloned()
            .collect();
        rows.sort_by(|a, b| {
            b.emitted_at
                .cmp(&a.emitted_at)
                .then_with(|| a.severity.cmp(&b.severity))
        });
        let limit = filter.limit.clamp(1, 200);
        Ok(rows.into_iter().skip(filter.offset).take(limit).collect())
    }

    async fn ack_all(&self, actor: &str, now: DateTime<Utc>) -> AppResult<u64> {
        let mut map = self.notifications.write().await;
        let mut count = 0_u64;
        for rec in map.values_mut() {
            if rec.acked_at.is_none() {
                rec.state = NotificationState::Acked;
                rec.acked_at = Some(now);
                rec.acked_by = Some(actor.to_string());
                rec.next_escalation_at = None;
                count += 1;
            }
        }
        Ok(count)
    }

    async fn set_muted(
        &self,
        notif_id: Uuid,
        muted: bool,
    ) -> AppResult<Option<NotificationRecord>> {
        let mut map = self.notifications.write().await;
        let Some(rec) = map.get_mut(&notif_id) else {
            return Ok(None);
        };
        if muted && rec.severity == AlertSeverity::P0 && rec.acked_at.is_none() {
            return Err(AppError::Conflict(
                "urgent safety alerts cannot be muted before acknowledgement".to_string(),
            ));
        }
        rec.muted = muted;
        Ok(Some(rec.clone()))
    }

    async fn list_routes(&self) -> AppResult<Vec<NotificationRouteRule>> {
        Ok(self.routes.read().await.clone())
    }

    async fn upsert_route(&self, rule: &NotificationRouteRule) -> AppResult<()> {
        let mut routes = self.routes.write().await;
        let mut stored = rule.clone();
        if stored.severity == AlertSeverity::P0 {
            stored.bypass_quiet_hours = true;
        }
        if let Some(existing) = routes.iter_mut().find(|r| r.rule_key == stored.rule_key) {
            *existing = stored;
        } else {
            routes.push(stored);
        }
        Ok(())
    }

    async fn recent_deliveries(&self, limit: usize) -> AppResult<Vec<DeliveryAttemptRecord>> {
        let mut all = self.deliveries.read().await.clone();
        all.sort_by_key(|a| std::cmp::Reverse(a.sent_at));
        Ok(all.into_iter().take(limit.clamp(1, 200)).collect())
    }
}

/// Result returned by [`AlertDispatcher::dispatch`].
#[derive(Debug, Clone)]
pub struct DispatchReport {
    /// Persisted notification UUID.
    pub notif_id: Uuid,
    /// `true` when deduplicated/coalesced against a recent identical `dedup_key`.
    pub deduplicated: bool,
    /// `true` when buffered into `notification_digest_buffer` instead of immediate push.
    pub buffered_for_digest: bool,
    /// Winning channel if delivered.
    pub delivered_channel: Option<DeliveryChannel>,
    /// Ordered delivery attempts recorded during the failover cascade.
    pub attempts: Vec<DeliveryAttemptRecord>,
    /// Total dispatch wall-clock latency in milliseconds.
    pub total_latency_ms: u64,
}

/// Timeout and failover configuration for [`AlertDispatcher`].
#[derive(Debug, Clone, Copy)]
pub struct DispatcherConfig {
    /// Primary channel timeout (default `3_000 ms`).
    pub primary_timeout: Duration,
    /// Backup channel timeout (default `5_000 ms`).
    pub backup_timeout: Duration,
    /// Unacked `P0` escalation repeat cadence (default `120 s`).
    pub p0_repeat_secs: i64,
}

impl Default for DispatcherConfig {
    fn default() -> Self {
        Self {
            primary_timeout: Duration::from_millis(PRIMARY_CHANNEL_TIMEOUT_MS),
            backup_timeout: Duration::from_millis(BACKUP_CHANNEL_TIMEOUT_MS),
            p0_repeat_secs: P0_ESCALATION_REPEAT_SECS,
        }
    }
}

type DedupCache = Arc<RwLock<HashMap<String, (Uuid, DateTime<Utc>)>>>;

/// Ordered failover cascade dispatcher (`Telegram -> PwaPush -> Ntfy -> EmailSmtp`).
#[derive(Clone)]
pub struct AlertDispatcher {
    store: Arc<dyn NotificationStore>,
    /// Channels ordered by failover priority (`[Telegram, PwaPush, Ntfy, EmailSmtp]`).
    channels: Vec<Arc<dyn ChannelAdapter>>,
    config: DispatcherConfig,
    /// In-memory dedup/coalesce cache (`dedup_key -> (notif_id, last_seen)`).
    dedup_cache: DedupCache,
}

impl AlertDispatcher {
    /// Construct a dispatcher with ordered failover channels and persistence store.
    #[must_use]
    pub fn new(
        store: Arc<dyn NotificationStore>,
        channels: Vec<Arc<dyn ChannelAdapter>>,
        config: DispatcherConfig,
    ) -> Self {
        Self {
            store,
            channels,
            config,
            dedup_cache: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    /// Dispatch a pre-scrubbed [`ScrubbedAlert`] respecting `P0` direct-fire failover,
    /// quiet-hours bypass, `P1/P2` coalescing, and `P3` digest buffering.
    pub async fn dispatch(
        &self,
        alert: ScrubbedAlert,
        is_quiet_hours: bool,
    ) -> AppResult<DispatchReport> {
        let started = Instant::now();
        let now = alert.emitted_at;

        // 1. Deduplication / burst coalescing check.
        if let Some(ref key) = alert.dedup_key {
            let mut cache = self.dedup_cache.write().await;
            let ttl_secs = if key.starts_with("am:") {
                300
            } else {
                alert.severity.coalesce_window_secs()
            };
            if ttl_secs > 0
                && let Some(&(existing_id, last_seen)) = cache.get(key)
                && (now - last_seen).num_seconds() < ttl_secs
            {
                return Ok(DispatchReport {
                    notif_id: existing_id,
                    deduplicated: true,
                    buffered_for_digest: false,
                    delivered_channel: None,
                    attempts: Vec::new(),
                    total_latency_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
                });
            }
            cache.insert(key.clone(), (alert.notif_id, now));
        }

        // 2. P3 (always) or non-bypass P2 during quiet hours -> buffer into digest table.
        let suppress_to_digest = alert.severity == AlertSeverity::P3
            || (is_quiet_hours && !alert.bypass_quiet_hours && alert.severity != AlertSeverity::P0);
        if suppress_to_digest {
            let bucket = if is_quiet_hours {
                "MORNING_DEFERRED"
            } else {
                "WEEKLY_DIGEST"
            };
            let record = NotificationRecord {
                notif_id: alert.notif_id,
                event_code: alert.event_code.clone(),
                source_component: alert.source_component.clone(),
                severity: alert.severity,
                group_key: alert.dedup_key.clone(),
                bypass_quiet_hours: alert.bypass_quiet_hours,
                title_redacted: alert.title.clone(),
                body_md_redacted: alert.body.clone(),
                state: NotificationState::SuppressedQuiet,
                coalesced_count: 1,
                escalation_repeats: 0,
                next_escalation_at: None,
                acked_at: None,
                acked_by: None,
                emitted_at: now,
                muted: false,
                broker_channel: map_plain_broker_channel(&alert.source_component),
            };
            self.store.upsert_notification(&record).await?;
            self.store.enqueue_digest(alert.notif_id, bucket).await?;
            return Ok(DispatchReport {
                notif_id: alert.notif_id,
                deduplicated: false,
                buffered_for_digest: true,
                delivered_channel: None,
                attempts: Vec::new(),
                total_latency_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
            });
        }

        // 3. Direct-fire ordered failover cascade (`Telegram -> PwaPush -> Ntfy -> EmailSmtp`).
        let mut attempts = Vec::new();
        let mut delivered_channel = None;

        for (idx, adapter) in self.channels.iter().enumerate() {
            let is_failover = idx > 0;
            let timeout = if is_failover {
                self.config.backup_timeout
            } else {
                self.config.primary_timeout
            };
            let attempt_start = Instant::now();
            let outcome = tokio::time::timeout(timeout, adapter.deliver(&alert, timeout)).await;
            let latency_ms = i32::try_from(attempt_start.elapsed().as_millis()).unwrap_or(i32::MAX);

            let (status, provider_msg_id, error_redacted) = match outcome {
                Ok(Ok(msg_id)) => (DeliveryStatus::Sent, msg_id, None),
                Ok(Err(err)) => (
                    err.status(),
                    None,
                    Some(SecretScrubber::scrub(&err.to_string())),
                ),
                Err(_) => (
                    DeliveryStatus::Timeout,
                    None,
                    Some(SecretScrubber::scrub("channel delivery timeout exceeded")),
                ),
            };

            let attempt_rec = DeliveryAttemptRecord {
                delivery_id: Uuid::now_v7(),
                notif_id: alert.notif_id,
                channel: adapter.channel(),
                attempt: i16::try_from(idx + 1).unwrap_or(1),
                is_failover,
                status,
                provider_msg_id,
                latency_ms,
                error_redacted,
                sent_at: Utc::now(),
            };
            attempts.push(attempt_rec);

            if status == DeliveryStatus::Sent {
                delivered_channel = Some(adapter.channel());
                metrics::counter!(
                    "alerts_delivered_total",
                    "severity" => alert.severity.as_label(),
                    "channel" => adapter.channel().as_sql()
                )
                .increment(1);
                break;
            }
        }

        let (state, next_escalation_at) = match (delivered_channel.is_some(), alert.severity) {
            (true, AlertSeverity::P0) => (
                NotificationState::Escalating,
                Some(now + ChronoDuration::seconds(self.config.p0_repeat_secs)),
            ),
            (true, _) => (NotificationState::Dispatched, None),
            (false, AlertSeverity::P0) => (
                NotificationState::FailedExhausted,
                Some(now + ChronoDuration::seconds(self.config.p0_repeat_secs)),
            ),
            (false, _) => (NotificationState::FailedExhausted, None),
        };

        let record = NotificationRecord {
            notif_id: alert.notif_id,
            event_code: alert.event_code.clone(),
            source_component: alert.source_component.clone(),
            severity: alert.severity,
            group_key: alert.dedup_key.clone(),
            bypass_quiet_hours: alert.bypass_quiet_hours,
            title_redacted: alert.title.clone(),
            body_md_redacted: alert.body.clone(),
            state,
            coalesced_count: 1,
            escalation_repeats: 0,
            next_escalation_at,
            acked_at: None,
            acked_by: None,
            emitted_at: now,
            muted: false,
            broker_channel: map_plain_broker_channel(&alert.source_component),
        };
        self.store.upsert_notification(&record).await?;
        for att in &attempts {
            self.store.record_delivery(att).await?;
        }

        Ok(DispatchReport {
            notif_id: alert.notif_id,
            deduplicated: false,
            buffered_for_digest: false,
            delivered_channel,
            attempts,
            total_latency_ms: u64::try_from(started.elapsed().as_millis()).unwrap_or(0),
        })
    }

    /// Acknowledge an escalating `P0` alert, halting future `120 s` repeats.
    pub async fn ack(&self, notif_id: Uuid, actor: &str) -> AppResult<bool> {
        self.store
            .ack_notification(notif_id, actor, Utc::now())
            .await
    }

    /// List unacked `P0` alerts due for repeat escalation at `now`.
    pub async fn due_p0_escalations(
        &self,
        now: DateTime<Utc>,
    ) -> AppResult<Vec<NotificationRecord>> {
        self.store.due_p0_escalations(now).await
    }

    /// List notifications matching `filter` (newest first).
    pub async fn list_notifications(
        &self,
        filter: &NotificationFilter,
    ) -> AppResult<Vec<NotificationRecord>> {
        self.store.list_notifications(filter).await
    }

    /// Acknowledge all unread alerts and return the number updated.
    pub async fn ack_all(&self, actor: &str) -> AppResult<u64> {
        self.store.ack_all(actor, Utc::now()).await
    }

    /// Toggle alert mute state (unacked `P0` alerts return `AppError::Conflict`).
    pub async fn set_muted(
        &self,
        notif_id: Uuid,
        muted: bool,
    ) -> AppResult<Option<NotificationRecord>> {
        self.store.set_muted(notif_id, muted).await
    }

    /// List configured notification route rules.
    pub async fn list_routes(&self) -> AppResult<Vec<NotificationRouteRule>> {
        self.store.list_routes().await
    }

    /// Persist or update a notification route rule.
    pub async fn upsert_route(&self, rule: &NotificationRouteRule) -> AppResult<()> {
        self.store.upsert_route(rule).await
    }

    /// List recent channel delivery attempts (newest first).
    pub async fn recent_deliveries(&self, limit: usize) -> AppResult<Vec<DeliveryAttemptRecord>> {
        self.store.recent_deliveries(limit).await
    }

    /// Return ordered configured delivery channels in failover priority order.
    #[must_use]
    pub fn configured_channels(&self) -> Vec<DeliveryChannel> {
        self.channels.iter().map(|c| c.channel()).collect()
    }

    /// Execute a scrubbed synthetic failover verification across configured channels.
    pub async fn test_failover(&self) -> AppResult<DispatchReport> {
        let synthetic = ScrubbedAlert::from_raw(
            "ALERT_FAILOVER_DRILL",
            "API_GATEWAY",
            AlertSeverity::P2,
            None,
            true,
            "Alert delivery failover check",
            "Synthetic verification confirming ordered failover channels are reachable.",
        );
        self.dispatch(synthetic, false).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FailingChannel(DeliveryChannel);

    #[async_trait]
    impl ChannelAdapter for FailingChannel {
        fn channel(&self) -> DeliveryChannel {
            self.0
        }

        async fn deliver(
            &self,
            _alert: &ScrubbedAlert,
            _timeout: Duration,
        ) -> Result<Option<String>, ChannelDeliveryError> {
            Err(ChannelDeliveryError::HttpError("HTTP 500".to_string()))
        }
    }

    struct SucceedingChannel(DeliveryChannel);

    #[async_trait]
    impl ChannelAdapter for SucceedingChannel {
        fn channel(&self) -> DeliveryChannel {
            self.0
        }

        async fn deliver(
            &self,
            alert: &ScrubbedAlert,
            _timeout: Duration,
        ) -> Result<Option<String>, ChannelDeliveryError> {
            Ok(Some(format!("ok-{}", alert.notif_id)))
        }
    }

    #[tokio::test]
    async fn p0_failover_under_5s() {
        let store = Arc::new(InMemoryNotificationStore::default());
        let dispatcher = AlertDispatcher::new(
            store.clone(),
            vec![
                Arc::new(FailingChannel(DeliveryChannel::Telegram)),
                Arc::new(SucceedingChannel(DeliveryChannel::PwaPush)),
                Arc::new(SucceedingChannel(DeliveryChannel::Ntfy)),
                Arc::new(SucceedingChannel(DeliveryChannel::EmailSmtp)),
            ],
            DispatcherConfig::default(),
        );

        // Even during quiet hours, P0 bypasses quiet hours and fails over < 5 s.
        let alert = ScrubbedAlert::from_raw(
            "RMS_MAX_LOSS_BREACH",
            "RMS",
            AlertSeverity::P0,
            None,
            false,
            "Daily max loss reached",
            "Kill switch engaged after drawdown limit breach",
        );
        let report = dispatcher
            .dispatch(alert, true)
            .await
            .expect("p0 dispatch ok");
        assert!(!report.buffered_for_digest);
        assert_eq!(report.delivered_channel, Some(DeliveryChannel::PwaPush));
        assert!(
            report.total_latency_ms < 5_000,
            "failover latency {} ms exceeded 5000 ms",
            report.total_latency_ms
        );
        assert_eq!(report.attempts.len(), 2);
        assert_eq!(report.attempts[0].channel, DeliveryChannel::Telegram);
        assert_eq!(report.attempts[0].status, DeliveryStatus::HttpError);
        assert!(!report.attempts[0].is_failover);
        assert_eq!(report.attempts[1].channel, DeliveryChannel::PwaPush);
        assert_eq!(report.attempts[1].status, DeliveryStatus::Sent);
        assert!(report.attempts[1].is_failover);

        // P0 alert is scheduled for 120 s repeat escalation until acknowledged.
        let due_before = dispatcher
            .due_p0_escalations(Utc::now() + ChronoDuration::seconds(60))
            .await
            .expect("due before");
        assert!(due_before.is_empty());

        let due_after = dispatcher
            .due_p0_escalations(Utc::now() + ChronoDuration::seconds(125))
            .await
            .expect("due after");
        assert_eq!(due_after.len(), 1);

        assert!(dispatcher.ack(report.notif_id, "owner").await.expect("ack"));
        let due_post_ack = dispatcher
            .due_p0_escalations(Utc::now() + ChronoDuration::seconds(125))
            .await
            .expect("post ack");
        assert!(due_post_ack.is_empty());

        // P3 during quiet hours buffers into MORNING_DEFERRED with 0 outbound deliveries.
        let p3 = ScrubbedAlert::from_raw(
            "WORKFLOW_HOLIDAY_DAG_SKIPPED",
            "WORKFLOW",
            AlertSeverity::P3,
            None,
            false,
            "Holiday skipped",
            "Exchange closed",
        );
        let p3_rep = dispatcher.dispatch(p3, true).await.expect("p3 buffered");
        assert!(p3_rep.buffered_for_digest);
        assert!(p3_rep.attempts.is_empty());
        assert_eq!(store.digest_entries().await.len(), 1);
        assert_eq!(
            store.digest_entries().await[0].digest_bucket,
            "MORNING_DEFERRED"
        );
    }
}
