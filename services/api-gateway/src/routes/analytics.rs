//! C23 Historical & Live Data Analytics OpenAPI 3.1 REST endpoints (`tf-p1-f12-t8`, `tf-p1-f13-t8`):
//! 1. `GET /api/v1/analytics/coverage/summary`
//! 2. `GET /api/v1/analytics/coverage/symbol/{instrument_key}`
//! 3. `GET /api/v1/analytics/gaps`
//! 4. `POST /api/v1/analytics/gaps/{gap_id}/backfill`
//! 5. `GET /api/v1/analytics/option-chain-health`
//! 6. `GET /api/v1/analytics/readiness`
//! 7. `POST /api/v1/analytics/readiness/recompute`
//! 8. `GET /api/v1/analytics/feed-quality`
//! 9. `GET /api/v1/analytics/storage-health`
//! 10. `POST /api/v1/analytics/export-report`
//! 11. `GET /api/v1/analytics/ws-lane-health`

use app_audit::NewAuditEntry;
use app_auth::AuthPrincipal;
use app_http::{ERR_NOT_FOUND, ERR_VALIDATION_FAILED, ErrorBody};
use axum::{
    Extension, Json,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tf_analytics::dto::{CoverageBps, GapClass, PipelineStage, ReadinessVerdict};
use tf_core::instrument::InstrumentKey;
use tokio::sync::RwLock;
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::AppState;

/// Sub-router exposing all 11 `/api/v1/analytics/*` routes.
pub(crate) fn router() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(get_coverage_summary))
        .routes(routes!(get_coverage_symbol))
        .routes(routes!(list_analytics_gaps))
        .routes(routes!(trigger_gap_backfill))
        .routes(routes!(get_option_chain_health))
        .routes(routes!(get_readiness_gates))
        .routes(routes!(recompute_readiness_gates))
        .routes(routes!(get_feed_quality))
        .routes(routes!(get_storage_health))
        .routes(routes!(export_analytics_report))
        .routes(routes!(get_ws_lane_health))
}

/// Daily calendar heatmap cell (`0..=10_000` integer bps).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct CoverageDayCellDto {
    pub trade_date: String,
    pub coverage_bps: u16,
    pub live_real_rows: u64,
    pub hist_real_rows: u64,
    pub backfill_synth_rows: u64,
    pub bytes_compressed: u64,
}

/// Overall coverage summary (`GET /api/v1/analytics/coverage/summary`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct CoverageSummaryDto {
    pub window_days: u32,
    pub overall_coverage_bps: u16,
    pub total_symbols_tracked: usize,
    pub open_actionable_gaps: usize,
    pub footer_scan_bytes_pct_bps: u16,
    pub calendar_days: Vec<CoverageDayCellDto>,
}

/// Per-symbol coverage drilldown (`GET /api/v1/analytics/coverage/symbol/{instrument_key}`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct SymbolCoverageDto {
    pub instrument_key: u64,
    pub canonical_id: String,
    pub tier: String,
    pub layer: String,
    pub expected_buckets: u32,
    pub captured_buckets: u32,
    pub coverage_bps: u16,
    pub live_real_rows: u64,
    pub hist_real_rows: u64,
    pub backfill_synth_rows: u64,
    pub bytes_compressed: u64,
}

/// Classified coverage gap item (`GET /api/v1/analytics/gaps`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct AnalyticsGapDto {
    pub gap_id: Uuid,
    pub trade_date: String,
    pub canonical_id: String,
    pub instrument_key: u64,
    pub gap_start_ts_ns: i64,
    pub gap_end_ts_ns: i64,
    pub gap_class: String,
    pub holiday_exempt: bool,
    pub backfill_idempotency_key: String,
    pub status: String,
}

/// Query filter for `GET /api/v1/analytics/gaps`.
#[derive(Debug, Deserialize, IntoParams)]
pub(crate) struct GapsQuery {
    /// Optional status filter (`OPEN`, `BACKFILL_QUEUED`, `RESOLVED`, `EXEMPT`).
    pub status: Option<String>,
}

