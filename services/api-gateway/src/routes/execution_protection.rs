//! OMS/Alerting Execution-Protection Read-Only APIs & P0–P2 Alert Mapping (`tf-p2-f12-t8`, `ARCH-06`):
//! - `GET /api/v1/oms/execution-protection`
//! - `GET /api/v1/oms/incidents`
//!
//! Strictly read-only HTTP surface so emergency actions remain routed exclusively through
//! authenticated kill/approval endpoints. Maps execution-protection anomalies cleanly into
//! alerts:
//! - `P0`: Disaster SL-L failure / orphan hedge timeout / external cloud dead-man warning
//! - `P1`: `OTR 35:1` hard trip / slippage circuit breaker / consecutive rejects / `NTP > 1_000 ms`
//! - `P2`: `OTR 25:1` warning / `NTP > 250 ms` / chase Step 2 escalation.

use std::sync::{Arc, RwLock};

use app_notify::dispatcher::{AlertDispatcher, AlertSeverity, ScrubbedAlert};
use app_notify::scrubber::SecretScrubber;
use axum::{
    Json,
    extract::{FromRef, Query, State},
    http::StatusCode,
    response::IntoResponse,
};
use serde::{Deserialize, Serialize};
use tf_core::BrokerId;
use tf_governance::cloud_deadman::{CloudDeadmanTracker, DeadmanLivenessStatus};
use tf_oms::disaster_sl::{DisasterSlLink, DisasterSlRegistry};
use tf_oms::mpp_collar::MppCollarConfig;
use tf_oms::otr_brake::{OtrBrake, OtrGuardStatus};
use tf_oms::slippage_breaker::{
    ExecutionIncidentKind, ExecutionIncidentRecord, IncidentSeverity, SlippageCircuitBreaker,
};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};

/// Canonical execution-protection trigger mapped onto `P0..=P2` alerts (`tf-p2-f12-t8`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ProtectionAlertEvent {
    /// Exchange-resident Disaster SL-L attachment or sync failure (`P0`).
    DisasterSlFailure,
    /// Multi-leg orphan hedge exceeded `3_000 ms` unwind SLA (`P0`).
    OrphanHedgeTimeout,
    /// External cloud dead-man missed heartbeats > 180 s (`P0`).
    ExternalDeadmanBlackout,
    /// SEBI `OTR 35:1` hard brake tripped (`P1`).
    Otr35HardTrip,
    /// Realized slippage `2.5x` median or `3` consecutive rejects tripped (`P1`).
    SlippageBreakerTrip,
    /// Host NTP clock skew exceeded `1_000 ms` (`P1`).
    NtpSkewBlock1000Ms,
    /// SEBI `OTR 25:1` warning reached (`P2`).
    Otr25Warning,
    /// Host NTP clock skew exceeded `250 ms` (`P2`).
    NtpSkewWarn250Ms,
    /// Partial-fill chase ladder escalated to Step 2 (`P2`).
    ChaseStep2Escalation,
}

/// Deterministic alerting severity mapping (`P0`, `P1`, `P2`) for every execution-protection event.
#[must_use]
pub const fn map_protection_event_severity(event: ProtectionAlertEvent) -> AlertSeverity {
    match event {
        ProtectionAlertEvent::DisasterSlFailure
        | ProtectionAlertEvent::OrphanHedgeTimeout
        | ProtectionAlertEvent::ExternalDeadmanBlackout => AlertSeverity::P0,
        ProtectionAlertEvent::Otr35HardTrip
        | ProtectionAlertEvent::SlippageBreakerTrip
        | ProtectionAlertEvent::NtpSkewBlock1000Ms => AlertSeverity::P1,
        ProtectionAlertEvent::Otr25Warning
        | ProtectionAlertEvent::NtpSkewWarn250Ms
        | ProtectionAlertEvent::ChaseStep2Escalation => AlertSeverity::P2,
    }
}

