//! Closed-Loop RL, DR-OPE & `RACE-24` Policy Rollback OpenAPI 3.1 routes (`tf-p4-f10-t6`,
//! `tf-p4-f10-t7`):
//! - `POST /api/v1/rl/rollback/{policy_id}` (`X-CSRF-Token`, instant `< 100 ms` rollback + `app-audit` + P1 alert + `tf.rl.policy.changed`)
//! - `GET /api/v1/rl/closed-loop/status`
//! - `GET /api/v1/rl/ope-evaluations` (`?algorithm=...&passed_only=...`)
//! - `GET /api/v1/rl/feedback-directives` (`?target_component=...`)

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use app_audit::{AuditStore, NewAuditEntry};
use app_events::{EventPublisher, publish_event};
use app_http::{ERR_NOT_FOUND, ERR_VALIDATION_FAILED, ErrorBody};
use app_notify::scrubber::SecretScrubber;
use app_pools::DbPool;
use axum::{
    Json,
    extract::{FromRef, Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use tf_governance::rl_policy_pin::{
    CertifiedRlPolicy, REQUIRED_PAPER_PROBATION_TRADING_DAYS, RlPolicyRouter,
};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::ml::StreamNotifyFn;
use crate::ml_pg::MlPgRepository;

/// NATS subject emitting P1 rollback alerts.
pub const SUBJECT_RL_POLICY_ROLLBACK: &str = "tf.alerts.p1.rl_policy_rollback";
/// NATS subject broadcasting RL policy promotion/rollback (`API_DESIGN_AND_CONTRACTS.md`).
pub const SUBJECT_RL_POLICY_CHANGED: &str = "tf.rl.policy.changed";

/// Query parameters for `GET /api/v1/rl/ope-evaluations`.
#[derive(Clone, Debug, Default, Deserialize, IntoParams)]
pub struct RlOpeQuery {
    /// Page size (`1..=100`, default `25`).
    pub limit: Option<usize>,
    /// Offset (`>= 0`, default `0`).
    pub offset: Option<usize>,
    /// Optional algorithm filter (`CQL`, `IQL`, `LINUCB`, `THOMPSON`).
    pub algorithm: Option<String>,
    /// Optional filter to include only gate-passing evaluations.
    pub passed_only: Option<bool>,
}

/// Query parameters for `GET /api/v1/rl/feedback-directives`.
#[derive(Clone, Debug, Default, Deserialize, IntoParams)]
pub struct RlDirectivesQuery {
    /// Page size (`1..=100`, default `25`).
    pub limit: Option<usize>,
    /// Offset (`>= 0`, default `0`).
    pub offset: Option<usize>,
    /// Optional target component filter (`STRATEGY_DISCOVERY`, `ML_RUNTIME`, `OMS_SIM_CAL`).
    pub target_component: Option<String>,
}

/// Request payload for `POST /api/v1/rl/rollback/{policy_id}`.
#[derive(Clone, Debug, Default, Serialize, Deserialize, ToSchema)]
pub struct RlRollbackReqDto {
    /// Operator audit justification (`<= 500` chars).
    pub reason: String,
}

/// Response payload for `POST /api/v1/rl/rollback/{policy_id}`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct RlRollbackRespDto {
    /// Prior active policy UUID.
    pub from_policy_id: Uuid,
    /// Newly active rollback target policy UUID.
    pub to_policy_id: Uuid,
    /// Newly active policy hash (64-char hex).
    pub to_policy_hash_hex: String,
    /// Count of open campaigns safely draining on prior pinned policies (`RACE-24`).
    pub draining_open_campaigns: usize,
    /// P1 alert code emitted.
    pub emitted_p1_alert_code: String,
}

/// Rollback target summary returned on `GET /api/v1/rl/closed-loop/status`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct RlRollbackTargetDto {
    /// Certified policy UUID.
    pub policy_id: Uuid,
    /// Human-readable policy label.
    pub label: String,
    /// True iff this is the rule-only safe baseline policy.
    pub is_safe_baseline: bool,
    /// True iff currently serving new entries.
    pub is_active: bool,
}

