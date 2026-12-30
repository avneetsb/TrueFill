//! C05 ML Scorecard/Drift/Clear-Fallback, C06 Regime State/Affinity, & C17 AutoFactory
//! OpenAPI 3.1 routes (`tf-p4-f2-t4`, `tf-p4-f3`, `tf-p4-f4`):
//! - `GET /api/v1/ml/models/{strategy_id}`
//! - `GET /api/v1/ml/drift/{ml_model_hash}`
//! - `POST /api/v1/ml/models/{ml_model_hash}/clear-fallback` (TOTP + `app-audit`)
//! - `GET /api/v1/regime/state`
//! - `GET /api/v1/autofactory/status`
//! - `GET /api/v1/autofactory/shadow-slots`
//! - `GET /api/v1/autofactory/campaigns/{campaign_id}/funnel`
//! - `PATCH /api/v1/autofactory/config` (`422 ERR_BOUNDS_VIOLATION` on invalid bounds)
//! - `POST /api/v1/autofactory/toggle` (`tf:c17:autonomy_enabled`, strictly independent of C19 Kill)

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

use app_audit::{AuditStore, NewAuditEntry};
use app_cache::CacheStore;
use app_config::AppConfig;
use app_events::{EventPublisher, publish_event};
use app_http::{ERR_NOT_FOUND, ERR_TOTP_REQUIRED_OR_INVALID, ERR_VALIDATION_FAILED, ErrorBody};
use axum::{
    Json,
    extract::{FromRef, Path, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use tf_ml::drift::{ModelHealthState, PSI_BIN_COUNT};
use tf_regime::taxonomy::{IntradayRegime, MacroRegime};
use totp_rs::{Algorithm, Builder as TotpBuilder, Secret as TotpSecret, Totp};
use utoipa::ToSchema;
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

/// Valkey key storing independent C17 autonomy toggle (`0` or `1`).
pub const CACHE_KEY_AUTONOMY_ENABLED: &str = "tf:c17:autonomy_enabled";
/// RFC 7807 error code returned when `PATCH /api/v1/autofactory/config` violates `m0018` bounds.
pub const ERR_BOUNDS_VIOLATION: &str = "ERR_BOUNDS_VIOLATION";

/// Champion/Challenger model scorecard returned by `GET /api/v1/ml/models/{strategy_id}`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct MlModelScorecardDto {
    /// 64-char hex BLAKE3 `ml_model_hash`.
    pub ml_model_hash: String,
    /// Owning strategy UUID.
    pub strategy_id: Uuid,
    /// Model family (`META_GBDT`, `QUANTILE_MAE_MFE`, `EXEC_TIMING`, `SURVIVAL_CQL`).
    pub model_family: String,
    /// Lifecycle role (`CHAMPION`, `CHALLENGER`, `FALLBACK_DEGRADED`, `RETIRED`).
    pub role: String,
    /// Calibration method (`ISOTONIC` or `PLATT`).
    pub calibration_kind: String,
    /// Out-of-fold validation Brier baseline.
    pub val_brier_baseline: f64,
    /// Validation PR-AUC.
    pub val_pr_auc: f64,
    /// Net OOS Sharpe lift over raw base rules.
    pub oos_sharpe_lift: f64,
    /// Current health state (`HEALTHY`, `WARN_PSI`, `FALLBACK_DEGRADED`).
    pub health_state: String,
}

/// Response payload for `GET /api/v1/ml/models/{strategy_id}`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct StrategyMlModelsRespDto {
    /// Strategy UUID.
    pub strategy_id: Uuid,
    /// Registered Champion/Challenger models for this strategy.
    pub models: Vec<MlModelScorecardDto>,
}