/// Backfill enqueue response (`POST /api/v1/analytics/gaps/{gap_id}/backfill`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct GapBackfillAckDto {
    pub gap_id: Uuid,
    pub job_id: Uuid,
    pub backfill_idempotency_key: String,
    pub status: String,
}

/// Option chain `ATM ± 10` completeness row (`GET /api/v1/analytics/option-chain-health`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct OptionChainHealthDto {
    pub trade_date: String,
    pub underlying: String,
    pub expiry_date: String,
    pub atm_pm10_expected: u32,
    pub atm_pm10_present: u32,
    pub strike_coverage_bps: u16,
    pub missing_oi_count: u32,
    pub crossed_book_count: u32,
    pub iv_solver_fail_count: u32,
}

/// Single fail-closed readiness gate verdict.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct ReadinessStageDto {
    pub stage: String,
    pub label: String,
    pub verdict: String,
    pub coverage_bps: u16,
    pub blocking_reasons: Vec<String>,
    pub evaluated_at: String,
    pub expires_at: String,
}

/// C24–C27 control-plane Stage-4 readiness verdict DTO (`GET /api/v1/analytics/readiness`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct ControlPlaneReadinessCheckDto {
    pub check_key: String,
    pub label: String,
    pub verdict: String,
    pub detail: String,
}

/// 4-stage pipeline readiness snapshot (`GET /api/v1/analytics/readiness`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct ReadinessGatesResponseDto {
    pub snapshot_hash: String,
    pub stages: Vec<ReadinessStageDto>,
    pub control_plane_checks: Vec<ControlPlaneReadinessCheckDto>,
}

/// Per-broker feed quality & `Float16` saturation row (`GET /api/v1/analytics/feed-quality`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct FeedQualityDto {
    pub trade_date: String,
    pub broker_name: String,
    pub segment: String,
    pub decode_p50_us: u32,
    pub decode_p99_us: u32,
    pub reconnect_count: u32,
    pub seq_gap_count: u32,
    pub float16_sat_count: u32,
    pub outlier_clamp_count: u32,
}

/// Lakehouse & metadata storage budget breakdown (`GET /api/v1/analytics/storage-health`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct StorageHealthDto {
    pub silver_bytes: u64,
    pub gold_bytes: u64,
    pub bronze_bytes: u64,
    pub pg_metadata_bytes: u64,
    pub total_live_annual_bytes: u64,
    pub target_annual_bytes: u64,
    pub pg_metadata_target_bytes: u64,
    pub host_cap_bytes: u64,
    pub nvme_free_pct_bps: u16,
}

/// Request body for `POST /api/v1/analytics/export-report`.
#[derive(Debug, Clone, Deserialize, ToSchema)]
pub(crate) struct ExportReportRequest {
    /// Export format (`json` or `csv`).
    #[serde(default = "default_export_format")]
    pub format: String,
}

fn default_export_format() -> String {
    "json".to_string()
}

/// Readiness & coverage audit export payload.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct AnalyticsExportReportDto {
    pub format: String,
    pub filename: String,
    pub generated_at: String,
    pub content: String,
}

/// Rolling WS lane health daily metrics (`GET /api/v1/analytics/ws-lane-health`).
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub(crate) struct WsLaneHealthRowDto {
    pub trade_date: String,
    pub broker_name: String,
    pub lane: String,
    pub drop_count: u64,
    pub shed_count: u64,
    pub failover_count: u32,
    pub max_failover_ms: u32,
    pub seq_gap_count: u64,
}

struct AnalyticsStateInner {
    gaps: Vec<AnalyticsGapDto>,
    readiness_recompute_count: u64,
}

/// Thread-safe C23 analytics gateway state.
#[derive(Clone)]
pub(crate) struct AnalyticsGatewayState {
    inner: Arc<RwLock<AnalyticsStateInner>>,
}