/// Active replay manifest provenance breakdown.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct ReplayManifestMixDto {
    /// Manifest UUID.
    pub manifest_id: Uuid,
    /// Count of `LIVE` transitions (`10_000 bps` weight).
    pub live_rows: i64,
    /// Count of `PAPER` transitions (`6_500 bps` weight).
    pub paper_rows: i64,
    /// Count of `JOURNAL_CF` counterfactual transitions (`4_000 bps` weight).
    pub counterfactual_rows: i64,
    /// Count of skipped-signal transitions.
    pub skipped_rows: i64,
    /// Skipped fraction in bps (`>= 500` floor).
    pub skipped_fraction_bps: i32,
}

/// Response payload for `GET /api/v1/rl/closed-loop/status`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct ClosedLoopStatusRespDto {
    /// Loop 1 calibration age in hours.
    pub loop1_calibration_age_hours: u32,
    /// Active weighted offline RL replay manifest mix.
    pub active_replay_manifest: ReplayManifestMixDto,
    /// Currently active pinned RL policy UUID for newly opened campaigns.
    pub active_policy_id: Uuid,
    /// Active policy human label.
    pub active_policy_label: String,
    /// Completed clean market rules trading days in Paper probation for active/candidate policy.
    pub paper_probation_trading_days: u16,
    /// Required clean market rules trading days (`20`).
    pub required_probation_days: u16,
    /// True iff active/candidate policy satisfies 20-day zero-P0 probation for Gate-1.
    pub governance_gate1_eligible: bool,
    /// Count of currently open campaigns draining on prior pinned policies (`RACE-24`).
    pub draining_open_campaigns: usize,
    /// Backtest-to-Paper gap in R-multiples (`09.1`).
    #[serde(default)]
    pub backtest_to_paper_gap_r: f64,
    /// Paper-to-Live gap in R-multiples (`09.1`).
    #[serde(default)]
    pub paper_to_live_gap_r: f64,
    /// Last Loop 1 calibration run label (`Sat 06:00 IST`).
    #[serde(default)]
    pub loop1_last_run_ist: String,
    /// Calibration tracking error percentage (`8.4`).
    #[serde(default)]
    pub loop1_error_pct: f64,
    /// True when tail-safe CVaR penalty is enabled during offline learning.
    #[serde(default)]
    pub cvar_tail_penalty_enabled: bool,
    /// Deterministic feature schema digest (64-char hex).
    #[serde(default)]
    pub feature_schema_hash_hex: String,
    /// Certified rollback targets available for instant one-click rollback.
    #[serde(default)]
    pub available_rollback_policies: Vec<RlRollbackTargetDto>,
}

/// One DR-OPE evaluation record returned by `GET /api/v1/rl/ope-evaluations`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct RlOpeEvaluationDto {
    /// Evaluation UUID.
    pub eval_id: Uuid,
    /// Algorithm (`CQL`, `IQL`, `LINUCB`, `THOMPSON`).
    pub algorithm: String,
    /// Point DR-OPE estimate (bps).
    pub dr_ope_estimate_bps: f64,
    /// 95% bootstrap Lower Confidence Bound (bps).
    pub dr_ope_lcb95_bps: f64,
    /// Incumbent baseline OPE (bps).
    pub incumbent_ope_bps: f64,
    /// Expected Calibration Error (`<= 0.04`).
    pub ece_score: f64,
    /// Per-regime delta percentages across all 5 canonical regimes.
    pub regime_deltas_pct: BTreeMap<String, f64>,
    /// Worst per-regime delta percentage.
    pub min_regime_delta_pct: f64,
    /// Final fail-closed gate verdict.
    pub passed_all_gates: bool,
}

/// Paginated response for `GET /api/v1/rl/ope-evaluations`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct RlOpeEvaluationsRespDto {
    /// Total evaluations available matching filters.
    pub total: usize,
    /// Returned page of evaluations.
    pub items: Vec<RlOpeEvaluationDto>,
}