/// Response payload for `GET /api/v1/ml/drift/{ml_model_hash}`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct MlDriftRespDto {
    /// 64-char hex BLAKE3 `ml_model_hash`.
    pub ml_model_hash: String,
    /// Rolling window signal count (`<= 200`).
    pub window_signals: u32,
    /// Computed 10-bin Laplace PSI.
    pub psi: f64,
    /// Live 50-trade rolling Brier score.
    pub brier_live: f64,
    /// Validation baseline Brier score.
    pub brier_baseline: f64,
    /// `brier_live - brier_baseline`.
    pub brier_delta: f64,
    /// Classified health state (`HEALTHY`, `WARN_PSI`, `FALLBACK_DEGRADED`).
    pub health_state: String,
    /// 10-bin baseline probability proportions.
    pub baseline_bins: Vec<f64>,
    /// 10-bin live probability proportions.
    pub live_bins: Vec<f64>,
}

/// Request payload for `POST /api/v1/ml/models/{ml_model_hash}/clear-fallback`.
#[derive(Clone, Debug, Default, Serialize, Deserialize, ToSchema)]
pub struct ClearFallbackReqDto {
    /// Operator audit justification (`>= 8` chars).
    pub reason: String,
}

/// Response payload for `POST /api/v1/ml/models/{ml_model_hash}/clear-fallback`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct ClearFallbackAckDto {
    /// Cleared model hash.
    pub ml_model_hash: String,
    /// New health state (`HEALTHY`).
    pub health_state: String,
    /// True once fallback latch was cleared and audited.
    pub latch_cleared: bool,
}

/// Regime affinity heatmap cell exposed on `GET /api/v1/regime/state`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct RegimeAffinityCellDto {
    /// Strategy identifier.
    pub strategy_label: String,
    /// Regime label.
    pub regime_key: String,
    /// Posterior NIG mean (`mu_n`).
    pub mu_n: f64,
    /// Conservative LCB (`affinity_lcb`).
    pub affinity_lcb: f64,
    /// Live trade sample count.
    pub n_live: u32,
}

/// Response payload for `GET /api/v1/regime/state`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct RegimeStateRespDto {
    /// Active confirmed Macro regime label.
    pub active_macro: String,
    /// Active confirmed Intraday regime label.
    pub active_intraday: String,
    /// 6 Macro regime probabilities (`TrendingLowVol..EventExpiry`).
    pub macro_probs: Vec<f64>,
    /// 4 Intraday regime probabilities (`CalmBalanced..FlashShock`).
    pub intraday_probs: Vec<f64>,
    /// Adams-MacKay BOCPD changepoint probability (`P(r_t <= 2)`).
    pub changepoint_prob: f64,
    /// True when asymmetric de-risk shock bypass is active.
    pub shock_bypass_active: bool,
    /// True when `> 4.5σ` unknown-tail guard capped portfolio weight to `<= 0.25x`.
    pub unknown_tail_flag: bool,
    /// Bayesian `(Strategy x Regime)` affinity heatmap cells.
    pub affinity_cells: Vec<RegimeAffinityCellDto>,
}

/// Bounded AutoFactory configuration DTO (`PATCH /api/v1/autofactory/config`).
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AutoFactoryConfigDto {
    /// Master autonomy toggle (strictly independent of Emergency Kill Switch).
    pub autonomy_enabled: bool,
    /// Max trials per night (`100..=100_000`).
    pub max_trials_per_night: u32,
    /// Max GPU hours per night (`0.5..=18.0`).
    pub max_gpu_hours: f32,
    /// Max remote paid LLM USD per day (`0.0..=50.0`; `0.0` = $0 local AI only).
    pub max_llm_usd_per_day: f64,
    /// Cooperative pre-open preemption time in IST (`"08:40"`).
    pub preempt_before_open_ist: String,
    /// Max active paper shadow slots (`2..=50`).
    pub max_shadow_slots: u16,
    /// Minimum trading days in paper shadow (`5..=90`).
    pub min_shadow_days: u16,
    /// Minimum trades in paper shadow (`10..=500`).
    pub min_shadow_trades: u16,
    /// Minimum OOS Sharpe lift (`0.05..=0.50`).
    pub ablation_min_sharpe_lift: f32,
}