/// Convert alerting severity to matching `oms_execution_incident_log` severity.
#[must_use]
pub const fn to_incident_severity(sev: AlertSeverity) -> IncidentSeverity {
    match sev {
        AlertSeverity::P0 => IncidentSeverity::P0,
        AlertSeverity::P1 => IncidentSeverity::P1,
        AlertSeverity::P2 | AlertSeverity::P3 => IncidentSeverity::P2,
    }
}

/// Live in-memory execution-protection state surfaced via `GET /api/v1/oms/execution-protection`
/// and `GET /api/v1/oms/incidents`.
#[derive(Clone)]
pub struct ExecutionProtectionGatewayState {
    /// alert dispatcher receiving mapped `P0`–`P2` alerts.
    pub alert_dispatcher: Arc<AlertDispatcher>,
    /// Active exchange-resident Disaster SL-L registry.
    pub disaster_sl: Arc<RwLock<DisasterSlRegistry>>,
    /// SEBI `OTR 35:1` hard brake & options exemption tracker.
    pub otr_brake: Arc<RwLock<OtrBrake>>,
    /// Realized slippage circuit breaker & scrubbed incident log.
    pub slippage_breaker: Arc<RwLock<SlippageCircuitBreaker>>,
    /// Active MPP collar configuration.
    pub mpp_config: Arc<RwLock<MppCollarConfig>>,
    /// Reconnect barrier state summary (`BARRIER_OPEN`, `DISCONNECTED`, etc.).
    pub reconnect_barrier_state: Arc<RwLock<String>>,
    /// Latest NTP clock skew probe reading in milliseconds.
    pub ntp_skew_ms: Arc<RwLock<i64>>,
    /// External cloud dead-man heartbeat tracker.
    pub cloud_deadman: Arc<RwLock<CloudDeadmanTracker>>,
}

impl ExecutionProtectionGatewayState {
    /// Initialize healthy default execution-protection gateway state.
    #[must_use]
    pub fn new(alert_dispatcher: Arc<AlertDispatcher>) -> Self {
        let now_ns = chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0);
        Self {
            alert_dispatcher,
            disaster_sl: Arc::new(RwLock::new(DisasterSlRegistry::default())),
            otr_brake: Arc::new(RwLock::new(OtrBrake::new())),
            slippage_breaker: Arc::new(RwLock::new(SlippageCircuitBreaker::default())),
            mpp_config: Arc::new(RwLock::new(MppCollarConfig::default())),
            reconnect_barrier_state: Arc::new(RwLock::new("BARRIER_OPEN".to_string())),
            ntp_skew_ms: Arc::new(RwLock::new(12)),
            cloud_deadman: Arc::new(RwLock::new(CloudDeadmanTracker::new(
                "https://deadman.truefill.external/hb",
                now_ns,
            ))),
        }
    }

    /// Record a scrubbed execution-protection incident and dispatch the mapped `P0`–`P2` alert.
    pub async fn record_protection_alert(
        &self,
        event: ProtectionAlertEvent,
        kind: ExecutionIncidentKind,
        broker_id: Option<BrokerId>,
        raw_detail: &str,
    ) -> AlertSeverity {
        let severity = map_protection_event_severity(event);
        let scrubbed = SecretScrubber::scrub(raw_detail);
        let now_ns = chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0);

        if let Ok(mut breaker) = self.slippage_breaker.write() {
            let _ = breaker.push_incident(
                to_incident_severity(severity),
                kind,
                broker_id,
                None,
                scrubbed.as_str(),
                now_ns,
            );
        }

        let alert = ScrubbedAlert::from_raw(
            format!("OMS_EXEC_{event:?}").to_ascii_uppercase(),
            "OMS",
            severity,
            Some(format!("oms:exec:{event:?}")),
            severity == AlertSeverity::P0,
            &format!("Execution protection {:?} ({})", event, severity.as_label()),
            scrubbed.as_str(),
        );
        let _ = self.alert_dispatcher.dispatch(alert, false).await;
        severity
    }
}