/// One weekly `JournalLearningBrief` directive returned by `GET /api/v1/rl/feedback-directives`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct RlFeedbackDirectiveDto {
    /// Directive UUID.
    pub directive_id: Uuid,
    /// Source verified OPE evaluation UUID.
    pub source_eval_id: Uuid,
    /// Trading week ending date (`YYYY-MM-DD`).
    pub trading_week_end: String,
    /// Target component (`STRATEGY_DISCOVERY`, `ML_RUNTIME`, `OMS_SIM_CAL`).
    pub target_component: String,
    /// Search registry `global_n` before directive application.
    pub global_n_before: i64,
    /// Search registry `global_n` after directive application (`>= global_n_before`).
    pub global_n_after: i64,
    /// Deterministic BLAKE3 digest of structured brief payload.
    pub brief_blake3_hex: String,
    /// Top prior adjustments (`motif -> weight_delta_bps`).
    pub discovery_priors_bps: BTreeMap<String, i32>,
}

/// Paginated response for `GET /api/v1/rl/feedback-directives`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct RlFeedbackDirectivesRespDto {
    /// Total directives available matching filters.
    pub total: usize,
    /// Returned page of directives.
    pub items: Vec<RlFeedbackDirectiveDto>,
}

struct RlClosedLoopInner {
    router: RlPolicyRouter,
    known_policies: Vec<(Uuid, String, bool)>,
    replay_manifest: ReplayManifestMixDto,
    ope_evaluations: Vec<RlOpeEvaluationDto>,
    feedback_directives: Vec<RlFeedbackDirectiveDto>,
}

/// Shared state backing Closed-Loop RL, DR-OPE, and `RACE-24` rollback routes.
#[derive(Clone)]
pub struct RlClosedLoopGatewayState {
    audit: Arc<dyn AuditStore>,
    events: Arc<dyn EventPublisher>,
    db: Option<MlPgRepository>,
    stream_notifier: Option<StreamNotifyFn>,
    inner: Arc<RwLock<RlClosedLoopInner>>,
}

impl RlClosedLoopGatewayState {
    /// Creates deterministic baseline state with certified safe baseline + probation candidate,
    /// seeded DR-OPE evaluation, and weekly `JournalLearningBrief`.
    #[must_use]
    pub fn new(audit: Arc<dyn AuditStore>, events: Arc<dyn EventPublisher>) -> Self {
        let baseline_id = Self::default_baseline_policy_id();
        let candidate_id = Self::default_candidate_policy_id();

        let mut router = RlPolicyRouter::new(CertifiedRlPolicy {
            policy_id: baseline_id,
            policy_hash: [0x10_u8; 32],
            label: "rule-only-safe-baseline-v0".to_owned(),
            is_safe_baseline: true,
            paper_probation_trading_days: REQUIRED_PAPER_PROBATION_TRADING_DAYS,
            probation_p0_incidents: 0,
        });
        router.register_policy(CertifiedRlPolicy {
            policy_id: candidate_id,
            policy_hash: [0x24_u8; 32],
            label: "iql-cvar-policy-v1".to_owned(),
            is_safe_baseline: false,
            paper_probation_trading_days: REQUIRED_PAPER_PROBATION_TRADING_DAYS,
            probation_p0_incidents: 0,
        });
        let _ = router.activate_after_probation(candidate_id);
        let _ = router.open_campaign_pin(
            Uuid::from_u128(0x0195_C000_0000_7000_8000_0000_0000_0001),
            1_000,
        );

        let eval_id = Uuid::from_u128(0x0195_E000_0000_7000_8000_0000_0000_0001);
        let mut regime_deltas = BTreeMap::new();
        regime_deltas.insert("LOW_VOL_RANGE".to_owned(), 8.4);
        regime_deltas.insert("HIGH_VOL_TREND_UP".to_owned(), 12.1);
        regime_deltas.insert("HIGH_VOL_CRASH".to_owned(), 4.2);
        regime_deltas.insert("EVENT_IV_CRUSH".to_owned(), 2.5);
        regime_deltas.insert("EXPIRY_PIN_CHOP".to_owned(), 1.8);

        let mut priors = BTreeMap::new();
        priors.insert("ORB_NIFTY_BREAKOUT".to_owned(), 900);
        priors.insert("LATE_EXPIRY_CHOP".to_owned(), -750);

        let inner = RlClosedLoopInner {
            router,
            known_policies: vec![
                (baseline_id, "Rule-Only Safe Baseline".to_owned(), true),
                (
                    candidate_id,
                    "Tail-Safe Learning Policy v1".to_owned(),
                    false,
                ),
            ],
            replay_manifest: ReplayManifestMixDto {
                manifest_id: Uuid::from_u128(0x0195_A000_0000_7000_8000_0000_0000_0001),
                live_rows: 420,
                paper_rows: 1_280,
                counterfactual_rows: 640,
                skipped_rows: 310,
                skipped_fraction_bps: 1_324,
            },
            ope_evaluations: vec![RlOpeEvaluationDto {
                eval_id,
                algorithm: "IQL".to_owned(),
                dr_ope_estimate_bps: 68.4,
                dr_ope_lcb95_bps: 54.2,
                incumbent_ope_bps: 41.0,
                ece_score: 0.018,
                regime_deltas_pct: regime_deltas,
                min_regime_delta_pct: 1.8,
                passed_all_gates: true,
            }],
            feedback_directives: vec![RlFeedbackDirectiveDto {
                directive_id: Uuid::from_u128(0x0195_F000_0000_7000_8000_0000_0000_0001),
                source_eval_id: eval_id,
                trading_week_end: "2026-12-25".to_owned(),
                target_component: "STRATEGY_DISCOVERY".to_owned(),
                global_n_before: 1_250,
                global_n_after: 1_314,
                brief_blake3_hex: blake3::hash(b"weekly-brief-2026-12-25")
                    .to_hex()
                    .to_string(),
                discovery_priors_bps: priors,
            }],
        };

        Self {
            audit,
            events,
            db: None,
            stream_notifier: None,
            inner: Arc::new(RwLock::new(inner)),
        }
    }