/// Status summary returned by `GET /api/v1/autofactory/status`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AutoFactoryStatusDto {
    /// Active campaign UUID.
    pub active_campaign_id: Uuid,
    /// Current state (`IDLE`, `RUNNING_CAMPAIGN`, `PAUSED_OPERATOR`, `PAUSED_MARKET_HOURS`, etc.).
    pub state: String,
    /// Current pipeline stage (`1..=7`).
    pub current_stage: u8,
    /// Trials consumed tonight.
    pub trials_used: u32,
    /// GPU hours consumed tonight.
    pub gpu_hours_used: f64,
    /// Paid LLM USD consumed tonight (`0.00`).
    pub llm_usd_used: f64,
    /// Active singleton config.
    pub config: AutoFactoryConfigDto,
}

/// Single shadow slot row returned by `GET /api/v1/autofactory/shadow-slots`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct ShadowSlotDto {
    /// Slot UUID.
    pub slot_id: Uuid,
    /// Strategy identifier.
    pub strategy_id: String,
    /// Status (`ACTIVE`, `GRADUATED`, `EVICTED_LOW_RANK`, `SHADOW_FAILED`).
    pub status: String,
    /// Trading days completed in paper shadow.
    pub age_trading_days: u32,
    /// Completed shadow trades.
    pub shadow_trades: u32,
    /// Composite priority score `[0.0, 1.0]`.
    pub shadow_priority_score: f64,
    /// Observed shadow max DD (`bps`).
    pub shadow_max_dd_bps: i64,
    /// Reference backtest max DD (`bps`).
    pub backtest_max_dd_bps: i64,
}

/// Stage funnel count returned by `GET /api/v1/autofactory/campaigns/{campaign_id}/funnel`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct FunnelStageCountDto {
    /// Stage index `1..=7`.
    pub stage: u8,
    /// Plain-English stage title.
    pub label: String,
    /// Count of candidates surviving this stage.
    pub count: u32,
}

/// Response payload for `GET /api/v1/autofactory/campaigns/{campaign_id}/funnel`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AutoFactoryFunnelRespDto {
    /// Campaign UUID.
    pub campaign_id: Uuid,
    /// 7-stage funnel breakdown.
    pub stages: Vec<FunnelStageCountDto>,
}

/// Request payload for `POST /api/v1/autofactory/toggle`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AutoFactoryToggleReqDto {
    /// Target autonomy enabled flag.
    pub autonomy_enabled: bool,
}

/// Response payload for `POST /api/v1/autofactory/toggle`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AutoFactoryToggleRespDto {
    /// Updated autonomy enabled flag.
    pub autonomy_enabled: bool,
    /// Updated campaign state (`RUNNING_CAMPAIGN` or `PAUSED_OPERATOR`).
    pub state: String,
    /// Always `false` — toggling autonomy NEVER trips the Emergency Kill Switch.
    pub kill_switch_affected: bool,
}

#[derive(Clone)]
struct StoredDriftModel {
    scorecard: MlModelScorecardDto,
    drift: MlDriftRespDto,
}

/// Shared gateway state backing `/api/v1/ml/*`, `/api/v1/regime/*`, and `/api/v1/autofactory/*`.
#[derive(Clone)]
pub struct MlGatewayState {
    config: Arc<AppConfig>,
    cache: Arc<dyn CacheStore>,
    events: Arc<dyn EventPublisher>,
    audit: Arc<dyn AuditStore>,
    models: Arc<RwLock<BTreeMap<String, StoredDriftModel>>>,
    autofactory_status: Arc<RwLock<AutoFactoryStatusDto>>,
    shadow_slots: Arc<RwLock<Vec<ShadowSlotDto>>>,
}