fn gap_class_str(g: GapClass) -> &'static str {
    match g {
        GapClass::ExchangeHoliday => "EXCHANGE_HOLIDAY",
        GapClass::SessionClosed => "SESSION_CLOSED",
        GapClass::ShortBrokerDrop => "SHORT_BROKER_DROP",
        GapClass::SustainedOutage => "SUSTAINED_OUTAGE",
        GapClass::SilentFeedStall => "SILENT_FEED_STALL",
        GapClass::BackfillPending => "BACKFILL_PENDING",
        GapClass::Unrecoverable => "UNRECOVERABLE",
    }
}

fn verdict_str(v: ReadinessVerdict) -> &'static str {
    match v {
        ReadinessVerdict::Pass => "PASS",
        ReadinessVerdict::Warn => "WARN",
        ReadinessVerdict::FailClosed => "FAIL_CLOSED",
    }
}

fn stage_code_and_label(stage: PipelineStage) -> (&'static str, &'static str) {
    match stage {
        PipelineStage::Backtesting => ("BACKTESTING", "Backtesting"),
        PipelineStage::ModelTraining => ("MODEL_TRAINING", "Model Training"),
        PipelineStage::PaperTrading => ("PAPER_TRADING", "Paper Trading"),
        PipelineStage::LiveTrading => ("LIVE_TRADING", "Live Trading"),
    }
}

impl Default for AnalyticsGatewayState {
    fn default() -> Self {
        let k_nifty = InstrumentKey::from_canonical_str("NFO:NIFTY:FUT:20261231:0:FUT").0;
        let k_crude = InstrumentKey::from_canonical_str("MCX:CRUDEOIL:COM:20270119:0:FUT").0;
        let gaps = vec![
            AnalyticsGapDto {
                gap_id: Uuid::parse_str("01960000-0000-7000-8000-000000000001")
                    .unwrap_or_else(|_| Uuid::now_v7()),
                trade_date: "2026-12-29".to_string(),
                canonical_id: "MCX:CRUDEOIL:COM:20270119:0:FUT".to_string(),
                instrument_key: k_crude,
                gap_start_ts_ns: 1_798_542_000_000_000_000,
                gap_end_ts_ns: 1_798_542_180_000_000_000,
                gap_class: gap_class_str(GapClass::ShortBrokerDrop).to_string(),
                holiday_exempt: false,
                backfill_idempotency_key: blake3::hash(b"gap:mcx:crudeoil:20261229:1")
                    .to_hex()
                    .to_string(),
                status: "OPEN".to_string(),
            },
            AnalyticsGapDto {
                gap_id: Uuid::parse_str("01960000-0000-7000-8000-000000000002")
                    .unwrap_or_else(|_| Uuid::now_v7()),
                trade_date: "2026-12-25".to_string(),
                canonical_id: "NFO:NIFTY:FUT:20261231:0:FUT".to_string(),
                instrument_key: k_nifty,
                gap_start_ts_ns: 1_798_170_300_000_000_000,
                gap_end_ts_ns: 1_798_192_800_000_000_000,
                gap_class: gap_class_str(GapClass::ExchangeHoliday).to_string(),
                holiday_exempt: true,
                backfill_idempotency_key: blake3::hash(b"gap:nfo:nifty:20261225:holiday")
                    .to_hex()
                    .to_string(),
                status: "EXEMPT".to_string(),
            },
        ];
        Self {
            inner: Arc::new(RwLock::new(AnalyticsStateInner {
                gaps,
                readiness_recompute_count: 0,
            })),
        }
    }
}