/// Active Disaster SL-L link DTO.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct DisasterSlLinkDto {
    /// Owning broker ID (`1=Dhan`, `2=Zerodha`, `3=Fyers`).
    pub broker_id: u8,
    /// Owning strategy ID.
    pub strategy_id: u32,
    /// Instrument key.
    pub instrument_key: u64,
    /// Signed open net position qty.
    pub position_net_qty: i32,
    /// Exchange SL-L qty.
    pub sl_qty: u32,
    /// Stop trigger price (`1e-4` INR).
    pub trigger_price_1e4: i64,
    /// Collared MPP limit price (`1e-4` INR).
    pub limit_price_1e4: i64,
    /// Monotonic `RACE-22` sequence.
    pub sl_resize_seq: u64,
    /// Lifecycle state (`ACTIVE`, `CANCEL_PENDING_BEFORE_EXIT`, etc.).
    pub state: String,
}

impl From<&DisasterSlLink> for DisasterSlLinkDto {
    fn from(link: &DisasterSlLink) -> Self {
        Self {
            broker_id: link.broker_id as u8,
            strategy_id: link.strategy_id,
            instrument_key: link.instrument_key.0,
            position_net_qty: link.position_net_qty,
            sl_qty: link.sl_qty,
            trigger_price_1e4: link.trigger_price.0,
            limit_price_1e4: link.limit_price.0,
            sl_resize_seq: link.sl_resize_seq,
            state: format!("{:?}", link.state).to_ascii_uppercase(),
        }
    }
}

/// Per-instrument OTR 35:1 status DTO.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct OtrGuardSnapshotDto {
    /// Broker ID.
    pub broker_id: u8,
    /// Instrument key.
    pub instrument_key: u64,
    /// Effective OTR ratio ×100 (`3_500` = `35.00:1`).
    pub effective_otr_x100: u64,
    /// Raw OTR ratio ×100 including exempt orders.
    pub raw_otr_x100: u64,
    /// Options `±40% LTP / ±₹20` exemption hits.
    pub options_exempt_hits: u64,
    /// Guard state (`NORMAL`, `WARN_P2`, `HALTED`).
    pub status: String,
}

/// Per-instrument slippage circuit breaker DTO.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct SlippageGuardSnapshotDto {
    /// Broker ID.
    pub broker_id: u8,
    /// Instrument key.
    pub instrument_key: u64,
    /// Rolling median realized slippage in bps.
    pub median_slippage_bps: u32,
    /// Most recent realized slippage in bps.
    pub last_realized_bps: u32,
    /// Consecutive broker rejections.
    pub consecutive_rejects: u16,
    /// True when halted by slippage/reject circuit breaker.
    pub halted: bool,
}

/// MPP collar configuration DTO.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct MppCollarConfigDto {
    /// Default collar in basis points.
    pub default_collar_bps: u32,
    /// Max emergency flatten escalation collar in bps.
    pub max_flatten_collar_bps: u32,
}

/// External cloud dead-man liveness summary DTO.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct CloudDeadmanStatusDto {
    /// Last acknowledged heartbeat sequence.
    pub last_sent_seq: u64,
    /// Last acknowledged timestamp (UTC ns).
    pub last_ack_ts_ns: i64,
    /// Consecutive failed pushes.
    pub consecutive_failures: u32,
    /// Liveness status (`HEALTHY`, `DEGRADED_WARNING`, `BLACKOUT_ALERT_P0`).
    pub liveness: String,
}

/// Combined response for `GET /api/v1/oms/execution-protection`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ExecutionProtectionSnapshotDto {
    /// Active exchange-resident Disaster SL-L links.
    pub disaster_sl_links: Vec<DisasterSlLinkDto>,
    /// Per-instrument SEBI `OTR 35:1` ratios & options exemption counters.
    pub otr_guards: Vec<OtrGuardSnapshotDto>,
    /// Per-instrument slippage & consecutive-reject circuit breakers.
    pub slippage_guards: Vec<SlippageGuardSnapshotDto>,
    /// Active mandatory MPP collar config.
    pub mpp_collar: MppCollarConfigDto,
    /// Current 4-step reconnect barrier stage.
    pub reconnect_barrier_state: String,
    /// Latest NTP clock skew probe measurement in milliseconds.
    pub ntp_skew_ms: i64,
    /// External cloud dead-man heartbeat ack & liveness summary.
    pub cloud_deadman: CloudDeadmanStatusDto,
}