    /// Attach PostgreSQL 17 persistence (`m0023`).
    #[must_use]
    pub fn with_db(mut self, db: DbPool) -> Self {
        self.db = Some(MlPgRepository::new(db));
        self
    }

    /// Attach live `/ws/v1/stream` fan-out closure invoked on policy rollback.
    #[must_use]
    pub fn with_stream_notifier(mut self, notifier: StreamNotifyFn) -> Self {
        self.stream_notifier = Some(notifier);
        self
    }

    /// Hydrate replay manifest, DR-OPE evaluations, and directives from PostgreSQL (`m0023`).
    pub async fn hydrate_from_db(&self) -> Result<(), String> {
        let Some(repo) = self.db.clone() else {
            return Ok(());
        };
        let (manifest, evals, directives) = repo.load_rl_state().await?;
        if let Ok(mut g) = self.inner.write() {
            if let Some(m) = manifest {
                g.replay_manifest = m;
            }
            if !evals.is_empty() {
                g.ope_evaluations = evals;
            }
            if !directives.is_empty() {
                g.feedback_directives = directives;
            }
        }
        Ok(())
    }

    /// Deterministic UUID of the certified safe rule-only baseline policy.
    #[must_use]
    pub const fn default_baseline_policy_id() -> Uuid {
        Uuid::from_u128(0x0195_B000_0000_7000_8000_0000_0000_0001)
    }

    /// Deterministic UUID of the promoted IQL candidate policy.
    #[must_use]
    pub const fn default_candidate_policy_id() -> Uuid {
        Uuid::from_u128(0x0195_B000_0000_7000_8000_0000_0000_0002)
    }
}

/// Mounts the 4 Closed-Loop RL & `RACE-24` rollback routes.
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    RlClosedLoopGatewayState: FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(rollback_rl_policy))
        .routes(routes!(get_closed_loop_status))
        .routes(routes!(get_ope_evaluations))
        .routes(routes!(get_feedback_directives))
}