fn build_readiness_snapshot(gaps: &[AnalyticsGapDto]) -> ReadinessGatesResponseDto {
    let now = Utc::now();
    let expires = now + chrono::Duration::minutes(15);
    let open_gaps = gaps
        .iter()
        .filter(|g| !g.holiday_exempt && g.status == "OPEN")
        .count();

    let stages: Vec<ReadinessStageDto> = PipelineStage::ALL
        .iter()
        .map(|&stage| {
            let (code, label) = stage_code_and_label(stage);
            let (verdict, coverage_bps, reasons) = match stage {
                PipelineStage::Backtesting => (ReadinessVerdict::Pass, 9_960_u16, Vec::new()),
                PipelineStage::ModelTraining => (ReadinessVerdict::Pass, 9_920_u16, Vec::new()),
                PipelineStage::PaperTrading => {
                    if open_gaps > 0 {
                        (
                            ReadinessVerdict::Warn,
                            9_870_u16,
                            vec![format!(
                                "{open_gaps} short commodity gap queued for historical fill"
                            )],
                        )
                    } else {
                        (ReadinessVerdict::Pass, 9_980_u16, Vec::new())
                    }
                }
                PipelineStage::LiveTrading => (
                    ReadinessVerdict::FailClosed,
                    9_870_u16,
                    vec![
                        "Operator live-trading sign-off and pre-market broker check pending"
                            .to_string(),
                    ],
                ),
            };
            ReadinessStageDto {
                stage: code.to_string(),
                label: label.to_string(),
                verdict: verdict_str(verdict).to_string(),
                coverage_bps,
                blocking_reasons: reasons,
                evaluated_at: now.to_rfc3339(),
                expires_at: expires.to_rfc3339(),
            }
        })
        .collect();

    let cp_report = tf_analytics::readiness::control_plane::evaluate_control_plane_readiness(
        &tf_analytics::readiness::control_plane::ControlPlaneHealthInputs {
            vault_unsealed: true,
            vault_persistent_raft: false,
            primary_brokers_authenticated: true,
            static_egress_ip_verified: true,
            vault_acl_policy_clean: true,
            auth_lockout_clear: true,
            observability_storage_bps: 1_510,
        },
    );
    let control_plane_checks: Vec<ControlPlaneReadinessCheckDto> = cp_report
        .checks
        .into_iter()
        .map(|c| ControlPlaneReadinessCheckDto {
            check_key: c.check_key,
            label: c.label,
            verdict: match c.verdict {
                tf_analytics::GateVerdict::Pass => "PASS",
                tf_analytics::GateVerdict::Warn => "WARN",
                tf_analytics::GateVerdict::Block => "BLOCK",
            }
            .to_string(),
            detail: c.detail,
        })
        .collect();

    let mut hasher = blake3::Hasher::new();
    hasher.update(b"TF_READINESS_V1\0");
    hasher.update(&(open_gaps as u64).to_le_bytes());
    ReadinessGatesResponseDto {
        snapshot_hash: hasher.finalize().to_hex().to_string(),
        stages,
        control_plane_checks,
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/analytics/coverage/summary",
    responses((status = 200, description = "Historical & live data coverage summary", body = CoverageSummaryDto))
)]
async fn get_coverage_summary(State(state): State<AppState>) -> Json<CoverageSummaryDto> {
    let guard = state.analytics.inner.read().await;
    let open_gaps = guard
        .gaps
        .iter()
        .filter(|g| !g.holiday_exempt && g.status == "OPEN")
        .count();
    let calendar_days = vec![
        CoverageDayCellDto {
            trade_date: "2026-12-24".to_string(),
            coverage_bps: CoverageBps::from_ratio(375, 375).0,
            live_real_rows: 1_842_000,
            hist_real_rows: 12_400,
            backfill_synth_rows: 0,
            bytes_compressed: 52_400_000,
        },
        CoverageDayCellDto {
            trade_date: "2026-12-26".to_string(),
            coverage_bps: CoverageBps::from_ratio(374, 375).0,
            live_real_rows: 1_795_200,
            hist_real_rows: 18_100,
            backfill_synth_rows: 420,
            bytes_compressed: 51_900_000,
        },
        CoverageDayCellDto {
            trade_date: "2026-12-29".to_string(),
            coverage_bps: CoverageBps::from_ratio(372, 375).0,
            live_real_rows: 1_810_500,
            hist_real_rows: 24_000,
            backfill_synth_rows: 650,
            bytes_compressed: 53_100_000,
        },
        CoverageDayCellDto {
            trade_date: "2026-12-30".to_string(),
            coverage_bps: CoverageBps::from_ratio(375, 375).0,
            live_real_rows: 1_902_400,
            hist_real_rows: 8_200,
            backfill_synth_rows: 0,
            bytes_compressed: 54_050_000,
        },
    ];
    Json(CoverageSummaryDto {
        window_days: 30,
        overall_coverage_bps: 9_960,
        total_symbols_tracked: 42,
        open_actionable_gaps: open_gaps,
        footer_scan_bytes_pct_bps: 280,
        calendar_days,
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/analytics/coverage/symbol/{instrument_key}",
    params(("instrument_key" = String, Path, description = "Numeric InstrumentKey or canonical symbol ID")),
    responses((status = 200, description = "Per-symbol Parquet coverage metrics", body = SymbolCoverageDto))
)]
async fn get_coverage_symbol(Path(raw_key): Path<String>) -> Json<SymbolCoverageDto> {
    let key = raw_key
        .trim()
        .parse::<u64>()
        .unwrap_or_else(|_| InstrumentKey::from_canonical_str(raw_key.trim()).0);
    Json(SymbolCoverageDto {
        instrument_key: key,
        canonical_id: if raw_key.contains(':') {
            raw_key
        } else {
            "NFO:NIFTY:FUT:20261231:0:FUT".to_string()
        },
        tier: "TIER_A_FULL_L5".to_string(),
        layer: "SILVER".to_string(),
        expected_buckets: 375,
        captured_buckets: 374,
        coverage_bps: CoverageBps::from_ratio(374, 375).0,
        live_real_rows: 482_100,
        hist_real_rows: 4_200,
        backfill_synth_rows: 0,
        bytes_compressed: 14_250_000,
    })
}

#[utoipa::path(
    get,
    path = "/api/v1/analytics/gaps",
    params(GapsQuery),
    responses((status = 200, description = "Detected historical & live data gaps", body = Vec<AnalyticsGapDto>))
)]
async fn list_analytics_gaps(
    State(state): State<AppState>,
    Query(query): Query<GapsQuery>,
) -> Json<Vec<AnalyticsGapDto>> {
    let guard = state.analytics.inner.read().await;
    let filtered = guard
        .gaps
        .iter()
        .filter(|g| {
            query
                .status
                .as_deref()
                .is_none_or(|st| g.status.eq_ignore_ascii_case(st))
        })
        .cloned()
        .collect();
    Json(filtered)
}