/// Pagination query for `GET /api/v1/oms/incidents`.
#[derive(Debug, Deserialize, IntoParams)]
pub struct IncidentsQuery {
    /// 1-indexed page number (default `1`).
    pub page: Option<usize>,
    /// Rows per page (`1..=100`, default `25`).
    pub per_page: Option<usize>,
    /// Optional severity filter (`P0`, `P1`, `P2`).
    pub severity: Option<String>,
}

/// Redacted execution incident row DTO (`oms_execution_incident_log`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ExecutionIncidentDto {
    /// Deterministic sequence number.
    pub seq: u64,
    /// Severity (`P0`, `P1`, `P2`).
    pub severity: String,
    /// Structured incident kind.
    pub kind: String,
    /// Optional broker ID.
    pub broker_id: Option<u8>,
    /// Optional instrument key.
    pub instrument_key: Option<u64>,
    /// Redacted summary strictly scrubbed via `SecretScrubber`.
    pub summary: String,
    /// Occurrence timestamp (UTC ns).
    pub ts_ns: i64,
}

impl From<&ExecutionIncidentRecord> for ExecutionIncidentDto {
    fn from(r: &ExecutionIncidentRecord) -> Self {
        let double_scrubbed = SecretScrubber::scrub(r.scrubbed_summary.as_str());
        Self {
            seq: r.seq,
            severity: format!("{:?}", r.severity).to_ascii_uppercase(),
            kind: format!("{:?}", r.kind).to_ascii_uppercase(),
            broker_id: r.broker_id.map(|b| b as u8),
            instrument_key: r.instrument_key.map(|k| k.0),
            summary: double_scrubbed.as_str().to_string(),
            ts_ns: r.ts_ns,
        }
    }
}

/// Paginated response for `GET /api/v1/oms/incidents`.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ExecutionIncidentsPageDto {
    /// Paginated scrubbed incident rows (newest first).
    pub items: Vec<ExecutionIncidentDto>,
    /// Current 1-indexed page.
    pub page: usize,
    /// Page size.
    pub per_page: usize,
    /// Total matching rows.
    pub total: usize,
}

/// Build the OpenAPI 3.1 router for `/api/v1/oms/execution-protection` & `/api/v1/oms/incidents`.
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    ExecutionProtectionGatewayState: FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(get_execution_protection))
        .routes(routes!(list_execution_incidents))
}