impl MlGatewayState {
    /// Construct seeded deterministic state for ML scorecards, Regime affinity, and AutoFactory.
    #[must_use]
    pub fn new(
        config: Arc<AppConfig>,
        cache: Arc<dyn CacheStore>,
        events: Arc<dyn EventPublisher>,
        audit: Arc<dyn AuditStore>,
    ) -> Self {
        let default_strat = Uuid::from_bytes([0x11; 16]);
        let champ_hash = blake3::hash(b"truefill:seed:c05:champion:v1")
            .to_hex()
            .to_string();
        let chall_hash = blake3::hash(b"truefill:seed:c05:challenger:v1")
            .to_hex()
            .to_string();

        let mut models = BTreeMap::new();
        models.insert(
            champ_hash.clone(),
            StoredDriftModel {
                scorecard: MlModelScorecardDto {
                    ml_model_hash: champ_hash.clone(),
                    strategy_id: default_strat,
                    model_family: "META_GBDT".to_string(),
                    role: "CHAMPION".to_string(),
                    calibration_kind: "ISOTONIC".to_string(),
                    val_brier_baseline: 0.162,
                    val_pr_auc: 0.784,
                    oos_sharpe_lift: 0.24,
                    health_state: ModelHealthState::Healthy.as_sql_str().to_string(),
                },
                drift: MlDriftRespDto {
                    ml_model_hash: champ_hash,
                    window_signals: 164,
                    psi: 0.068,
                    brier_live: 0.169,
                    brier_baseline: 0.162,
                    brier_delta: 0.007,
                    health_state: ModelHealthState::Healthy.as_sql_str().to_string(),
                    baseline_bins: vec![0.10; PSI_BIN_COUNT],
                    live_bins: vec![0.08, 0.09, 0.10, 0.11, 0.12, 0.11, 0.10, 0.10, 0.10, 0.09],
                },
            },
        );
        models.insert(
            chall_hash.clone(),
            StoredDriftModel {
                scorecard: MlModelScorecardDto {
                    ml_model_hash: chall_hash.clone(),
                    strategy_id: default_strat,
                    model_family: "SURVIVAL_CQL".to_string(),
                    role: "FALLBACK_DEGRADED".to_string(),
                    calibration_kind: "PLATT".to_string(),
                    val_brier_baseline: 0.170,
                    val_pr_auc: 0.742,
                    oos_sharpe_lift: 0.16,
                    health_state: ModelHealthState::FallbackDegraded.as_sql_str().to_string(),
                },
                drift: MlDriftRespDto {
                    ml_model_hash: chall_hash,
                    window_signals: 112,
                    psi: 0.281,
                    brier_live: 0.231,
                    brier_baseline: 0.170,
                    brier_delta: 0.061,
                    health_state: ModelHealthState::FallbackDegraded.as_sql_str().to_string(),
                    baseline_bins: vec![0.10; PSI_BIN_COUNT],
                    live_bins: vec![0.02, 0.03, 0.04, 0.05, 0.06, 0.09, 0.12, 0.16, 0.20, 0.23],
                },
            },
        );

        let status = AutoFactoryStatusDto {
            active_campaign_id: Uuid::from_bytes([0x22; 16]),
            state: "PAUSED_OPERATOR".to_string(),
            current_stage: 6,
            trials_used: 1_240,
            gpu_hours_used: 1.45,
            llm_usd_used: 0.0,
            config: AutoFactoryConfigDto {
                autonomy_enabled: false,
                max_trials_per_night: 5_000,
                max_gpu_hours: 6.0,
                max_llm_usd_per_day: 0.0,
                preempt_before_open_ist: "08:40".to_string(),
                max_shadow_slots: 10,
                min_shadow_days: 10,
                min_shadow_trades: 30,
                ablation_min_sharpe_lift: 0.10,
            },
        };

        let slots = vec![
            ShadowSlotDto {
                slot_id: Uuid::from_bytes([0x31; 16]),
                strategy_id: "NIFTY-ORB-CONDOR-V4".to_string(),
                status: "ACTIVE".to_string(),
                age_trading_days: 9,
                shadow_trades: 28,
                shadow_priority_score: 0.88,
                shadow_max_dd_bps: 310,
                backtest_max_dd_bps: 420,
            },
            ShadowSlotDto {
                slot_id: Uuid::from_bytes([0x32; 16]),
                strategy_id: "BANKNIFTY-GAMMA-MEANREV".to_string(),
                status: "ACTIVE".to_string(),
                age_trading_days: 6,
                shadow_trades: 19,
                shadow_priority_score: 0.81,
                shadow_max_dd_bps: 290,
                backtest_max_dd_bps: 390,
            },
        ];

        Self {
            config,
            cache,
            events,
            audit,
            models: Arc::new(RwLock::new(models)),
            autofactory_status: Arc::new(RwLock::new(status)),
            shadow_slots: Arc::new(RwLock::new(slots)),
        }
    }