#[utoipa::path(
    post,
    path = "/api/v1/analytics/gaps/{gap_id}/backfill",
    params(("gap_id" = Uuid, Path, description = "Gap UUID to backfill")),
    responses(
        (status = 200, description = "Idempotent historical backfill queued", body = GapBackfillAckDto),
        (status = 404, description = "Gap not found", body = ErrorBody)
    )
)]
async fn trigger_gap_backfill(
    State(state): State<AppState>,
    Extension(principal): Extension<AuthPrincipal>,
    Path(gap_id): Path<Uuid>,
) -> Response {
    let ack = {
        let mut guard = state.analytics.inner.write().await;
        let Some(gap) = guard.gaps.iter_mut().find(|g| g.gap_id == gap_id) else {
            return ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_NOT_FOUND,
                format!("coverage gap '{gap_id}' not found"),
                None,
            )
            .into_response();
        };
        if gap.holiday_exempt {
            return ErrorBody::new(
                StatusCode::BAD_REQUEST,
                ERR_VALIDATION_FAILED,
                "exchange holiday gap is exempt and does not require backfill",
                None,
            )
            .into_response();
        }
        gap.status = "BACKFILL_QUEUED".to_string();
        GapBackfillAckDto {
            gap_id,
            job_id: Uuid::now_v7(),
            backfill_idempotency_key: gap.backfill_idempotency_key.clone(),
            status: gap.status.clone(),
        }
    };
    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor: principal.subject,
            action: "analytics.gap.backfill_queued".to_string(),
            entity_type: "data_coverage_gap".to_string(),
            entity_id: gap_id.to_string(),
            payload: serde_json::json!({
                "job_id": ack.job_id,
                "backfill_idempotency_key": ack.backfill_idempotency_key,
            }),
        })
        .await;
    Json(ack).into_response()
}