#[utoipa::path(
    get,
    path = "/api/v1/oms/execution-protection",
    tag = "oms",
    responses(
        (status = 200, description = "Live snapshot of OMS execution-protection guards", body = ExecutionProtectionSnapshotDto)
    )
)]
async fn get_execution_protection(
    State(ep): State<ExecutionProtectionGatewayState>,
) -> impl IntoResponse {
    let disaster_sl_links = ep
        .disaster_sl
        .read()
        .map(|reg| reg.iter().map(DisasterSlLinkDto::from).collect())
        .unwrap_or_default();

    let otr_guards = ep
        .otr_brake
        .read()
        .map(|brake| {
            brake
                .all_counters()
                .map(|((broker_id, inst), c)| OtrGuardSnapshotDto {
                    broker_id,
                    instrument_key: inst.0,
                    effective_otr_x100: c.effective_otr_x100,
                    raw_otr_x100: c.raw_otr_x100,
                    options_exempt_hits: c.options_exempt_hits,
                    status: match c.status {
                        OtrGuardStatus::Normal => "NORMAL".to_string(),
                        OtrGuardStatus::WarnP2 => "WARN_P2".to_string(),
                        OtrGuardStatus::Halted => "HALTED".to_string(),
                    },
                })
                .collect()
        })
        .unwrap_or_default();

    let slippage_guards = ep
        .slippage_breaker
        .read()
        .map(|br| {
            br.all_guards()
                .map(|((broker_id, inst), g)| SlippageGuardSnapshotDto {
                    broker_id,
                    instrument_key: inst.0,
                    median_slippage_bps: g.median_slippage_bps,
                    last_realized_bps: g.last_realized_bps,
                    consecutive_rejects: g.consecutive_rejects,
                    halted: g.halted,
                })
                .collect()
        })
        .unwrap_or_default();

    let mpp = ep.mpp_config.read().map(|c| *c).unwrap_or_default();
    let barrier = ep
        .reconnect_barrier_state
        .read()
        .map(|s| s.clone())
        .unwrap_or_else(|_| "BARRIER_OPEN".to_string());
    let ntp_skew_ms = ep.ntp_skew_ms.read().map(|v| *v).unwrap_or(0);
    let now_ns = chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0);
    let cloud_deadman = ep
        .cloud_deadman
        .read()
        .map(|d| CloudDeadmanStatusDto {
            last_sent_seq: d.last_sent_seq,
            last_ack_ts_ns: d.last_ack_ts_ns,
            consecutive_failures: d.consecutive_failures,
            liveness: match d.evaluate_liveness(now_ns) {
                DeadmanLivenessStatus::Healthy => "HEALTHY".to_string(),
                DeadmanLivenessStatus::DegradedWarning => "DEGRADED_WARNING".to_string(),
                DeadmanLivenessStatus::BlackoutAlertP0 => "BLACKOUT_ALERT_P0".to_string(),
            },
        })
        .unwrap_or(CloudDeadmanStatusDto {
            last_sent_seq: 0,
            last_ack_ts_ns: 0,
            consecutive_failures: 0,
            liveness: "HEALTHY".to_string(),
        });

    (
        StatusCode::OK,
        Json(ExecutionProtectionSnapshotDto {
            disaster_sl_links,
            otr_guards,
            slippage_guards,
            mpp_collar: MppCollarConfigDto {
                default_collar_bps: mpp.default_collar_bps,
                max_flatten_collar_bps: mpp.max_flatten_collar_bps,
            },
            reconnect_barrier_state: barrier,
            ntp_skew_ms,
            cloud_deadman,
        }),
    )
}

#[utoipa::path(
    get,
    path = "/api/v1/oms/incidents",
    tag = "oms",
    params(IncidentsQuery),
    responses(
        (status = 200, description = "Paginated redacted OMS execution incidents", body = ExecutionIncidentsPageDto)
    )
)]
async fn list_execution_incidents(
    State(ep): State<ExecutionProtectionGatewayState>,
    Query(query): Query<IncidentsQuery>,
) -> impl IntoResponse {
    let page = query.page.unwrap_or(1).max(1);
    let per_page = query.per_page.unwrap_or(25).clamp(1, 100);
    let sev_filter = query
        .severity
        .as_deref()
        .map(|s| s.trim().to_ascii_uppercase());

    let mut all: Vec<ExecutionIncidentDto> = ep
        .slippage_breaker
        .read()
        .map(|br| {
            br.incidents()
                .iter()
                .rev()
                .map(ExecutionIncidentDto::from)
                .filter(|dto| sev_filter.as_deref().is_none_or(|f| dto.severity == f))
                .collect()
        })
        .unwrap_or_default();

    let total = all.len();
    let offset = (page - 1).saturating_mul(per_page);
    let items = if offset >= total {
        Vec::new()
    } else {
        let end = (offset + per_page).min(total);
        all.drain(offset..end).collect()
    };

    (
        StatusCode::OK,
        Json(ExecutionIncidentsPageDto {
            items,
            page,
            per_page,
            total,
        }),
    )
}