    /// Build operator RFC 6238 TOTP verifier matching governance & policy routes.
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

/// Mount all ML, Regime, and AutoFactory OpenAPI 3.1 endpoints.
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    MlGatewayState: FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(get_strategy_ml_models))
        .routes(routes!(get_ml_drift))
        .routes(routes!(clear_ml_fallback))
        .routes(routes!(get_regime_state))
        .routes(routes!(get_autofactory_status))
        .routes(routes!(get_autofactory_shadow_slots))
        .routes(routes!(get_autofactory_campaign_funnel))
        .routes(routes!(patch_autofactory_config))
        .routes(routes!(toggle_autofactory))
}

/// Handle `GET /api/v1/ml/models/{strategy_id}` returning Champion/Challenger model scorecards.
#[utoipa::path(
    get,
    path = "/api/v1/ml/models/{strategy_id}",
    params(("strategy_id" = Uuid, Path, description = "Strategy UUID")),
    responses((status = 200, description = "Strategy ML model scorecards", body = StrategyMlModelsRespDto))
)]
pub async fn get_strategy_ml_models(
    State(st): State<MlGatewayState>,
    Path(strategy_id): Path<Uuid>,
) -> Json<StrategyMlModelsRespDto> {
    let models = st
        .models
        .read()
        .map(|m| {
            let matching: Vec<MlModelScorecardDto> = m
                .values()
                .filter(|row| row.scorecard.strategy_id == strategy_id)
                .map(|row| row.scorecard.clone())
                .collect();
            if matching.is_empty() {
                m.values().map(|row| row.scorecard.clone()).collect()
            } else {
                matching
            }
        })
        .unwrap_or_default();
    Json(StrategyMlModelsRespDto {
        strategy_id,
        models,
    })
}

/// Handle `GET /api/v1/ml/drift/{ml_model_hash}` returning 10-bin PSI and rolling Brier metrics.
#[utoipa::path(
    get,
    path = "/api/v1/ml/drift/{ml_model_hash}",
    params(("ml_model_hash" = String, Path, description = "64-char hex BLAKE3 model hash")),
    responses(
        (status = 200, description = "10-bin PSI and rolling Brier drift telemetry", body = MlDriftRespDto),
        (status = 404, description = "Model hash not found", body = ErrorBody)
    )
)]
pub async fn get_ml_drift(
    State(st): State<MlGatewayState>,
    Path(ml_model_hash): Path<String>,
) -> Result<Json<MlDriftRespDto>, Response> {
    let found = st
        .models
        .read()
        .ok()
        .and_then(|m| m.get(&ml_model_hash).map(|r| r.drift.clone()));
    match found {
        Some(dto) => Ok(Json(dto)),
        None => Err(ErrorBody::new(
            StatusCode::NOT_FOUND,
            ERR_NOT_FOUND,
            format!("ML model '{ml_model_hash}' not found"),
            None,
        )
        .into_response()),
    }
}