#[utoipa::path(
    post,
    path = "/api/v1/rl/rollback/{policy_id}",
    tag = "ML",
    params(("policy_id" = Uuid, Path, description = "Target prior certified / safe baseline policy UUID")),
    request_body = RlRollbackReqDto,
    responses(
        (status = 200, description = "Instant rollback applied to new-entry routing", body = RlRollbackRespDto),
        (status = 403, description = "Missing X-CSRF-Token header", body = ErrorBody),
        (status = 404, description = "Target policy not found", body = ErrorBody),
        (status = 422, description = "Reason exceeds 500 chars", body = ErrorBody)
    )
)]
async fn rollback_rl_policy(
    State(state): State<RlClosedLoopGatewayState>,
    Path(policy_id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<RlRollbackReqDto>,
) -> Response {
    let csrf = headers
        .get("x-csrf-token")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .unwrap_or("");
    if csrf.is_empty() {
        return ErrorBody::new(
            StatusCode::FORBIDDEN,
            ERR_VALIDATION_FAILED,
            "X-CSRF-Token header required for RL policy rollback",
            None,
        )
        .into_response();
    }
    if req.reason.len() > 500 {
        return ErrorBody::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            ERR_VALIDATION_FAILED,
            "reason must be <= 500 characters",
            None,
        )
        .into_response();
    }
    let scrubbed_reason = SecretScrubber::scrub(req.reason.trim()).to_string();

    let now_ns = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);

    let receipt = {
        let mut g = match state.inner.write() {
            Ok(g) => g,
            Err(_) => {
                return ErrorBody::new(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "ERR_INTERNAL",
                    "rl policy router lock poisoned",
                    None,
                )
                .into_response();
            }
        };
        match g.router.rollback_to_policy(policy_id, now_ns) {
            Ok(r) => r,
            Err(err) => {
                return ErrorBody::new(StatusCode::NOT_FOUND, ERR_NOT_FOUND, err.to_string(), None)
                    .into_response();
            }
        }
    };

    let payload = serde_json::json!({
        "severity": "P1",
        "alert_code": receipt.emitted_p1_alert_code,
        "from_policy_id": receipt.from_policy_id,
        "to_policy_id": receipt.to_policy_id,
        "draining_open_campaigns": receipt.draining_open_campaigns,
        "reason": scrubbed_reason,
    });

    let _ = state
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_owned(),
            action: "rl.policy.rollback".to_owned(),
            entity_type: "rl_policy_router".to_owned(),
            entity_id: policy_id.to_string(),
            payload: payload.clone(),
        })
        .await;

    let _ = publish_event(
        state.events.as_ref(),
        SUBJECT_RL_POLICY_ROLLBACK,
        policy_id,
        &payload,
    )
    .await;
    let _ = publish_event(
        state.events.as_ref(),
        SUBJECT_RL_POLICY_CHANGED,
        policy_id,
        &payload,
    )
    .await;
    if let Some(cb) = &state.stream_notifier {
        cb(SUBJECT_RL_POLICY_CHANGED, &policy_id.to_string(), payload);
    }

    (
        StatusCode::OK,
        Json(RlRollbackRespDto {
            from_policy_id: receipt.from_policy_id,
            to_policy_id: receipt.to_policy_id,
            to_policy_hash_hex: encode_hex(&receipt.to_policy_hash),
            draining_open_campaigns: receipt.draining_open_campaigns,
            emitted_p1_alert_code: receipt.emitted_p1_alert_code,
        }),
    )
        .into_response()
}