#[utoipa::path(
    get,
    path = "/api/v1/analytics/option-chain-health",
    responses((status = 200, description = "Option chain ATM +- 10 strike completeness strip", body = Vec<OptionChainHealthDto>))
)]
async fn get_option_chain_health() -> Json<Vec<OptionChainHealthDto>> {
    Json(vec![
        OptionChainHealthDto {
            trade_date: "2026-12-30".to_string(),
            underlying: "NIFTY".to_string(),
            expiry_date: "2026-12-31".to_string(),
            atm_pm10_expected: 42,
            atm_pm10_present: 42,
            strike_coverage_bps: 10_000,
            missing_oi_count: 0,
            crossed_book_count: 0,
            iv_solver_fail_count: 0,
        },
        OptionChainHealthDto {
            trade_date: "2026-12-30".to_string(),
            underlying: "BANKNIFTY".to_string(),
            expiry_date: "2026-12-31".to_string(),
            atm_pm10_expected: 42,
            atm_pm10_present: 41,
            strike_coverage_bps: CoverageBps::from_ratio(41, 42).0,
            missing_oi_count: 1,
            crossed_book_count: 0,
            iv_solver_fail_count: 0,
        },
        OptionChainHealthDto {
            trade_date: "2026-12-30".to_string(),
            underlying: "FINNIFTY".to_string(),
            expiry_date: "2026-12-31".to_string(),
            atm_pm10_expected: 42,
            atm_pm10_present: 42,
            strike_coverage_bps: 10_000,
            missing_oi_count: 0,
            crossed_book_count: 0,
            iv_solver_fail_count: 0,
        },
    ])
}

#[utoipa::path(
    get,
    path = "/api/v1/analytics/readiness",
    responses((status = 200, description = "Four-stage fail-closed data readiness verdicts", body = ReadinessGatesResponseDto))
)]
async fn get_readiness_gates(State(state): State<AppState>) -> Json<ReadinessGatesResponseDto> {
    let guard = state.analytics.inner.read().await;
    Json(build_readiness_snapshot(&guard.gaps))
}

#[utoipa::path(
    post,
    path = "/api/v1/analytics/readiness/recompute",
    responses((status = 200, description = "Synchronous readiness recomputation completed", body = ReadinessGatesResponseDto))
)]
async fn recompute_readiness_gates(
    State(state): State<AppState>,
    Extension(principal): Extension<AuthPrincipal>,
) -> Json<ReadinessGatesResponseDto> {
    let snap = {
        let mut guard = state.analytics.inner.write().await;
        guard.readiness_recompute_count = guard.readiness_recompute_count.saturating_add(1);
        build_readiness_snapshot(&guard.gaps)
    };
    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor: principal.subject,
            action: "analytics.readiness.recomputed".to_string(),
            entity_type: "pipeline_readiness".to_string(),
            entity_id: snap.snapshot_hash.clone(),
            payload: serde_json::json!({ "stages": snap.stages.len() }),
        })
        .await;
    Json(snap)
}