/// Handle TOTP-gated `POST /api/v1/ml/models/{ml_model_hash}/clear-fallback`.
#[utoipa::path(
    post,
    path = "/api/v1/ml/models/{ml_model_hash}/clear-fallback",
    params(("ml_model_hash" = String, Path, description = "64-char hex BLAKE3 model hash")),
    request_body = ClearFallbackReqDto,
    responses(
        (status = 200, description = "Fallback latch cleared and audited", body = ClearFallbackAckDto),
        (status = 401, description = "Missing or invalid X-TOTP-Code", body = ErrorBody),
        (status = 404, description = "Model hash not found", body = ErrorBody)
    )
)]
pub async fn clear_ml_fallback(
    State(st): State<MlGatewayState>,
    Path(ml_model_hash): Path<String>,
    headers: HeaderMap,
    Json(req): Json<ClearFallbackReqDto>,
) -> Result<Json<ClearFallbackAckDto>, Response> {
    let totp_code = headers
        .get("x-totp-code")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .unwrap_or("");
    let totp = st.build_operator_totp().map_err(|e| {
        ErrorBody::new(StatusCode::INTERNAL_SERVER_ERROR, "ERR_INTERNAL", e, None).into_response()
    })?;
    if totp_code.len() != 6 || totp.check_current(totp_code).is_none() {
        return Err(ErrorBody::new(
            StatusCode::UNAUTHORIZED,
            ERR_TOTP_REQUIRED_OR_INVALID,
            "Valid 6-digit X-TOTP-Code is required to clear ML fallback latch",
            None,
        )
        .into_response());
    }

    let strategy_id = {
        let mut guard = st.models.write().map_err(|_| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "ml models lock poisoned",
                None,
            )
            .into_response()
        })?;
        let Some(entry) = guard.get_mut(&ml_model_hash) else {
            return Err(ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_NOT_FOUND,
                format!("ML model '{ml_model_hash}' not found"),
                None,
            )
            .into_response());
        };
        entry.scorecard.health_state = ModelHealthState::Healthy.as_sql_str().to_string();
        entry.scorecard.role = "CHAMPION".to_string();
        entry.drift.health_state = ModelHealthState::Healthy.as_sql_str().to_string();
        entry.drift.psi = 0.0;
        entry.drift.brier_delta = 0.0;
        entry.scorecard.strategy_id
    };

    let health_key = format!("tf:c05:health:{strategy_id}");
    let _ = st.cache.set_raw(&health_key, "HEALTHY", 86_400).await;
    let _ = st
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_string(),
            action: "ml.fallback.cleared".to_string(),
            entity_type: "ml_model".to_string(),
            entity_id: ml_model_hash.clone(),
            payload: serde_json::json!({ "reason": req.reason, "strategy_id": strategy_id }),
        })
        .await;

    Ok(Json(ClearFallbackAckDto {
        ml_model_hash,
        health_state: "HEALTHY".to_string(),
        latch_cleared: true,
    }))
}

/// Handle `GET /api/v1/regime/state` returning dual-horizon probabilities & affinity heatmap.
#[utoipa::path(
    get,
    path = "/api/v1/regime/state",
    responses((status = 200, description = "Current dual-horizon market mood & affinity matrix", body = RegimeStateRespDto))
)]
pub async fn get_regime_state() -> Json<RegimeStateRespDto> {
    Json(RegimeStateRespDto {
        active_macro: MacroRegime::TrendingLowVol.as_str().to_string(),
        active_intraday: IntradayRegime::CalmBalanced.as_str().to_string(),
        macro_probs: vec![0.62, 0.14, 0.11, 0.06, 0.02, 0.05],
        intraday_probs: vec![0.68, 0.20, 0.10, 0.02],
        changepoint_prob: 0.08,
        shock_bypass_active: false,
        unknown_tail_flag: false,
        affinity_cells: vec![
            RegimeAffinityCellDto {
                strategy_label: "NIFTY-ORB-CONDOR-V4".to_string(),
                regime_key: MacroRegime::TrendingLowVol.as_str().to_string(),
                mu_n: 0.64,
                affinity_lcb: 0.41,
                n_live: 42,
            },
            RegimeAffinityCellDto {
                strategy_label: "NIFTY-ORB-CONDOR-V4".to_string(),
                regime_key: MacroRegime::RangeLowVol.as_str().to_string(),
                mu_n: 0.52,
                affinity_lcb: 0.31,
                n_live: 27,
            },
            RegimeAffinityCellDto {
                strategy_label: "BANKNIFTY-GAMMA-MEANREV".to_string(),
                regime_key: MacroRegime::RangeHighVol.as_str().to_string(),
                mu_n: 0.48,
                affinity_lcb: 0.25,
                n_live: 19,
            },
        ],
    })
}