#[utoipa::path(
    get,
    path = "/api/v1/rl/closed-loop/status",
    tag = "ML",
    responses((status = 200, description = "Closed-loop RL runtime status", body = ClosedLoopStatusRespDto))
)]
async fn get_closed_loop_status(State(state): State<RlClosedLoopGatewayState>) -> Response {
    let g = match state.inner.read() {
        Ok(g) => g,
        Err(_) => {
            return ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "rl state lock poisoned",
                None,
            )
            .into_response();
        }
    };
    let active = g.router.active_policy();
    let (active_id, active_label, prob_days, eligible) = active.map_or_else(
        || (Uuid::nil(), "none".to_owned(), 0, false),
        |p| {
            (
                p.policy_id,
                p.label.clone(),
                p.paper_probation_trading_days,
                p.is_eligible_for_governance_live_promotion(),
            )
        },
    );
    let available_rollback_policies = g
        .known_policies
        .iter()
        .map(|(pid, label, is_safe)| RlRollbackTargetDto {
            policy_id: *pid,
            label: label.clone(),
            is_safe_baseline: *is_safe,
            is_active: *pid == active_id,
        })
        .collect();

    (
        StatusCode::OK,
        Json(ClosedLoopStatusRespDto {
            loop1_calibration_age_hours: 6,
            active_replay_manifest: g.replay_manifest.clone(),
            active_policy_id: active_id,
            active_policy_label: active_label,
            paper_probation_trading_days: prob_days,
            required_probation_days: REQUIRED_PAPER_PROBATION_TRADING_DAYS,
            governance_gate1_eligible: eligible,
            draining_open_campaigns: g.router.draining_campaign_count(),
            backtest_to_paper_gap_r: -0.08,
            paper_to_live_gap_r: -0.03,
            loop1_last_run_ist: "Sat 06:00 IST".to_owned(),
            loop1_error_pct: 8.4,
            cvar_tail_penalty_enabled: true,
            feature_schema_hash_hex: blake3::hash(b"truefill:features:v1").to_hex().to_string(),
            available_rollback_policies,
        }),
    )
        .into_response()
}

#[utoipa::path(
    get,
    path = "/api/v1/rl/ope-evaluations",
    tag = "ML",
    params(RlOpeQuery),
    responses((status = 200, description = "Paginated DR-OPE evaluations", body = RlOpeEvaluationsRespDto))
)]
async fn get_ope_evaluations(
    State(state): State<RlClosedLoopGatewayState>,
    Query(page): Query<RlOpeQuery>,
) -> Response {
    let g = match state.inner.read() {
        Ok(g) => g,
        Err(_) => {
            return ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "rl state lock poisoned",
                None,
            )
            .into_response();
        }
    };
    let algo_filter = page
        .algorithm
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let filtered: Vec<RlOpeEvaluationDto> = g
        .ope_evaluations
        .iter()
        .filter(|e| {
            algo_filter.is_none_or(|a| e.algorithm.eq_ignore_ascii_case(a))
                && page.passed_only.is_none_or(|p| !p || e.passed_all_gates)
        })
        .cloned()
        .collect();
    let total = filtered.len();
    let offset = page.offset.unwrap_or(0);
    let limit = page.limit.unwrap_or(25).clamp(1, 100);
    let items: Vec<RlOpeEvaluationDto> = filtered.into_iter().skip(offset).take(limit).collect();
    (
        StatusCode::OK,
        Json(RlOpeEvaluationsRespDto { total, items }),
    )
        .into_response()
}

#[utoipa::path(
    get,
    path = "/api/v1/rl/feedback-directives",
    tag = "ML",
    params(RlDirectivesQuery),
    responses((status = 200, description = "Paginated weekly JournalLearningBrief directives", body = RlFeedbackDirectivesRespDto))
)]
async fn get_feedback_directives(
    State(state): State<RlClosedLoopGatewayState>,
    Query(page): Query<RlDirectivesQuery>,
) -> Response {
    let g = match state.inner.read() {
        Ok(g) => g,
        Err(_) => {
            return ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "rl state lock poisoned",
                None,
            )
            .into_response();
        }
    };
    let comp_filter = page
        .target_component
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let filtered: Vec<RlFeedbackDirectiveDto> = g
        .feedback_directives
        .iter()
        .filter(|d| comp_filter.is_none_or(|c| d.target_component.eq_ignore_ascii_case(c)))
        .cloned()
        .collect();
    let total = filtered.len();
    let offset = page.offset.unwrap_or(0);
    let limit = page.limit.unwrap_or(25).clamp(1, 100);
    let items: Vec<RlFeedbackDirectiveDto> =
        filtered.into_iter().skip(offset).take(limit).collect();
    (
        StatusCode::OK,
        Json(RlFeedbackDirectivesRespDto { total, items }),
    )
        .into_response()
}

fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}