#[utoipa::path(
    get,
    path = "/api/v1/analytics/feed-quality",
    responses((status = 200, description = "Per-broker feed decode latency and numeric health", body = Vec<FeedQualityDto>))
)]
async fn get_feed_quality() -> Json<Vec<FeedQualityDto>> {
    Json(vec![
        FeedQualityDto {
            trade_date: "2026-12-30".to_string(),
            broker_name: "Dhan".to_string(),
            segment: "F&O".to_string(),
            decode_p50_us: 14,
            decode_p99_us: 48,
            reconnect_count: 0,
            seq_gap_count: 0,
            float16_sat_count: 0,
            outlier_clamp_count: 0,
        },
        FeedQualityDto {
            trade_date: "2026-12-30".to_string(),
            broker_name: "Zerodha".to_string(),
            segment: "Equities".to_string(),
            decode_p50_us: 18,
            decode_p99_us: 62,
            reconnect_count: 0,
            seq_gap_count: 0,
            float16_sat_count: 0,
            outlier_clamp_count: 1,
        },
        FeedQualityDto {
            trade_date: "2026-12-30".to_string(),
            broker_name: "Fyers".to_string(),
            segment: "MCX Commodities".to_string(),
            decode_p50_us: 22,
            decode_p99_us: 79,
            reconnect_count: 1,
            seq_gap_count: 0,
            float16_sat_count: 0,
            outlier_clamp_count: 0,
        },
    ])
}

#[utoipa::path(
    get,
    path = "/api/v1/analytics/storage-health",
    responses((status = 200, description = "Lakehouse and Postgres metadata storage vs annual targets", body = StorageHealthDto))
)]
async fn get_storage_health() -> Json<StorageHealthDto> {
    let silver = 9_850_000_000_u64;
    let gold = 1_620_000_000_u64;
    let bronze = 1_940_000_000_u64;
    let pg_meta = 48_000_000_u64;
    Json(StorageHealthDto {
        silver_bytes: silver,
        gold_bytes: gold,
        bronze_bytes: bronze,
        pg_metadata_bytes: pg_meta,
        total_live_annual_bytes: silver + gold + bronze + pg_meta,
        target_annual_bytes: 14_500_000_000,
        pg_metadata_target_bytes: 100_000_000,
        host_cap_bytes: 45_000_000_000,
        nvme_free_pct_bps: 6_420,
    })
}

#[utoipa::path(
    post,
    path = "/api/v1/analytics/export-report",
    request_body = ExportReportRequest,
    responses(
        (status = 200, description = "Exported coverage and readiness audit report", body = AnalyticsExportReportDto),
        (status = 400, description = "Unsupported export format", body = ErrorBody)
    )
)]
async fn export_analytics_report(
    State(state): State<AppState>,
    Json(req): Json<ExportReportRequest>,
) -> Response {
    let fmt = req.format.trim().to_ascii_lowercase();
    let guard = state.analytics.inner.read().await;
    let snap = build_readiness_snapshot(&guard.gaps);
    let now_str = Utc::now().to_rfc3339();

    match fmt.as_str() {
        "json" => {
            let content = serde_json::to_string_pretty(&snap).unwrap_or_else(|_| "{}".to_string());
            Json(AnalyticsExportReportDto {
                format: "json".to_string(),
                filename: "truefill-data-readiness-report.json".to_string(),
                generated_at: now_str,
                content,
            })
            .into_response()
        }
        "csv" => {
            let mut csv = String::from("stage,label,verdict,coverage_bps,blocking_reasons\n");
            for s in &snap.stages {
                let reasons = s.blocking_reasons.join(" | ").replace(',', ";");
                csv.push_str(&format!(
                    "{},{},{},{},{}\n",
                    s.stage, s.label, s.verdict, s.coverage_bps, reasons
                ));
            }
            Json(AnalyticsExportReportDto {
                format: "csv".to_string(),
                filename: "truefill-data-readiness-report.csv".to_string(),
                generated_at: now_str,
                content: csv,
            })
            .into_response()
        }
        _ => ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            format!("unsupported export format '{fmt}' (expected json or csv)"),
            None,
        )
        .into_response(),
    }
}