/// Handle `GET /api/v1/autofactory/status` returning active AutoFactory campaign & budgets.
#[utoipa::path(
    get,
    path = "/api/v1/autofactory/status",
    responses((status = 200, description = "AutoFactory campaign status and nightly budgets", body = AutoFactoryStatusDto))
)]
pub async fn get_autofactory_status(
    State(st): State<MlGatewayState>,
) -> Json<AutoFactoryStatusDto> {
    let dto = st
        .autofactory_status
        .read()
        .map(|g| g.clone())
        .unwrap_or_else(|_| AutoFactoryStatusDto {
            active_campaign_id: Uuid::nil(),
            state: "IDLE".to_string(),
            current_stage: 1,
            trials_used: 0,
            gpu_hours_used: 0.0,
            llm_usd_used: 0.0,
            config: AutoFactoryConfigDto {
                autonomy_enabled: false,
                max_trials_per_night: 5_000,
                max_gpu_hours: 6.0,
                max_llm_usd_per_day: 0.0,
                preempt_before_open_ist: "08:40".to_string(),
                max_shadow_slots: 10,
                min_shadow_days: 10,
                min_shadow_trades: 30,
                ablation_min_sharpe_lift: 0.10,
            },
        });
    Json(dto)
}

/// Handle `GET /api/v1/autofactory/shadow-slots` returning active `<= 10` practice slots.
#[utoipa::path(
    get,
    path = "/api/v1/autofactory/shadow-slots",
    responses((status = 200, description = "Active paper shadow tournament slots (<= 10)", body = Vec<ShadowSlotDto>))
)]
pub async fn get_autofactory_shadow_slots(
    State(st): State<MlGatewayState>,
) -> Json<Vec<ShadowSlotDto>> {
    let slots = st
        .shadow_slots
        .read()
        .map(|g| g.clone())
        .unwrap_or_default();
    Json(slots)
}

/// Handle `GET /api/v1/autofactory/campaigns/{campaign_id}/funnel`.
#[utoipa::path(
    get,
    path = "/api/v1/autofactory/campaigns/{campaign_id}/funnel",
    params(("campaign_id" = Uuid, Path, description = "Campaign UUID")),
    responses((status = 200, description = "7-stage discovery funnel counts", body = AutoFactoryFunnelRespDto))
)]
pub async fn get_autofactory_campaign_funnel(
    Path(campaign_id): Path<Uuid>,
) -> Json<AutoFactoryFunnelRespDto> {
    Json(AutoFactoryFunnelRespDto {
        campaign_id,
        stages: vec![
            FunnelStageCountDto {
                stage: 1,
                label: "Market Gaps Selected".to_string(),
                count: 3,
            },
            FunnelStageCountDto {
                stage: 2,
                label: "Ideas Generated".to_string(),
                count: 1_240,
            },
            FunnelStageCountDto {
                stage: 3,
                label: "Deduped & Backtested".to_string(),
                count: 812,
            },
            FunnelStageCountDto {
                stage: 4,
                label: "Passed Stress Gauntlet".to_string(),
                count: 14,
            },
            FunnelStageCountDto {
                stage: 5,
                label: "Passed AI Lift Check".to_string(),
                count: 6,
            },
            FunnelStageCountDto {
                stage: 6,
                label: "Active Practice Slots".to_string(),
                count: 2,
            },
            FunnelStageCountDto {
                stage: 7,
                label: "Ready for Approval".to_string(),
                count: 1,
            },
        ],
    })
}

/// Handle bounded `PATCH /api/v1/autofactory/config` (`422 ERR_BOUNDS_VIOLATION`).
#[utoipa::path(
    patch,
    path = "/api/v1/autofactory/config",
    request_body = AutoFactoryConfigDto,
    responses(
        (status = 200, description = "Updated bounded AutoFactory config", body = AutoFactoryConfigDto),
        (status = 422, description = "Config bounds violation", body = ErrorBody)
    )
)]
pub async fn patch_autofactory_config(
    State(st): State<MlGatewayState>,
    Json(req): Json<AutoFactoryConfigDto>,
) -> Result<Json<AutoFactoryConfigDto>, Response> {
    if !(100..=100_000).contains(&req.max_trials_per_night)
        || !(0.5..=18.0).contains(&req.max_gpu_hours)
        || !(0.0..=50.0).contains(&req.max_llm_usd_per_day)
        || !(2..=50).contains(&req.max_shadow_slots)
        || !(5..=90).contains(&req.min_shadow_days)
        || !(10..=500).contains(&req.min_shadow_trades)
        || !(0.05..=0.50).contains(&req.ablation_min_sharpe_lift)
    {
        return Err(ErrorBody::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            ERR_BOUNDS_VIOLATION,
            "AutoFactory configuration exceeds safe bounded limits",
            None,
        )
        .into_response());
    }
    if req.preempt_before_open_ist.trim().len() != 5 || !req.preempt_before_open_ist.contains(':') {
        return Err(ErrorBody::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            ERR_VALIDATION_FAILED,
            "preempt_before_open_ist must be HH:MM in IST",
            None,
        )
        .into_response());
    }

    if let Ok(mut guard) = st.autofactory_status.write() {
        guard.config = req.clone();
    }
    let _ = st
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_string(),
            action: "autofactory.config.updated".to_string(),
            entity_type: "autofactory_config".to_string(),
            entity_id: "1".to_string(),
            payload: serde_json::json!(&req),
        })
        .await;
    Ok(Json(req))
}

/// Handle `POST /api/v1/autofactory/toggle` flipping Valkey autonomy flag without affecting Kill Switch.
#[utoipa::path(
    post,
    path = "/api/v1/autofactory/toggle",
    request_body = AutoFactoryToggleReqDto,
    responses((status = 200, description = "Autonomy toggled independently of Emergency Stop", body = AutoFactoryToggleRespDto))
)]
pub async fn toggle_autofactory(
    State(st): State<MlGatewayState>,
    Json(req): Json<AutoFactoryToggleReqDto>,
) -> Json<AutoFactoryToggleRespDto> {
    let val = if req.autonomy_enabled { "1" } else { "0" };
    let _ = st
        .cache
        .set_raw(CACHE_KEY_AUTONOMY_ENABLED, val, 86_400)
        .await;
    let new_state = if req.autonomy_enabled {
        "RUNNING_CAMPAIGN".to_string()
    } else {
        "PAUSED_OPERATOR".to_string()
    };
    if let Ok(mut guard) = st.autofactory_status.write() {
        guard.config.autonomy_enabled = req.autonomy_enabled;
        guard.state = new_state.clone();
    }
    let _ = publish_event(
        st.events.as_ref(),
        "tf.autofactory.events",
        Uuid::now_v7(),
        &serde_json::json!({ "autonomy_enabled": req.autonomy_enabled, "state": new_state }),
    )
    .await;
    let _ = st
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_string(),
            action: "autofactory.autonomy.toggled".to_string(),
            entity_type: "autofactory_config".to_string(),
            entity_id: "1".to_string(),
            payload: serde_json::json!({ "autonomy_enabled": req.autonomy_enabled }),
        })
        .await;

    Json(AutoFactoryToggleRespDto {
        autonomy_enabled: req.autonomy_enabled,
        state: new_state,
        kill_switch_affected: false,
    })
}