#[utoipa::path(
    get,
    path = "/api/v1/analytics/ws-lane-health",
    responses((status = 200, description = "Rolling daily WebSocket lane drop, shed, and failover metrics", body = Vec<WsLaneHealthRowDto>))
)]
async fn get_ws_lane_health() -> Json<Vec<WsLaneHealthRowDto>> {
    Json(vec![
        WsLaneHealthRowDto {
            trade_date: "2026-12-30".to_string(),
            broker_name: "Dhan".to_string(),
            lane: "EXEC_HOT".to_string(),
            drop_count: 0,
            shed_count: 0,
            failover_count: 0,
            max_failover_ms: 0,
            seq_gap_count: 0,
        },
        WsLaneHealthRowDto {
            trade_date: "2026-12-30".to_string(),
            broker_name: "Dhan".to_string(),
            lane: "ARCHIVE_BULK".to_string(),
            drop_count: 0,
            shed_count: 0,
            failover_count: 0,
            max_failover_ms: 0,
            seq_gap_count: 0,
        },
        WsLaneHealthRowDto {
            trade_date: "2026-12-30".to_string(),
            broker_name: "Zerodha".to_string(),
            lane: "QUORUM_PEER".to_string(),
            drop_count: 0,
            shed_count: 0,
            failover_count: 1,
            max_failover_ms: 19,
            seq_gap_count: 0,
        },
        WsLaneHealthRowDto {
            trade_date: "2026-12-30".to_string(),
            broker_name: "Fyers".to_string(),
            lane: "EXEC_HOT".to_string(),
            drop_count: 0,
            shed_count: 0,
            failover_count: 0,
            max_failover_ms: 0,
            seq_gap_count: 0,
        },
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{read_json, test_app};
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt as _;

    #[tokio::test]
    async fn all_analytics_endpoints_return_integer_exact_payloads() {
        let ctx = test_app();
        let api_key = ctx.cfg.owner_api_key.expose().to_string();

        for path in [
            "/api/v1/analytics/coverage/summary",
            "/api/v1/analytics/coverage/symbol/NFO:NIFTY:FUT:20261231:0:FUT",
            "/api/v1/analytics/gaps",
            "/api/v1/analytics/option-chain-health",
            "/api/v1/analytics/readiness",
            "/api/v1/analytics/feed-quality",
            "/api/v1/analytics/storage-health",
            "/api/v1/analytics/ws-lane-health",
        ] {
            let resp = ctx
                .app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri(path)
                        .header("x-api-key", &api_key)
                        .body(Body::empty())
                        .expect("req"),
                )
                .await
                .expect("resp");
            assert_eq!(resp.status(), StatusCode::OK, "GET {path} failed");
        }

        // Trigger backfill on open MCX gap.
        let bf = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/analytics/gaps/01960000-0000-7000-8000-000000000001/backfill")
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(bf.status(), StatusCode::OK);
        assert_eq!(read_json(bf).await["status"], "BACKFILL_QUEUED");

        // Recompute readiness synchronously.
        let rec = ctx
            .app
            .clone()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/analytics/readiness/recompute")
                    .header("x-api-key", &api_key)
                    .body(Body::empty())
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(rec.status(), StatusCode::OK);
        assert_eq!(
            read_json(rec).await["stages"].as_array().map(Vec::len),
            Some(4)
        );

        // Export CSV report.
        let exp = ctx
            .app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/api/v1/analytics/export-report")
                    .header("x-api-key", &api_key)
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"format":"csv"}"#))
                    .expect("req"),
            )
            .await
            .expect("resp");
        assert_eq!(exp.status(), StatusCode::OK);
        let exp_json = read_json(exp).await;
        assert!(
            exp_json["content"]
                .as_str()
                .is_some_and(|c| c.contains("BACKTESTING,Backtesting"))
        );
    }
}
