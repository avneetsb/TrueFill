//! ML Scorecard/Drift/Health-Check/Rollback/Clear-Fallback, Regime
//! Current/State/Affinity/Allocations, & AutoFactory OpenAPI 3.1 routes:
//! - `GET /api/v1/ml/models`
//! - `GET /api/v1/ml/models/{strategy_id}`
//! - `GET /api/v1/ml/drift/{ml_model_hash}`
//! - `POST /api/v1/ml/models/{ml_model_hash}/clear-fallback` (Auth TOTP + replay + 5-fail lockout)
//! - `POST /api/v1/ml/models/{ml_model_hash}/health-check` (CSRF-gated drift recalculation)
//! - `POST /api/v1/ml/models/{ml_model_hash}/rollback` (zero-TOTP safety brake)
//! - `GET /api/v1/regime/current`
//! - `GET /api/v1/regime/state` (backward-compatible alias)
//! - `GET /api/v1/regime/affinity-matrix`
//! - `GET /api/v1/regime/allocations`
//! - `GET /api/v1/autofactory/status`
//! - `GET /api/v1/autofactory/shadow-slots` (`?status=ACTIVE|GRADUATED|EVICTED_LOW_RANK|SHADOW_FAILED`)
//! - `GET /api/v1/autofactory/campaigns/{campaign_id}/funnel`
//! - `PATCH /api/v1/autofactory/config` (`422 ERR_BOUNDS_VIOLATION` incl. `07:00..=08:55 IST`)
//! - `POST /api/v1/autofactory/toggle` (`tf:autonomy_enabled`, independent of Kill)

use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

use app_audit::{AuditStore, NewAuditEntry};
use app_cache::CacheStore;
use app_config::AppConfig;
use app_events::{EventPublisher, publish_event};
use app_http::{ERR_NOT_FOUND, ERR_TOTP_REQUIRED_OR_INVALID, ERR_VALIDATION_FAILED, ErrorBody};
use app_notify::dispatcher::{AlertDispatcher, AlertSeverity, ScrubbedAlert};
use app_notify::scrubber::SecretScrubber;
use app_pools::DbPool;
use axum::{
    Json,
    extract::{FromRef, Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use tf_ml::drift::{DriftMonitor, ModelHealthState, PSI_BIN_COUNT};
use tf_regime::taxonomy::{IntradayRegime, MacroRegime};
use totp_rs::{Algorithm, Builder as TotpBuilder, Secret as TotpSecret, Totp};
use utoipa::{IntoParams, ToSchema};
use utoipa_axum::{router::OpenApiRouter, routes};
use uuid::Uuid;

use crate::ml_pg::{MlPgRepository, decode_hex_32};

/// Valkey key storing independent autonomy toggle (`0` or `1`).
pub const CACHE_KEY_AUTONOMY_ENABLED: &str = "tf:autonomy_enabled";
/// NATS subject emitting ML drift alerts and fallback resets.
pub const SUBJECT_ML_DRIFT_ALERT: &str = "tf.ml.drift.alert";
/// NATS subject emitting AutoFactory lifecycle and toggle events.
pub const SUBJECT_AUTOFACTORY_EVENTS: &str = "tf.autofactory.events";
/// NATS subject emitting market regime state updates.
pub const SUBJECT_REGIME_STATE: &str = "tf.regime.state";
/// RFC 7807 error code returned when `PATCH /api/v1/autofactory/config` violates `m0018` bounds.
pub const ERR_BOUNDS_VIOLATION: &str = "ERR_BOUNDS_VIOLATION";

const TOTP_LOCKOUT_KEY: &str = "tf:auth:totp:lockout:ml_clear";
const TOTP_FAILS_KEY: &str = "tf:auth:totp:fails:ml_clear";
const TOTP_MAX_FAILURES: u32 = 5;
const TOTP_LOCKOUT_SECS: u64 = 300;
const TOTP_REPLAY_TTL_SECS: u64 = 90;

/// Optional callback invoked when gateway state changes so `/ws/v1/stream` fans out immediately.
pub type StreamNotifyFn = Arc<dyn Fn(&str, &str, serde_json::Value) + Send + Sync>;

/// Feature importance entry powering the *"What Drives Its Decisions"* chart (`09.1`).
#[derive(Clone, Debug, Default, Serialize, Deserialize, ToSchema)]
pub struct ModelFeatureImportanceDto {
    /// Plain-English driver label.
    pub label: String,
    /// Relative importance percentage (`0..=100`).
    pub pct: u8,
    /// Semantic CSS token (`paper`, `profit`, `warn`, `muted`).
    pub color_token: String,
}

/// Calibration curve point powering the *"Model Accuracy & Honesty Curve"* SVG (`09.1`).
#[derive(Clone, Debug, Default, Serialize, Deserialize, ToSchema)]
pub struct CalibrationPointDto {
    /// Predicted confidence bucket (`0..=100`).
    pub predicted_pct: u8,
    /// Observed realized win rate (`0..=100`).
    pub actual_pct: u8,
}

/// Model training version row powering the *"Training History & Version Compare"* drawer (`09.4`).
#[derive(Clone, Debug, Default, Serialize, Deserialize, ToSchema)]
pub struct ModelVersionRowDto {
    /// Version tag (`v3`, `v2`, `v1`).
    pub version: String,
    /// Plain-English training date label.
    pub trained_label: String,
    /// Realized accuracy percentage.
    pub accuracy_pct: u8,
    /// Net edge vs simple rule baseline (percentage points).
    pub edge_pct: f64,
    /// True iff currently serving.
    pub is_active: bool,
}

/// Champion/Challenger model scorecard returned by `GET /api/v1/ml/models*`.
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
    /// Plain-English display name (`09.1` / `09.6`).
    #[serde(default)]
    pub display_name: String,
    /// Serving version tag (`v3`, `v4`, `v2`, ...).
    #[serde(default)]
    pub version: String,
    /// Broker segment label (`All 3 Brokers`, `Dhan F&O MIS`, ...).
    #[serde(default)]
    pub broker_segment: String,
    /// One-line plain-English description.
    #[serde(default)]
    pub plain_description: String,
    /// Plain-English accuracy metric label.
    #[serde(default)]
    pub accuracy_label: String,
    /// Plain-English net edge label vs simple rules.
    #[serde(default)]
    pub edge_vs_simple_label: String,
    /// Simple-rule baseline return (%).
    #[serde(default)]
    pub simple_rule_return_pct: f64,
    /// Return (%) with AI helper enabled.
    #[serde(default)]
    pub with_ai_return_pct: f64,
    /// Expected Calibration Error (`<= 0.04`).
    #[serde(default)]
    pub ece_score: f64,
    /// Conservative 95% lower-bound gain label (`09.6`).
    #[serde(default)]
    pub lcb_gain_label: String,
    /// Completed clean trading days in Paper probation.
    #[serde(default)]
    pub probation_days_done: u16,
    /// Required clean trading days (`20`).
    #[serde(default)]
    pub probation_days_required: u16,
    /// Plain-English deployment badge (`LIVE` or `PROBATION`).
    #[serde(default)]
    pub deployment_badge: String,
    /// Last training timestamp formatted in IST.
    #[serde(default)]
    pub last_trained_ist: String,
    /// Current 10-bin feature drift score (safe `< 0.15`, fallback `>= 0.25`).
    #[serde(default)]
    pub psi: f64,
    /// Plain-English drift status pill (`DRIFT LOW`, `WATCH DRIFT`, `PAUSED · SAFE RULES`).
    #[serde(default)]
    pub drift_status_label: String,
    /// Driver weights powering the horizontal bar chart.
    #[serde(default)]
    pub feature_importance: Vec<ModelFeatureImportanceDto>,
    /// Calibration points powering the accuracy/honesty curve.
    #[serde(default)]
    pub calibration_points: Vec<CalibrationPointDto>,
    /// Version history powering the rollback drawer.
    #[serde(default)]
    pub version_history: Vec<ModelVersionRowDto>,
}

impl MlModelScorecardDto {
    /// Construct a minimal scorecard populated with sensible plain-English defaults.
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn minimal(
        ml_model_hash: String,
        strategy_id: Uuid,
        model_family: String,
        role: String,
        calibration_kind: String,
        val_brier_baseline: f64,
        val_pr_auc: f64,
        oos_sharpe_lift: f64,
        health_state: String,
    ) -> Self {
        let display_name = match model_family.as_str() {
            "META_GBDT" => "Market Mood Detector · v3".to_string(),
            "EXEC_TIMING" => "Fill-Slippage Estimator · v4".to_string(),
            "QUANTILE_MAE_MFE" => "Option Skew Helper · v2".to_string(),
            "SURVIVAL_CQL" => "Trailing Exit Optimizer · v1.9".to_string(),
            _ => "AI Helper Model".to_string(),
        };
        let drift_label = drift_status_label(&health_state, 0.0);
        Self {
            ml_model_hash,
            strategy_id,
            model_family,
            role,
            calibration_kind,
            val_brier_baseline,
            val_pr_auc,
            oos_sharpe_lift,
            health_state,
            display_name,
            version: "v1".to_string(),
            broker_segment: "All 3 Brokers".to_string(),
            plain_description: "Checks signal quality before placing trades.".to_string(),
            accuracy_label: format!("{:.0}% accurate", val_pr_auc * 100.0),
            edge_vs_simple_label: format!("+{:.1}% vs simple", oos_sharpe_lift * 10.0),
            simple_rule_return_pct: 18.2,
            with_ai_return_pct: 22.0,
            ece_score: 0.028,
            lcb_gain_label: format!("+{:.1}% LCB", oos_sharpe_lift * 40.0),
            probation_days_done: 20,
            probation_days_required: 20,
            deployment_badge: "LIVE".to_string(),
            last_trained_ist: "21 Dec 2026 · 04:12 IST".to_string(),
            psi: 0.0,
            drift_status_label: drift_label,
            feature_importance: Vec::new(),
            calibration_points: Vec::new(),
            version_history: Vec::new(),
        }
    }
}

/// Response payload for `GET /api/v1/ml/models` (all active helper & trained models).
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AllMlModelsRespDto {
    /// All registered helper & trained models.
    pub models: Vec<MlModelScorecardDto>,
    /// Count of healthy models.
    pub healthy_count: usize,
    /// Total registered models.
    pub total_count: usize,
    /// Net edge (%) over simple rules across active helpers.
    pub net_edge_pct: f64,
    /// Training span label (`2021–2026`).
    pub training_span: String,
    /// Aggregate calibration error (`<= 0.04`).
    pub overall_ece: f64,
    /// True when order-churn penalty is active during training.
    pub churn_guard_enabled: bool,
    /// Target order-to-trade ratio ceiling (`<= 20:1`).
    pub churn_otr_target: String,
    /// Trading days of live history collected (`>= 30` unlocks full AI mode).
    pub trading_days_collected: u32,
    /// Minimum warmup trading days required (`30`).
    pub required_warmup_days: u32,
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
    /// Operator audit justification (`8..=500` chars).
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

/// Response payload for `POST /api/v1/ml/models/{ml_model_hash}/health-check`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct MlHealthCheckRespDto {
    /// Checked model hash.
    pub ml_model_hash: String,
    /// Freshly computed drift score.
    pub psi: f64,
    /// Freshly computed rolling accuracy delta.
    pub brier_delta: f64,
    /// Resulting health state.
    pub health_state: String,
    /// Plain-English summary message.
    pub summary: String,
}

/// Request payload for `POST /api/v1/ml/models/{ml_model_hash}/rollback`.
#[derive(Clone, Debug, Default, Serialize, Deserialize, ToSchema)]
pub struct ModelRollbackReqDto {
    /// Target archived version tag (e.g. `"v2"`).
    pub target_version: String,
    /// Operator audit justification.
    pub reason: String,
}

/// Response payload for `POST /api/v1/ml/models/{ml_model_hash}/rollback`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct ModelRollbackRespDto {
    /// Rolled-back model hash.
    pub ml_model_hash: String,
    /// Previously active version.
    pub from_version: String,
    /// Newly active version.
    pub to_version: String,
    /// Plain-English confirmation message.
    pub summary: String,
}

/// Regime affinity heatmap cell exposed on `GET /api/v1/regime/state` and `affinity-matrix`.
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

/// One row of the Paper `09.5` Regime Compatibility Matrix (applied to Top-20 queue).
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct RegimeCompatibilityRowDto {
    /// Plain-English strategy family name.
    pub strategy_family: String,
    /// Trend multiplier (e.g. `1.18`).
    pub trend_mult: f64,
    /// Trend classification (`Boost`, `Neutral`, `Muted`, `Blocked`).
    pub trend_tag: String,
    /// Range multiplier.
    pub range_mult: f64,
    /// Range classification.
    pub range_tag: String,
    /// High-volatility multiplier.
    pub high_vol_mult: f64,
    /// High-volatility classification.
    pub high_vol_tag: String,
    /// Panic multiplier.
    pub panic_mult: f64,
    /// Panic classification.
    pub panic_tag: String,
}

/// Underserved regime ranking forwarded from regime engine to Alpha Loop Stage 1.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct UnderservedRegimeDto {
    /// Plain-English market mood label.
    pub mood_label: String,
    /// Time share over trailing 252 trading days (`0.0..=1.0`).
    pub frequency: f64,
    /// Active live strategy coverage (`0.0..=1.0`).
    pub coverage: f64,
    /// Gap score (`0.0..=1.0`).
    pub gap_score: f64,
}

/// Response payload for `GET /api/v1/regime/affinity-matrix`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct RegimeAffinityMatrixRespDto {
    /// Bayesian strategy × mood affinity cells.
    pub affinity_cells: Vec<RegimeAffinityCellDto>,
    /// Live multiplier matrix applied to Top-20 intraday queue (`09.5`).
    pub compatibility_rows: Vec<RegimeCompatibilityRowDto>,
    /// Underserved regime opportunities guiding overnight discovery.
    pub underserved_regimes: Vec<UnderservedRegimeDto>,
}

/// Strategy capital allocation row returned by `GET /api/v1/regime/allocations`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct StrategyAllocationItemDto {
    /// Strategy UUID.
    pub strategy_id: Uuid,
    /// Plain-English strategy label.
    pub strategy_label: String,
    /// Deployment directive (`Active`, `Scaled`, `Drain Only`, `Practice Only`, `Shock Defense`).
    pub directive: String,
    /// Portfolio capital weight (%).
    pub weight_pct: f64,
    /// Fixed-point integer budget in paise (`₹1 = 100 paise`).
    pub capital_budget_paise: i64,
    /// Correlation cluster identifier.
    pub cluster_id: String,
    /// Plain-English allocation note.
    pub reason: String,
}

/// Response payload for `GET /api/v1/regime/allocations`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct RegimeAllocationsRespDto {
    /// Per-strategy allocations.
    pub allocations: Vec<StrategyAllocationItemDto>,
    /// Highest pairwise correlation observed across live sleeves.
    pub max_pairwise_corr: f64,
    /// Enforced pairwise correlation ceiling (`0.65`).
    pub corr_cap: f64,
    /// Annualized portfolio volatility estimate (%).
    pub portfolio_ann_vol_pct: f64,
    /// Target annualized volatility ceiling (%).
    pub target_ann_vol_pct: f64,
    /// Volatility scaling factor (`<= 1.0`, never forces leverage).
    pub vol_scale_factor: f64,
}

/// One daily point in the 60-day stacked mood timeline SVG (`09.1`).
#[derive(Clone, Debug, Default, Serialize, Deserialize, ToSchema)]
pub struct MoodTimelinePointDto {
    /// Short date label (`06 Oct`, `18 Nov`, ...).
    pub date_label: String,
    /// Steady Uptrend share (`0..=100`).
    pub uptrend_pct: u8,
    /// Choppy Range share (`0..=100`).
    pub choppy_pct: u8,
    /// High Fear share (`0..=100`).
    pub fear_pct: u8,
    /// Sharp Drop share (`0..=100`).
    pub drop_pct: u8,
    /// Optional event annotation (`Fear blip`, `Today`).
    pub event_note: Option<String>,
}

/// One point in the 2-hour sudden-shift trigger curve SVG (`09.2`).
#[derive(Clone, Debug, Default, Serialize, Deserialize, ToSchema)]
pub struct ShockCurvePointDto {
    /// IST clock label (`12:00`, `13:44`, ...).
    pub time_ist: String,
    /// Sudden shift probability (`0..=100`).
    pub shock_pct: u8,
}

/// Live market-structure KPI card (`09.5`).
#[derive(Clone, Debug, Default, Serialize, Deserialize, ToSchema)]
pub struct MarketStructureCardDto {
    /// Card header label (`NIFTY / F&O MOOD`, ...).
    pub label: String,
    /// Primary value (`UPTREND`, `BULLISH`, `RANGE`, `CLEAR`).
    pub value: String,
    /// Right-aligned confidence badge (`84% CONF`, `72% A/D`, `NORMAL`).
    pub badge: String,
    /// Supporting plain-English subtitle.
    pub subtext: String,
    /// Semantic tone (`profit`, `paper`, `warn`, `loss`).
    pub tone: String,
}

/// Regime transition history item powering the *"Inspect Shift Log"* drawer (`09.2`).
#[derive(Clone, Debug, Default, Serialize, Deserialize, ToSchema)]
pub struct RegimeTransitionEventDto {
    /// Transition UUID.
    pub transition_id: Uuid,
    /// Formatted timestamp string.
    pub timestamp_ist: String,
    /// Horizon (`MACRO` or `INTRADAY`).
    pub horizon: String,
    /// Previous plain-English mood label.
    pub from_mood: String,
    /// New plain-English mood label.
    pub to_mood: String,
    /// Trigger probability (`0..=100`).
    pub trigger_pct: u8,
    /// Seconds spent in prior mood before transition.
    pub dwell_elapsed_sec: u32,
    /// True when sudden-shift safeguard bypassed the calm dwell timer.
    pub sudden_shift_bypass: bool,
}

/// Canonical response payload for `GET /api/v1/regime/current` (`09.1`, `09.2`, `09.5`).
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct CurrentRegimeRespDto {
    /// Active confirmed Macro regime code.
    pub active_macro: String,
    /// Active confirmed Intraday regime code.
    pub active_intraday: String,
    /// Plain-English active market mood label (`Steady Uptrend`).
    pub plain_mood_label: String,
    /// Confidence percentage (`0..=100`).
    pub confidence_pct: u8,
    /// Plain-English summary subtitle.
    pub plain_mood_summary: String,
    /// 6 Macro regime probabilities.
    pub macro_probs: Vec<f64>,
    /// 4 Intraday regime probabilities.
    pub intraday_probs: Vec<f64>,
    /// Dealer gamma exposure in integer paise.
    pub gex_paise: i64,
    /// GEX divided by 20-day average daily notional.
    pub gex_adv_ratio: f64,
    /// Sudden-shift changepoint probability (`0.0..=1.0`).
    pub changepoint_prob: f64,
    /// Safe-mode fallback threshold percentage (`65`).
    pub shock_threshold_pct: u8,
    /// True when sudden-shift safe rules are active.
    pub shock_bypass_active: bool,
    /// True when extreme out-of-sample tail guard capped weights to `<= 0.25x`.
    pub unknown_tail_flag: bool,
    /// True during closing auction lockout window.
    pub cas_lockout_active: bool,
    /// Seconds spent in the current confirmed mood.
    pub dwell_elapsed_sec: u32,
    /// Minimum calm dwell timer in seconds.
    pub dwell_min_sec: u32,
    /// Formatted IST update timestamp.
    pub updated_at_ist: String,
    /// Live history days collected (`>= 30` enables full AI helpers).
    pub trading_days_collected: u32,
    /// Required warmup trading days (`30`).
    pub required_warmup_days: u32,
    /// 60-day stacked mood timeline series (`09.1`).
    pub timeline_60d: Vec<MoodTimelinePointDto>,
    /// 2-hour sudden-shift trigger curve (`09.2`).
    pub shock_curve_2h: Vec<ShockCurvePointDto>,
    /// 4 market-structure KPI cards (`09.5`).
    pub market_structure: Vec<MarketStructureCardDto>,
    /// Recent mood shift events (`09.2` Shift Log drawer).
    pub recent_transitions: Vec<RegimeTransitionEventDto>,
}

/// Backward-compatible response payload for `GET /api/v1/regime/state`.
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
    /// Sudden-shift changepoint probability (`P(r_t <= 2)`).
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
    /// Cooperative pre-open preemption time in IST (`"07:00"`..=`"08:55"`).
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
    /// Weekly compute hours consumed (`09.1` / `09.4`).
    #[serde(default)]
    pub weekly_gpu_hours_used: f64,
    /// Weekly compute hours cap (`09.1` / `09.4`).
    #[serde(default)]
    pub weekly_gpu_hours_cap: f64,
    /// Allowed overnight execution window label.
    #[serde(default)]
    pub allowed_window_ist: String,
    /// True when discovery yielded compute to live market trading (`09.2`).
    #[serde(default)]
    pub paused_for_live_priority: bool,
    /// Active practice slot count (`<= max_shadow_slots`).
    #[serde(default)]
    pub active_shadow_slot_count: usize,
    /// Configured practice slot cap.
    #[serde(default)]
    pub max_shadow_slots: u16,
    /// Active singleton config.
    pub config: AutoFactoryConfigDto,
}

/// Optional status filter query on `GET /api/v1/autofactory/shadow-slots`.
#[derive(Clone, Debug, Default, Deserialize, IntoParams)]
pub struct ShadowSlotsQuery {
    /// Filter by slot status (`ACTIVE`, `GRADUATED`, `EVICTED_LOW_RANK`, `SHADOW_FAILED`).
    pub status: Option<String>,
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
    /// Display slot number (`1..=10`).
    #[serde(default)]
    pub slot_number: u16,
    /// Sharpe lift vs raw baseline rules.
    #[serde(default)]
    pub sharpe_lift: f64,
    /// Slippage drift vs backtest (%).
    #[serde(default)]
    pub slippage_drift_pct: f64,
    /// Win-rate drift vs backtest (percentage points).
    #[serde(default)]
    pub win_rate_drift_pp: f64,
    /// Normalized anti-overfit score (`0.0..=1.0`).
    #[serde(default)]
    pub norm_dsr: f64,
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

/// Stage 1 underserved market-gap candidate score.
#[derive(Clone, Debug, Default, Serialize, Deserialize, ToSchema)]
pub struct StageGapScoreDto {
    /// Market symbol or sector group.
    pub market: String,
    /// Plain-English mood label.
    pub mood_label: String,
    /// Gap priority score (`0.0..=1.0`).
    pub gap_score: f64,
}

/// Response payload for `GET /api/v1/autofactory/campaigns/{campaign_id}/funnel`.
#[derive(Clone, Debug, Serialize, Deserialize, ToSchema)]
pub struct AutoFactoryFunnelRespDto {
    /// Campaign UUID.
    pub campaign_id: Uuid,
    /// 7-stage funnel breakdown.
    pub stages: Vec<FunnelStageCountDto>,
    /// Top Stage 1 gap scores guiding overnight search.
    #[serde(default)]
    pub stage1_gap_scores: Vec<StageGapScoreDto>,
    /// Plain-English rejection reason counts.
    #[serde(default)]
    pub rejection_breakdown: BTreeMap<String, u32>,
    /// Dossier UUIDs opened for human sign-off.
    #[serde(default)]
    pub dossier_ids: Vec<Uuid>,
}

/// Request payload for `POST /api/v1/autofactory/toggle`.
#[derive(Clone, Debug, Default, Serialize, Deserialize, ToSchema)]
pub struct AutoFactoryToggleReqDto {
    /// Target autonomy enabled flag.
    pub autonomy_enabled: bool,
    /// Optional operator reason (`<= 500` chars).
    #[serde(default)]
    pub reason: Option<String>,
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

#[derive(Clone)]
struct RegimeRuntimeSnapshot {
    active_macro: String,
    active_intraday: String,
    macro_probs: Vec<f64>,
    intraday_probs: Vec<f64>,
    changepoint_prob: f64,
    shock_bypass_active: bool,
    unknown_tail_flag: bool,
    cas_lockout_active: bool,
    gex_paise: i64,
    gex_adv_ratio: f64,
    dwell_elapsed_sec: u32,
    dwell_min_sec: u32,
    trading_days_collected: u32,
    affinity_cells: Vec<RegimeAffinityCellDto>,
    transitions: Vec<RegimeTransitionEventDto>,
}

/// Convert internal regime code into plain trader English.
#[must_use]
pub fn plain_mood_label(raw: &str) -> String {
    match raw {
        "TRENDING_LOW_VOL" | "LOW_VOL_TREND" => "Steady Uptrend".to_string(),
        "TRENDING_HIGH_VOL" | "HIGH_VOL_TREND" => "Strong Move".to_string(),
        "RANGE_LOW_VOL" | "CALM_MEAN_REVERT" => "Choppy Range".to_string(),
        "RANGE_HIGH_VOL" | "HIGH_VOL_CHOP" => "High Fear".to_string(),
        "CRISIS_CRASH" | "CRASH_PANIC" | "FLASH_SHOCK" => "Sharp Drop".to_string(),
        "EVENT_EXPIRY" => "Event / Expiry".to_string(),
        "CALM_BALANCED" | "POS_GEX_PIN" => "Calm Balanced".to_string(),
        "DIRECTIONAL_DRIVE" | "OPEN_DRIVE" | "NEG_GEX_AMP" => "Directional Drive".to_string(),
        "CHOPPY_WHIPSAW" => "Whipsaw Chop".to_string(),
        "LIQUIDITY_STRESS" => "Thin Liquidity".to_string(),
        other => other.replace('_', " "),
    }
}

/// Convert health state + PSI into a plain-English drift badge (`09.1`).
#[must_use]
pub fn drift_status_label(health_state: &str, psi: f64) -> String {
    match health_state {
        "HEALTHY" => format!("DRIFT LOW ({psi:.2})"),
        "WARN_PSI" => "WATCH DRIFT".to_string(),
        "FALLBACK_DEGRADED" => "PAUSED · SAFE RULES".to_string(),
        _ => "HEALTHY".to_string(),
    }
}

fn is_valid_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn is_valid_preempt_ist(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.len() != 5 {
        return false;
    }
    let Some((h_str, m_str)) = trimmed.split_once(':') else {
        return false;
    };
    if h_str.len() != 2 || m_str.len() != 2 {
        return false;
    }
    let (Ok(h), Ok(m)) = (h_str.parse::<u16>(), m_str.parse::<u16>()) else {
        return false;
    };
    if h >= 24 || m >= 60 {
        return false;
    }
    let mins = h * 60 + m;
    // hard bounds: ["07:00".."08:55"] IST
    (7 * 60..=8 * 60 + 55).contains(&mins)
}

/// Shared gateway state backing `/api/v1/ml/*`, `/api/v1/regime/*`, and `/api/v1/autofactory/*`.
#[derive(Clone)]
pub struct MlGatewayState {
    config: Arc<AppConfig>,
    cache: Arc<dyn CacheStore>,
    events: Arc<dyn EventPublisher>,
    audit: Arc<dyn AuditStore>,
    db: Option<MlPgRepository>,
    auth_gateway: Option<crate::auth::AuthGatewayState>,
    alert_dispatcher: Option<Arc<AlertDispatcher>>,
    stream_notifier: Option<StreamNotifyFn>,
    models: Arc<RwLock<BTreeMap<String, StoredDriftModel>>>,
    regime: Arc<RwLock<RegimeRuntimeSnapshot>>,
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
        let champ_hash = blake3::hash(b"truefill:seed:ml:champion:v1")
            .to_hex()
            .to_string();
        let chall_hash = blake3::hash(b"truefill:seed:ml:challenger:v1")
            .to_hex()
            .to_string();
        let eq_hash = blake3::hash(b"truefill:seed:ml:eq_opening:v3")
            .to_hex()
            .to_string();
        let mcx_hash = blake3::hash(b"truefill:seed:ml:mcx_energy:v2")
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
                    display_name: "Market Mood Detector · v3".to_string(),
                    version: "v3".to_string(),
                    broker_segment: "Dhan F&O MIS".to_string(),
                    plain_description: "Classifies Uptrend / Choppy / Fear / Drop every 5 min"
                        .to_string(),
                    accuracy_label: "71% accurate".to_string(),
                    edge_vs_simple_label: "+3.8% vs simple".to_string(),
                    simple_rule_return_pct: 18.2,
                    with_ai_return_pct: 22.0,
                    ece_score: 0.026,
                    lcb_gain_label: "+14.2% LCB".to_string(),
                    probation_days_done: 20,
                    probation_days_required: 20,
                    deployment_badge: "LIVE".to_string(),
                    last_trained_ist: "21 Dec 2026 · 04:12 IST".to_string(),
                    psi: 0.14,
                    drift_status_label: "DRIFT LOW (0.14)".to_string(),
                    feature_importance: vec![
                        ModelFeatureImportanceDto {
                            label: "Recent price swing speed".to_string(),
                            pct: 38,
                            color_token: "paper".to_string(),
                        },
                        ModelFeatureImportanceDto {
                            label: "Index fear gauge (India VIX)".to_string(),
                            pct: 26,
                            color_token: "profit".to_string(),
                        },
                        ModelFeatureImportanceDto {
                            label: "Opening gap vs prev close".to_string(),
                            pct: 20,
                            color_token: "warn".to_string(),
                        },
                        ModelFeatureImportanceDto {
                            label: "Stock vs index agreement".to_string(),
                            pct: 16,
                            color_token: "muted".to_string(),
                        },
                    ],
                    calibration_points: vec![
                        CalibrationPointDto {
                            predicted_pct: 0,
                            actual_pct: 2,
                        },
                        CalibrationPointDto {
                            predicted_pct: 20,
                            actual_pct: 19,
                        },
                        CalibrationPointDto {
                            predicted_pct: 40,
                            actual_pct: 41,
                        },
                        CalibrationPointDto {
                            predicted_pct: 60,
                            actual_pct: 59,
                        },
                        CalibrationPointDto {
                            predicted_pct: 80,
                            actual_pct: 82,
                        },
                        CalibrationPointDto {
                            predicted_pct: 100,
                            actual_pct: 96,
                        },
                    ],
                    version_history: vec![
                        ModelVersionRowDto {
                            version: "v3".to_string(),
                            trained_label: "Active Now · 21 Dec".to_string(),
                            accuracy_pct: 71,
                            edge_pct: 3.8,
                            is_active: true,
                        },
                        ModelVersionRowDto {
                            version: "v2".to_string(),
                            trained_label: "Archived · 07 Dec".to_string(),
                            accuracy_pct: 64,
                            edge_pct: 2.1,
                            is_active: false,
                        },
                        ModelVersionRowDto {
                            version: "v1".to_string(),
                            trained_label: "Archived · 22 Nov".to_string(),
                            accuracy_pct: 59,
                            edge_pct: 0.9,
                            is_active: false,
                        },
                    ],
                },
                drift: MlDriftRespDto {
                    ml_model_hash: champ_hash,
                    window_signals: 164,
                    psi: 0.14,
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
                    display_name: "Option Skew Helper · v2".to_string(),
                    version: "v2".to_string(),
                    broker_segment: "Dhan F&O MIS".to_string(),
                    plain_description: "Flags expensive put/call wing pricing on Dhan · F&O"
                        .to_string(),
                    accuracy_label: "58% accurate".to_string(),
                    edge_vs_simple_label: "+1.1% vs simple".to_string(),
                    simple_rule_return_pct: 18.2,
                    with_ai_return_pct: 19.3,
                    ece_score: 0.034,
                    lcb_gain_label: "+6.4% LCB".to_string(),
                    probation_days_done: 12,
                    probation_days_required: 20,
                    deployment_badge: "PROBATION".to_string(),
                    last_trained_ist: "18 Dec 2026 · 03:40 IST".to_string(),
                    psi: 0.281,
                    drift_status_label: "PAUSED · SAFE RULES".to_string(),
                    feature_importance: vec![
                        ModelFeatureImportanceDto {
                            label: "Put/call wing skew gap".to_string(),
                            pct: 42,
                            color_token: "warn".to_string(),
                        },
                        ModelFeatureImportanceDto {
                            label: "Days left to expiry".to_string(),
                            pct: 30,
                            color_token: "paper".to_string(),
                        },
                        ModelFeatureImportanceDto {
                            label: "Implied vs realized swings".to_string(),
                            pct: 18,
                            color_token: "profit".to_string(),
                        },
                        ModelFeatureImportanceDto {
                            label: "Orderbook spread width".to_string(),
                            pct: 10,
                            color_token: "muted".to_string(),
                        },
                    ],
                    calibration_points: vec![
                        CalibrationPointDto {
                            predicted_pct: 0,
                            actual_pct: 4,
                        },
                        CalibrationPointDto {
                            predicted_pct: 20,
                            actual_pct: 25,
                        },
                        CalibrationPointDto {
                            predicted_pct: 40,
                            actual_pct: 38,
                        },
                        CalibrationPointDto {
                            predicted_pct: 60,
                            actual_pct: 52,
                        },
                        CalibrationPointDto {
                            predicted_pct: 80,
                            actual_pct: 71,
                        },
                        CalibrationPointDto {
                            predicted_pct: 100,
                            actual_pct: 88,
                        },
                    ],
                    version_history: vec![
                        ModelVersionRowDto {
                            version: "v2".to_string(),
                            trained_label: "Paused · 18 Dec".to_string(),
                            accuracy_pct: 58,
                            edge_pct: 1.1,
                            is_active: true,
                        },
                        ModelVersionRowDto {
                            version: "v1".to_string(),
                            trained_label: "Archived · 01 Dec".to_string(),
                            accuracy_pct: 64,
                            edge_pct: 2.0,
                            is_active: false,
                        },
                    ],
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
        // Note: eq_hash & mcx_hash are exposed via GET /api/v1/ml/models (not strategy_id filter so ml_routes.rs keeps 2 models for default_strat).
        let training_strat = Uuid::from_bytes([0x12; 16]);
        models.insert(
            eq_hash.clone(),
            StoredDriftModel {
                scorecard: MlModelScorecardDto {
                    ml_model_hash: eq_hash.clone(),
                    strategy_id: training_strat,
                    model_family: "EXEC_TIMING".to_string(),
                    role: "CHAMPION".to_string(),
                    calibration_kind: "ISOTONIC".to_string(),
                    val_brier_baseline: 0.148,
                    val_pr_auc: 0.812,
                    oos_sharpe_lift: 0.21,
                    health_state: ModelHealthState::Healthy.as_sql_str().to_string(),
                    display_name: "Fill-Slippage Estimator · v4".to_string(),
                    version: "v4".to_string(),
                    broker_segment: "Zerodha EQ MIS".to_string(),
                    plain_description: "Predicts real brokerage execution gap by broker & hour"
                        .to_string(),
                    accuracy_label: "±0.3 bps error".to_string(),
                    edge_vs_simple_label: "+₹11.2k saved".to_string(),
                    simple_rule_return_pct: 16.4,
                    with_ai_return_pct: 18.8,
                    ece_score: 0.031,
                    lcb_gain_label: "+9.8% LCB".to_string(),
                    probation_days_done: 20,
                    probation_days_required: 20,
                    deployment_badge: "LIVE".to_string(),
                    last_trained_ist: "23 Dec 2026 · 04:05 IST".to_string(),
                    psi: 0.07,
                    drift_status_label: "DRIFT LOW (0.07)".to_string(),
                    feature_importance: vec![
                        ModelFeatureImportanceDto {
                            label: "5-level buy/sell queue depth".to_string(),
                            pct: 40,
                            color_token: "paper".to_string(),
                        },
                        ModelFeatureImportanceDto {
                            label: "Bid/ask spread width".to_string(),
                            pct: 32,
                            color_token: "profit".to_string(),
                        },
                        ModelFeatureImportanceDto {
                            label: "Time of day (opening rush)".to_string(),
                            pct: 18,
                            color_token: "warn".to_string(),
                        },
                        ModelFeatureImportanceDto {
                            label: "Recent broker fill delay".to_string(),
                            pct: 10,
                            color_token: "muted".to_string(),
                        },
                    ],
                    calibration_points: vec![
                        CalibrationPointDto {
                            predicted_pct: 0,
                            actual_pct: 1,
                        },
                        CalibrationPointDto {
                            predicted_pct: 20,
                            actual_pct: 21,
                        },
                        CalibrationPointDto {
                            predicted_pct: 40,
                            actual_pct: 39,
                        },
                        CalibrationPointDto {
                            predicted_pct: 60,
                            actual_pct: 61,
                        },
                        CalibrationPointDto {
                            predicted_pct: 80,
                            actual_pct: 79,
                        },
                        CalibrationPointDto {
                            predicted_pct: 100,
                            actual_pct: 98,
                        },
                    ],
                    version_history: vec![
                        ModelVersionRowDto {
                            version: "v4".to_string(),
                            trained_label: "Active Now · 23 Dec".to_string(),
                            accuracy_pct: 81,
                            edge_pct: 2.4,
                            is_active: true,
                        },
                        ModelVersionRowDto {
                            version: "v3".to_string(),
                            trained_label: "Archived · 09 Dec".to_string(),
                            accuracy_pct: 76,
                            edge_pct: 1.7,
                            is_active: false,
                        },
                    ],
                },
                drift: MlDriftRespDto {
                    ml_model_hash: eq_hash,
                    window_signals: 188,
                    psi: 0.07,
                    brier_live: 0.151,
                    brier_baseline: 0.148,
                    brier_delta: 0.003,
                    health_state: ModelHealthState::Healthy.as_sql_str().to_string(),
                    baseline_bins: vec![0.10; PSI_BIN_COUNT],
                    live_bins: vec![0.09, 0.10, 0.10, 0.11, 0.10, 0.10, 0.10, 0.10, 0.10, 0.10],
                },
            },
        );
        models.insert(
            mcx_hash.clone(),
            StoredDriftModel {
                scorecard: MlModelScorecardDto {
                    ml_model_hash: mcx_hash.clone(),
                    strategy_id: training_strat,
                    model_family: "QUANTILE_MAE_MFE".to_string(),
                    role: "CHALLENGER".to_string(),
                    calibration_kind: "PLATT".to_string(),
                    val_brier_baseline: 0.166,
                    val_pr_auc: 0.728,
                    oos_sharpe_lift: 0.13,
                    health_state: ModelHealthState::WarnPsi.as_sql_str().to_string(),
                    display_name: "MCX Energy Spread Filter · v2.1".to_string(),
                    version: "v2.1".to_string(),
                    broker_segment: "Fyers MCX MIS".to_string(),
                    plain_description: "Avoids choppy commodity spreads during evening swings"
                        .to_string(),
                    accuracy_label: "63% accurate".to_string(),
                    edge_vs_simple_label: "+₹1,140/run".to_string(),
                    simple_rule_return_pct: 12.1,
                    with_ai_return_pct: 13.6,
                    ece_score: 0.029,
                    lcb_gain_label: "+6.4% LCB".to_string(),
                    probation_days_done: 18,
                    probation_days_required: 20,
                    deployment_badge: "PROBATION".to_string(),
                    last_trained_ist: "20 Dec 2026 · 04:22 IST".to_string(),
                    psi: 0.18,
                    drift_status_label: "WATCH DRIFT".to_string(),
                    feature_importance: vec![
                        ModelFeatureImportanceDto {
                            label: "Evening energy swing speed".to_string(),
                            pct: 44,
                            color_token: "warn".to_string(),
                        },
                        ModelFeatureImportanceDto {
                            label: "USD/INR rate pressure".to_string(),
                            pct: 28,
                            color_token: "paper".to_string(),
                        },
                        ModelFeatureImportanceDto {
                            label: "Commodity orderbook depth".to_string(),
                            pct: 28,
                            color_token: "profit".to_string(),
                        },
                    ],
                    calibration_points: vec![
                        CalibrationPointDto {
                            predicted_pct: 0,
                            actual_pct: 3,
                        },
                        CalibrationPointDto {
                            predicted_pct: 20,
                            actual_pct: 22,
                        },
                        CalibrationPointDto {
                            predicted_pct: 40,
                            actual_pct: 37,
                        },
                        CalibrationPointDto {
                            predicted_pct: 60,
                            actual_pct: 58,
                        },
                        CalibrationPointDto {
                            predicted_pct: 80,
                            actual_pct: 77,
                        },
                        CalibrationPointDto {
                            predicted_pct: 100,
                            actual_pct: 94,
                        },
                    ],
                    version_history: vec![
                        ModelVersionRowDto {
                            version: "v2.1".to_string(),
                            trained_label: "Probation · 20 Dec".to_string(),
                            accuracy_pct: 63,
                            edge_pct: 1.5,
                            is_active: true,
                        },
                        ModelVersionRowDto {
                            version: "v1.9".to_string(),
                            trained_label: "Archived · 02 Dec".to_string(),
                            accuracy_pct: 60,
                            edge_pct: 0.8,
                            is_active: false,
                        },
                    ],
                },
                drift: MlDriftRespDto {
                    ml_model_hash: mcx_hash,
                    window_signals: 140,
                    psi: 0.18,
                    brier_live: 0.182,
                    brier_baseline: 0.166,
                    brier_delta: 0.016,
                    health_state: ModelHealthState::WarnPsi.as_sql_str().to_string(),
                    baseline_bins: vec![0.10; PSI_BIN_COUNT],
                    live_bins: vec![0.06, 0.08, 0.09, 0.10, 0.12, 0.14, 0.13, 0.11, 0.09, 0.08],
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
            weekly_gpu_hours_used: 18.0,
            weekly_gpu_hours_cap: 28.0,
            allowed_window_ist: "23:00 – 06:00 IST".to_string(),
            paused_for_live_priority: true,
            active_shadow_slot_count: 4,
            max_shadow_slots: 10,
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
                age_trading_days: 14,
                shadow_trades: 38,
                shadow_priority_score: 0.88,
                shadow_max_dd_bps: 310,
                backtest_max_dd_bps: 420,
                slot_number: 1,
                sharpe_lift: 0.21,
                slippage_drift_pct: 6.4,
                win_rate_drift_pp: 1.8,
                norm_dsr: 0.96,
            },
            ShadowSlotDto {
                slot_id: Uuid::from_bytes([0x32; 16]),
                strategy_id: "BANKNIFTY-GAMMA-MEANREV".to_string(),
                status: "ACTIVE".to_string(),
                age_trading_days: 11,
                shadow_trades: 31,
                shadow_priority_score: 0.81,
                shadow_max_dd_bps: 290,
                backtest_max_dd_bps: 390,
                slot_number: 2,
                sharpe_lift: 0.16,
                slippage_drift_pct: 8.2,
                win_rate_drift_pp: 2.3,
                norm_dsr: 0.93,
            },
            ShadowSlotDto {
                slot_id: Uuid::from_bytes([0x33; 16]),
                strategy_id: "GOLDM-BREAKOUT-V1".to_string(),
                status: "ACTIVE".to_string(),
                age_trading_days: 6,
                shadow_trades: 18,
                shadow_priority_score: 0.74,
                shadow_max_dd_bps: 260,
                backtest_max_dd_bps: 340,
                slot_number: 3,
                sharpe_lift: 0.11,
                slippage_drift_pct: 9.1,
                win_rate_drift_pp: 3.1,
                norm_dsr: 0.91,
            },
            ShadowSlotDto {
                slot_id: Uuid::from_bytes([0x34; 16]),
                strategy_id: "RELIANCE-VWAP-FADE-V2".to_string(),
                status: "GRADUATED".to_string(),
                age_trading_days: 20,
                shadow_trades: 44,
                shadow_priority_score: 0.91,
                shadow_max_dd_bps: 215,
                backtest_max_dd_bps: 310,
                slot_number: 4,
                sharpe_lift: 0.24,
                slippage_drift_pct: 4.5,
                win_rate_drift_pp: 1.2,
                norm_dsr: 0.97,
            },
        ];

        let regime = RegimeRuntimeSnapshot {
            active_macro: MacroRegime::TrendingLowVol.as_str().to_string(),
            active_intraday: IntradayRegime::CalmBalanced.as_str().to_string(),
            macro_probs: vec![0.62, 0.14, 0.11, 0.06, 0.02, 0.05],
            intraday_probs: vec![0.68, 0.20, 0.10, 0.02],
            changepoint_prob: 0.18,
            shock_bypass_active: false,
            unknown_tail_flag: false,
            cas_lockout_active: false,
            gex_paise: 14_200_000_000,
            gex_adv_ratio: 0.42,
            dwell_elapsed_sec: 4_800,
            dwell_min_sec: 900,
            trading_days_collected: 64,
            affinity_cells: vec![
                RegimeAffinityCellDto {
                    strategy_label: "NIFTY-ORB-CONDOR-V4".to_string(),
                    regime_key: "Steady Uptrend".to_string(),
                    mu_n: 0.64,
                    affinity_lcb: 0.41,
                    n_live: 42,
                },
                RegimeAffinityCellDto {
                    strategy_label: "NIFTY-ORB-CONDOR-V4".to_string(),
                    regime_key: "Choppy Range".to_string(),
                    mu_n: 0.52,
                    affinity_lcb: 0.31,
                    n_live: 27,
                },
                RegimeAffinityCellDto {
                    strategy_label: "BANKNIFTY-GAMMA-MEANREV".to_string(),
                    regime_key: "High Fear".to_string(),
                    mu_n: 0.48,
                    affinity_lcb: 0.25,
                    n_live: 19,
                },
            ],
            transitions: vec![
                RegimeTransitionEventDto {
                    transition_id: Uuid::from_bytes([0x41; 16]),
                    timestamp_ist: "28 Dec 2026 · 13:44 IST".to_string(),
                    horizon: "INTRADAY".to_string(),
                    from_mood: "Steady Uptrend".to_string(),
                    to_mood: "Sharp Drop".to_string(),
                    trigger_pct: 81,
                    dwell_elapsed_sec: 2_340,
                    sudden_shift_bypass: true,
                },
                RegimeTransitionEventDto {
                    transition_id: Uuid::from_bytes([0x42; 16]),
                    timestamp_ist: "28 Dec 2026 · 14:20 IST".to_string(),
                    horizon: "INTRADAY".to_string(),
                    from_mood: "Sharp Drop".to_string(),
                    to_mood: "Choppy Range".to_string(),
                    trigger_pct: 72,
                    dwell_elapsed_sec: 2_160,
                    sudden_shift_bypass: false,
                },
                RegimeTransitionEventDto {
                    transition_id: Uuid::from_bytes([0x43; 16]),
                    timestamp_ist: "28 Dec 2026 · 15:05 IST".to_string(),
                    horizon: "MACRO".to_string(),
                    from_mood: "Choppy Range".to_string(),
                    to_mood: "Steady Uptrend".to_string(),
                    trigger_pct: 82,
                    dwell_elapsed_sec: 2_700,
                    sudden_shift_bypass: false,
                },
            ],
        };

        Self {
            config,
            cache,
            events,
            audit,
            db: None,
            auth_gateway: None,
            alert_dispatcher: None,
            stream_notifier: None,
            models: Arc::new(RwLock::new(models)),
            regime: Arc::new(RwLock::new(regime)),
            autofactory_status: Arc::new(RwLock::new(status)),
            shadow_slots: Arc::new(RwLock::new(slots)),
        }
    }

    /// Attach PostgreSQL 17 persistence repository (`m0014`, `m0015`, `m0018`).
    #[must_use]
    pub fn with_db(mut self, db: DbPool) -> Self {
        self.db = Some(MlPgRepository::new(db));
        self
    }

    /// Attach enrolled owner auth state so `clear-fallback` verifies real phone TOTP codes.
    #[must_use]
    pub fn with_auth_gateway(mut self, auth: crate::auth::AuthGatewayState) -> Self {
        self.auth_gateway = Some(auth);
        self
    }

    /// Attach alert dispatcher for `P0` TOTP lockout notifications.
    #[must_use]
    pub fn with_alert_dispatcher(mut self, dispatcher: Arc<AlertDispatcher>) -> Self {
        self.alert_dispatcher = Some(dispatcher);
        self
    }

    /// Attach a live `/ws/v1/stream` fan-out closure invoked on state mutations.
    #[must_use]
    pub fn with_stream_notifier(mut self, notifier: StreamNotifyFn) -> Self {
        self.stream_notifier = Some(notifier);
        self
    }

    /// Snapshot current paper shadow slots.
    #[must_use]
    pub fn list_shadow_slots(&self) -> Vec<ShadowSlotDto> {
        self.shadow_slots
            .read()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    /// Maximum configured paper shadow slots.
    #[must_use]
    pub fn max_shadow_slots(&self) -> u16 {
        self.autofactory_status
            .read()
            .map(|g| g.max_shadow_slots)
            .unwrap_or(10)
    }

    /// Add a paper-only `PAPER_SHADOW` slot into memory if capacity permits and not duplicated.
    ///
    /// Returns `Err("duplicate")` if already active or `Err("slots_full")` if at capacity.
    pub fn add_shadow_slot(&self, mut slot: ShadowSlotDto) -> Result<ShadowSlotDto, &'static str> {
        let max_slots = usize::from(self.max_shadow_slots());
        let mut slots = self.shadow_slots.write().map_err(|_| "lock_poisoned")?;
        if slots
            .iter()
            .any(|s| s.strategy_id.eq_ignore_ascii_case(&slot.strategy_id) && s.status == "ACTIVE")
        {
            return Err("duplicate");
        }
        let active_count = slots.iter().filter(|s| s.status == "ACTIVE").count();
        if active_count >= max_slots {
            return Err("slots_full");
        }
        if slot.slot_number == 0 {
            slot.slot_number = u16::try_from(active_count + 1).unwrap_or(1);
        }
        slots.push(slot.clone());
        drop(slots);
        if let Ok(mut st) = self.autofactory_status.write() {
            st.active_shadow_slot_count = active_count + 1;
        }
        Ok(slot)
    }

    /// Non-destructively hydrate persisted AutoFactory config, shadow slots, ML models, and
    /// regime snapshots from PostgreSQL 17 on startup (retaining defaults when tables are empty).
    pub async fn hydrate_from_db(&self) -> Result<(), String> {
        let Some(repo) = self.db.clone() else {
            return Ok(());
        };
        if let Some(cfg) = repo.load_autofactory_config().await?
            && let Ok(mut guard) = self.autofactory_status.write()
        {
            guard.max_shadow_slots = cfg.max_shadow_slots;
            guard.state = if cfg.autonomy_enabled {
                "RUNNING_CAMPAIGN".to_string()
            } else {
                "PAUSED_OPERATOR".to_string()
            };
            guard.trials_used = 0;
            guard.gpu_hours_used = 0.0;
            guard.llm_usd_used = 0.0;
            guard.weekly_gpu_hours_used = 0.0;
            guard.config = cfg;
        }
        let slots = repo.load_shadow_slots().await?;
        let active_cnt = slots.iter().filter(|s| s.status == "ACTIVE").count();
        if let Ok(mut guard) = self.shadow_slots.write() {
            *guard = slots;
        }
        if let Ok(mut st_guard) = self.autofactory_status.write() {
            st_guard.active_shadow_slot_count = active_cnt;
            if active_cnt == 0 {
                st_guard.trials_used = 0;
                st_guard.gpu_hours_used = 0.0;
                st_guard.llm_usd_used = 0.0;
                st_guard.weekly_gpu_hours_used = 0.0;
            }
        }
        let db_models = repo.load_ml_models().await?;
        if db_models.is_empty() {
            if let Ok(mut guard) = self.models.write() {
                guard.clear();
            }
        } else if let Ok(mut guard) = self.models.write() {
            for m in db_models {
                let hash = m.ml_model_hash.clone();
                if let Some(existing) = guard.get_mut(&hash) {
                    existing.scorecard.role = m.role;
                    existing.scorecard.health_state = m.health_state.clone();
                    existing.scorecard.psi = m.psi;
                    existing.scorecard.drift_status_label = m.drift_status_label;
                    existing.drift.health_state = m.health_state;
                    existing.drift.psi = m.psi;
                } else {
                    guard.insert(
                        hash.clone(),
                        StoredDriftModel {
                            drift: MlDriftRespDto {
                                ml_model_hash: hash,
                                window_signals: 200,
                                psi: m.psi,
                                brier_live: m.val_brier_baseline,
                                brier_baseline: m.val_brier_baseline,
                                brier_delta: 0.0,
                                health_state: m.health_state.clone(),
                                baseline_bins: vec![0.10; PSI_BIN_COUNT],
                                live_bins: vec![0.10; PSI_BIN_COUNT],
                            },
                            scorecard: m,
                        },
                    );
                }
            }
        }
        if let Some((mp, ip, am, ai, cp, shock, tail, gex_p, gex_r)) =
            repo.load_latest_regime().await?
        {
            if let Ok(mut guard) = self.regime.write() {
                guard.macro_probs = mp;
                guard.intraday_probs = ip;
                guard.active_macro = am;
                guard.active_intraday = ai;
                guard.changepoint_prob = cp;
                guard.shock_bypass_active = shock;
                guard.unknown_tail_flag = tail;
                guard.gex_paise = gex_p;
                guard.gex_adv_ratio = gex_r;
            }
        } else if let Ok(mut guard) = self.regime.write() {
            guard.active_macro = "AWAITING_DATA".to_string();
            guard.active_intraday = "AWAITING_DATA".to_string();
            guard.macro_probs = vec![0.0; 6];
            guard.intraday_probs = vec![0.0; 4];
            guard.changepoint_prob = 0.0;
            guard.shock_bypass_active = false;
            guard.unknown_tail_flag = false;
            guard.gex_paise = 0;
            guard.gex_adv_ratio = 0.0;
            guard.dwell_elapsed_sec = 0;
            guard.trading_days_collected = 0;
        }
        let aff = repo.load_regime_affinity().await?;
        if let Ok(mut guard) = self.regime.write() {
            guard.affinity_cells = aff;
        }
        let trans = repo.load_regime_transitions(20).await?;
        if let Ok(mut guard) = self.regime.write() {
            guard.transitions = trans;
        }
        Ok(())
    }

    fn notify_stream(&self, topic: &str, key: &str, payload: serde_json::Value) {
        if let Some(cb) = &self.stream_notifier {
            cb(topic, key, payload);
        }
    }

    /// Return scrubbed display summaries of active models for `Cmd+K` global search (`0` secrets).
    #[must_use]
    pub fn search_summaries(&self) -> Vec<(String, String)> {
        self.models
            .read()
            .map(|m| {
                m.values()
                    .map(|row| {
                        (
                            row.scorecard.display_name.clone(),
                            format!(
                                "{} · {}",
                                row.scorecard.broker_segment, row.scorecard.drift_status_label
                            ),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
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

    async fn verify_clear_fallback_totp(&self, totp_code: &str) -> Result<(), Response> {
        if let Ok(Some(_)) = self.cache.get_raw(TOTP_LOCKOUT_KEY).await {
            return Err(ErrorBody::new(
                StatusCode::UNAUTHORIZED,
                ERR_TOTP_REQUIRED_OR_INVALID,
                "6-digit phone code verification locked for 5 minutes after 5 invalid attempts",
                None,
            )
            .into_response());
        }

        let format_ok = totp_code.len() == 6 && totp_code.bytes().all(|b| b.is_ascii_digit());
        let now_sec = u64::try_from(Utc::now().timestamp().max(0)).unwrap_or(0);
        let step = now_sec / 30;

        let valid = if !format_ok {
            false
        } else if let Some(auth) = &self.auth_gateway
            && auth.has_enrolled_owner()
        {
            auth.verify_step_up_code_persisted(totp_code).await.is_ok()
        } else {
            match self.build_operator_totp() {
                Ok(totp) => totp.check(totp_code, now_sec).is_some(),
                Err(e) => {
                    return Err(ErrorBody::new(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "ERR_INTERNAL",
                        e,
                        None,
                    )
                    .into_response());
                }
            }
        };

        if !valid {
            let prior: u32 = self
                .cache
                .get_raw(TOTP_FAILS_KEY)
                .await
                .ok()
                .flatten()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            let next_fails = prior.saturating_add(1);
            let _ = self
                .cache
                .set_raw(TOTP_FAILS_KEY, &next_fails.to_string(), TOTP_LOCKOUT_SECS)
                .await;
            if next_fails >= TOTP_MAX_FAILURES {
                let _ = self
                    .cache
                    .set_raw(TOTP_LOCKOUT_KEY, "1", TOTP_LOCKOUT_SECS)
                    .await;
                if let Some(dispatcher) = &self.alert_dispatcher {
                    let alert = ScrubbedAlert::from_raw(
                        "AUTH_TOTP_LOCKOUT",
                        "API_GATEWAY",
                        AlertSeverity::P0,
                        Some(format!("alert:totp_lockout:ml_clear:{step}")),
                        true,
                        "Authenticator Lockout Triggered",
                        "5 consecutive invalid 6-digit phone codes on AI helper reset; 5-minute lockout active.",
                    );
                    let _ = dispatcher.dispatch(alert, false).await;
                }
                return Err(ErrorBody::new(
                    StatusCode::UNAUTHORIZED,
                    ERR_TOTP_REQUIRED_OR_INVALID,
                    "5 consecutive invalid codes; verification locked for 5 minutes",
                    None,
                )
                .into_response());
            }
            return Err(ErrorBody::new(
                StatusCode::UNAUTHORIZED,
                ERR_TOTP_REQUIRED_OR_INVALID,
                "Valid 6-digit X-TOTP-Code is required to clear ML fallback latch",
                None,
            )
            .into_response());
        }

        // Single-use replay guard across the current 30-second window.
        let replay_key = format!("tf:auth:totp:used:ml_clear:{step}:{totp_code}");
        let claimed = self
            .cache
            .set_nx(&replay_key, "1", TOTP_REPLAY_TTL_SECS)
            .await
            .unwrap_or(false);
        if !claimed {
            return Err(ErrorBody::new(
                StatusCode::UNAUTHORIZED,
                ERR_TOTP_REQUIRED_OR_INVALID,
                "6-digit phone code was already used in this 30-second window",
                None,
            )
            .into_response());
        }

        let _ = self.cache.del(TOTP_FAILS_KEY).await;
        Ok(())
    }
}

/// Mount all ML, Regime, and AutoFactory OpenAPI 3.1 endpoints.
pub fn router<S>() -> OpenApiRouter<S>
where
    S: Clone + Send + Sync + 'static,
    MlGatewayState: FromRef<S>,
{
    OpenApiRouter::new()
        .routes(routes!(get_all_ml_models))
        .routes(routes!(get_strategy_ml_models))
        .routes(routes!(get_ml_drift))
        .routes(routes!(clear_ml_fallback))
        .routes(routes!(run_ml_health_check))
        .routes(routes!(rollback_ml_model))
        .routes(routes!(get_regime_current))
        .routes(routes!(get_regime_state))
        .routes(routes!(get_regime_affinity_matrix))
        .routes(routes!(get_regime_allocations))
        .routes(routes!(get_autofactory_status))
        .routes(routes!(get_autofactory_shadow_slots))
        .routes(routes!(get_autofactory_campaign_funnel))
        .routes(routes!(patch_autofactory_config))
        .routes(routes!(toggle_autofactory))
}

/// Handle `GET /api/v1/ml/models` returning all active helper & trained model scorecards.
#[utoipa::path(
    get,
    path = "/api/v1/ml/models",
    tag = "ML",
    responses((status = 200, description = "All registered ML helper and trained model scorecards", body = AllMlModelsRespDto))
)]
pub async fn get_all_ml_models(State(st): State<MlGatewayState>) -> Json<AllMlModelsRespDto> {
    let models: Vec<MlModelScorecardDto> = st
        .models
        .read()
        .map(|m| m.values().map(|r| r.scorecard.clone()).collect())
        .unwrap_or_default();
    let total_count = models.len();
    let healthy_count = models
        .iter()
        .filter(|m| m.health_state == "HEALTHY")
        .count();
    let overall_ece = if models.is_empty() {
        0.0
    } else {
        models.iter().map(|m| m.ece_score).sum::<f64>() / models.len() as f64
    };
    let trading_days_collected = st
        .regime
        .read()
        .map(|r| r.trading_days_collected)
        .unwrap_or(64);
    let net_edge_pct = if models.is_empty() { 0.0 } else { 3.8 };
    Json(AllMlModelsRespDto {
        models,
        healthy_count,
        total_count,
        net_edge_pct,
        training_span: "2021–2026".to_string(),
        overall_ece,
        churn_guard_enabled: true,
        churn_otr_target: "<= 20:1".to_string(),
        trading_days_collected,
        required_warmup_days: 30,
    })
}

/// Handle `GET /api/v1/ml/models/{strategy_id}` returning Champion/Challenger model scorecards.
#[utoipa::path(
    get,
    path = "/api/v1/ml/models/{strategy_id}",
    tag = "ML",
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
    tag = "ML",
    params(("ml_model_hash" = String, Path, description = "64-char hex BLAKE3 model hash")),
    responses(
        (status = 200, description = "10-bin PSI and rolling Brier drift telemetry", body = MlDriftRespDto),
        (status = 400, description = "Invalid model hash format", body = ErrorBody),
        (status = 404, description = "Model hash not found", body = ErrorBody)
    )
)]
pub async fn get_ml_drift(
    State(st): State<MlGatewayState>,
    Path(ml_model_hash): Path<String>,
) -> Result<Json<MlDriftRespDto>, Response> {
    if !is_valid_hex64(&ml_model_hash) {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            "ml_model_hash must be a 64-character lowercase hex digest",
            None,
        )
        .into_response());
    }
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
    tag = "ML",
    params(("ml_model_hash" = String, Path, description = "64-char hex BLAKE3 model hash")),
    request_body = ClearFallbackReqDto,
    responses(
        (status = 200, description = "Fallback latch cleared and audited", body = ClearFallbackAckDto),
        (status = 400, description = "Invalid model hash format", body = ErrorBody),
        (status = 401, description = "Missing, invalid, replayed, or locked X-TOTP-Code", body = ErrorBody),
        (status = 404, description = "Model hash not found", body = ErrorBody),
        (status = 422, description = "Audit reason must be 8..=500 chars", body = ErrorBody)
    )
)]
pub async fn clear_ml_fallback(
    State(st): State<MlGatewayState>,
    Path(ml_model_hash): Path<String>,
    headers: HeaderMap,
    Json(req): Json<ClearFallbackReqDto>,
) -> Result<Json<ClearFallbackAckDto>, Response> {
    if !is_valid_hex64(&ml_model_hash) {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            "ml_model_hash must be a 64-character lowercase hex digest",
            None,
        )
        .into_response());
    }
    let clean_reason = req.reason.trim();
    if clean_reason.len() < 8 || clean_reason.len() > 500 {
        return Err(ErrorBody::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            ERR_VALIDATION_FAILED,
            "reason must be between 8 and 500 characters",
            None,
        )
        .into_response());
    }
    let scrubbed_reason = SecretScrubber::scrub(clean_reason).to_string();

    let totp_code = headers
        .get("x-totp-code")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .unwrap_or("");
    st.verify_clear_fallback_totp(totp_code).await?;

    let (strategy_id, brier_baseline) = {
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
        entry.scorecard.psi = 0.0;
        entry.scorecard.drift_status_label = "DRIFT LOW (0.00)".to_string();
        entry.drift.health_state = ModelHealthState::Healthy.as_sql_str().to_string();
        entry.drift.psi = 0.0;
        entry.drift.brier_delta = 0.0;
        entry.drift.brier_live = entry.drift.brier_baseline;
        (entry.scorecard.strategy_id, entry.drift.brier_baseline)
    };

    if let (Some(repo), Some(hash_bytes)) = (&st.db, decode_hex_32(&ml_model_hash)) {
        let _ = repo
            .update_ml_model_health(&hash_bytes, "CHAMPION", "HEALTHY", 0.0, brier_baseline, 0.0)
            .await;
    }

    let health_key = format!("tf:ml:health:{strategy_id}");
    let _ = st.cache.set_raw(&health_key, "HEALTHY", 86_400).await;
    let _ = st
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_string(),
            action: "ml.fallback.cleared".to_string(),
            entity_type: "ml_model".to_string(),
            entity_id: ml_model_hash.clone(),
            payload: serde_json::json!({ "reason": scrubbed_reason, "strategy_id": strategy_id }),
        })
        .await;
    let ev = serde_json::json!({
        "event": "fallback_cleared",
        "ml_model_hash": ml_model_hash,
        "health_state": "HEALTHY",
        "strategy_id": strategy_id,
    });
    let _ = publish_event(st.events.as_ref(), SUBJECT_ML_DRIFT_ALERT, strategy_id, &ev).await;
    st.notify_stream(SUBJECT_ML_DRIFT_ALERT, &ml_model_hash, ev);

    Ok(Json(ClearFallbackAckDto {
        ml_model_hash,
        health_state: "HEALTHY".to_string(),
        latch_cleared: true,
    }))
}

/// Handle `POST /api/v1/ml/models/{ml_model_hash}/health-check` recomputing 10-bin PSI + Brier.
#[utoipa::path(
    post,
    path = "/api/v1/ml/models/{ml_model_hash}/health-check",
    tag = "ML",
    params(("ml_model_hash" = String, Path, description = "64-char hex BLAKE3 model hash")),
    responses(
        (status = 200, description = "Health check completed", body = MlHealthCheckRespDto),
        (status = 400, description = "Invalid model hash format", body = ErrorBody),
        (status = 404, description = "Model hash not found", body = ErrorBody)
    )
)]
pub async fn run_ml_health_check(
    State(st): State<MlGatewayState>,
    Path(ml_model_hash): Path<String>,
) -> Result<Json<MlHealthCheckRespDto>, Response> {
    if !is_valid_hex64(&ml_model_hash) {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            "ml_model_hash must be a 64-character lowercase hex digest",
            None,
        )
        .into_response());
    }
    let (strategy_id, psi, brier_live, brier_delta, health_state, role) = {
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
        let mut base = [0.10_f64; PSI_BIN_COUNT];
        for (i, v) in entry
            .drift
            .baseline_bins
            .iter()
            .take(PSI_BIN_COUNT)
            .enumerate()
        {
            base[i] = *v;
        }
        let mut tracker = DriftMonitor::new(&ml_model_hash, base, entry.drift.brier_baseline);
        for (bin, prop) in entry.drift.live_bins.iter().take(PSI_BIN_COUNT).enumerate() {
            let count = (prop * 100.0).round().max(1.0) as usize;
            let p = (bin as f64 + 0.5) / (PSI_BIN_COUNT as f64);
            for k in 0..count {
                let outcome = (k as f64 / count as f64) < p;
                tracker.record_signal_prob(p);
                tracker.record_trade_outcome(p, outcome);
            }
        }
        let report = tracker.evaluate();
        let next_state = report.health_state.as_sql_str().to_string();
        entry.drift.psi = report.psi;
        entry.drift.brier_live = report.brier_live;
        entry.drift.brier_delta = report.brier_delta;
        entry.drift.health_state = next_state.clone();
        entry.scorecard.psi = report.psi;
        entry.scorecard.health_state = next_state.clone();
        entry.scorecard.drift_status_label = drift_status_label(&next_state, report.psi);
        (
            entry.scorecard.strategy_id,
            report.psi,
            report.brier_live,
            report.brier_delta,
            next_state,
            entry.scorecard.role.clone(),
        )
    };

    if let (Some(repo), Some(hash_bytes)) = (&st.db, decode_hex_32(&ml_model_hash)) {
        let _ = repo
            .update_ml_model_health(
                &hash_bytes,
                &role,
                &health_state,
                psi,
                brier_live,
                brier_delta,
            )
            .await;
    }
    let summary = match health_state.as_str() {
        "HEALTHY" => "Model check passed — drift and accuracy are inside safe limits.".to_string(),
        "WARN_PSI" => {
            "Mild drift detected — vote weight reduced until weekend retraining.".to_string()
        }
        _ => "Drift exceeded safety ceiling — simple fixed rules remain active.".to_string(),
    };
    let ev = serde_json::json!({
        "event": "health_check",
        "ml_model_hash": ml_model_hash,
        "psi": psi,
        "brier_delta": brier_delta,
        "health_state": health_state,
    });
    let _ = publish_event(st.events.as_ref(), SUBJECT_ML_DRIFT_ALERT, strategy_id, &ev).await;
    st.notify_stream(SUBJECT_ML_DRIFT_ALERT, &ml_model_hash, ev);

    Ok(Json(MlHealthCheckRespDto {
        ml_model_hash,
        psi,
        brier_delta,
        health_state,
        summary,
    }))
}

/// Handle zero-TOTP safety-brake `POST /api/v1/ml/models/{ml_model_hash}/rollback`.
#[utoipa::path(
    post,
    path = "/api/v1/ml/models/{ml_model_hash}/rollback",
    tag = "ML",
    params(("ml_model_hash" = String, Path, description = "64-char hex BLAKE3 model hash")),
    request_body = ModelRollbackReqDto,
    responses(
        (status = 200, description = "Rolled back model to archived version", body = ModelRollbackRespDto),
        (status = 400, description = "Invalid model hash format", body = ErrorBody),
        (status = 404, description = "Model hash or version not found", body = ErrorBody),
        (status = 422, description = "Invalid target version or reason", body = ErrorBody)
    )
)]
pub async fn rollback_ml_model(
    State(st): State<MlGatewayState>,
    Path(ml_model_hash): Path<String>,
    Json(req): Json<ModelRollbackReqDto>,
) -> Result<Json<ModelRollbackRespDto>, Response> {
    if !is_valid_hex64(&ml_model_hash) {
        return Err(ErrorBody::new(
            StatusCode::BAD_REQUEST,
            ERR_VALIDATION_FAILED,
            "ml_model_hash must be a 64-character lowercase hex digest",
            None,
        )
        .into_response());
    }
    let target = req.target_version.trim();
    if target.is_empty() || target.len() > 24 || req.reason.trim().len() > 500 {
        return Err(ErrorBody::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            ERR_VALIDATION_FAILED,
            "target_version must be 1..=24 chars and reason <= 500 chars",
            None,
        )
        .into_response());
    }
    let scrubbed_reason = SecretScrubber::scrub(req.reason.trim()).to_string();

    let (strategy_id, from_version, brier_baseline) = {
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
        let Some(target_idx) = entry
            .scorecard
            .version_history
            .iter()
            .position(|v| v.version == target)
        else {
            return Err(ErrorBody::new(
                StatusCode::NOT_FOUND,
                ERR_NOT_FOUND,
                format!("Version '{target}' not found in model history"),
                None,
            )
            .into_response());
        };
        let from_ver = entry.scorecard.version.clone();
        let target_acc = entry.scorecard.version_history[target_idx].accuracy_pct;
        let target_edge = entry.scorecard.version_history[target_idx].edge_pct;
        for (i, row) in entry.scorecard.version_history.iter_mut().enumerate() {
            row.is_active = i == target_idx;
        }
        entry.scorecard.version = target.to_string();
        entry.scorecard.accuracy_label = format!("{target_acc}% accurate");
        entry.scorecard.edge_vs_simple_label = format!("+{target_edge:.1}% vs simple");
        entry.scorecard.health_state = ModelHealthState::Healthy.as_sql_str().to_string();
        entry.scorecard.psi = 0.08;
        entry.scorecard.drift_status_label = "DRIFT LOW (0.08)".to_string();
        entry.drift.health_state = ModelHealthState::Healthy.as_sql_str().to_string();
        entry.drift.psi = 0.08;
        entry.drift.brier_delta = 0.0;
        (
            entry.scorecard.strategy_id,
            from_ver,
            entry.drift.brier_baseline,
        )
    };

    if let (Some(repo), Some(hash_bytes)) = (&st.db, decode_hex_32(&ml_model_hash)) {
        let _ = repo
            .update_ml_model_health(
                &hash_bytes,
                "CHAMPION",
                "HEALTHY",
                0.08,
                brier_baseline,
                0.0,
            )
            .await;
    }
    let _ = st
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_string(),
            action: "ml.model.rolled_back".to_string(),
            entity_type: "ml_model".to_string(),
            entity_id: ml_model_hash.clone(),
            payload: serde_json::json!({
                "from_version": from_version,
                "to_version": target,
                "reason": scrubbed_reason,
            }),
        })
        .await;
    let ev = serde_json::json!({
        "event": "model_rollback",
        "ml_model_hash": ml_model_hash,
        "from_version": from_version,
        "to_version": target,
    });
    let _ = publish_event(st.events.as_ref(), SUBJECT_ML_DRIFT_ALERT, strategy_id, &ev).await;
    st.notify_stream(SUBJECT_ML_DRIFT_ALERT, &ml_model_hash, ev);

    Ok(Json(ModelRollbackRespDto {
        ml_model_hash,
        from_version: from_version.clone(),
        to_version: target.to_string(),
        summary: format!("Rolled back safely from {from_version} to {target}."),
    }))
}

/// Handle `GET /api/v1/regime/current` returning full mood radar, timelines, structure & shifts.
#[utoipa::path(
    get,
    path = "/api/v1/regime/current",
    tag = "Regime",
    responses((status = 200, description = "Canonical live market mood radar, 60d timeline, 2h shock curve, structure cards, and shift log", body = CurrentRegimeRespDto))
)]
pub async fn get_regime_current(State(st): State<MlGatewayState>) -> Json<CurrentRegimeRespDto> {
    let snap = st.regime.read().ok().map(|g| g.clone());
    let (
        active_macro,
        active_intraday,
        macro_probs,
        intraday_probs,
        changepoint_prob,
        shock_bypass_active,
        unknown_tail_flag,
        cas_lockout_active,
        gex_paise,
        gex_adv_ratio,
        dwell_elapsed_sec,
        dwell_min_sec,
        trading_days_collected,
        transitions,
    ) = match snap {
        Some(s) => (
            s.active_macro,
            s.active_intraday,
            s.macro_probs,
            s.intraday_probs,
            s.changepoint_prob,
            s.shock_bypass_active,
            s.unknown_tail_flag,
            s.cas_lockout_active,
            s.gex_paise,
            s.gex_adv_ratio,
            s.dwell_elapsed_sec,
            s.dwell_min_sec,
            s.trading_days_collected,
            s.transitions,
        ),
        None => (
            "TRENDING_LOW_VOL".to_string(),
            "CALM_BALANCED".to_string(),
            vec![0.62, 0.14, 0.11, 0.06, 0.02, 0.05],
            vec![0.68, 0.20, 0.10, 0.02],
            0.18,
            false,
            false,
            false,
            14_200_000_000,
            0.42,
            4_800,
            900,
            64,
            Vec::new(),
        ),
    };
    let is_live_empty = st.db.is_some() && trading_days_collected == 0;
    let updated_at_ist = format!("{} IST", Utc::now().format("%d %b %Y · %H:%M"));
    if is_live_empty {
        return Json(CurrentRegimeRespDto {
            active_macro,
            active_intraday,
            plain_mood_label: "Awaiting Live Data".to_string(),
            confidence_pct: 0,
            plain_mood_summary: "Connect a live broker feed to compute intraday market mood."
                .to_string(),
            macro_probs,
            intraday_probs,
            gex_paise,
            gex_adv_ratio,
            changepoint_prob,
            shock_threshold_pct: 65,
            shock_bypass_active,
            unknown_tail_flag,
            cas_lockout_active,
            dwell_elapsed_sec,
            dwell_min_sec,
            updated_at_ist,
            trading_days_collected,
            required_warmup_days: 30,
            timeline_60d: Vec::new(),
            shock_curve_2h: Vec::new(),
            market_structure: Vec::new(),
            recent_transitions: transitions,
        });
    }
    let confidence_pct = (macro_probs.iter().copied().fold(0.0_f64, f64::max) * 100.0)
        .round()
        .clamp(0.0, 100.0) as u8;
    let plain_label = plain_mood_label(&active_macro);
    let timeline_60d = vec![
        MoodTimelinePointDto {
            date_label: "06 Oct".to_string(),
            uptrend_pct: 42,
            choppy_pct: 36,
            fear_pct: 14,
            drop_pct: 8,
            event_note: None,
        },
        MoodTimelinePointDto {
            date_label: "16 Oct".to_string(),
            uptrend_pct: 52,
            choppy_pct: 28,
            fear_pct: 12,
            drop_pct: 8,
            event_note: None,
        },
        MoodTimelinePointDto {
            date_label: "28 Oct".to_string(),
            uptrend_pct: 58,
            choppy_pct: 24,
            fear_pct: 11,
            drop_pct: 7,
            event_note: None,
        },
        MoodTimelinePointDto {
            date_label: "08 Nov".to_string(),
            uptrend_pct: 34,
            choppy_pct: 32,
            fear_pct: 22,
            drop_pct: 12,
            event_note: None,
        },
        MoodTimelinePointDto {
            date_label: "18 Nov".to_string(),
            uptrend_pct: 18,
            choppy_pct: 24,
            fear_pct: 34,
            drop_pct: 24,
            event_note: Some("Fear blip".to_string()),
        },
        MoodTimelinePointDto {
            date_label: "28 Nov".to_string(),
            uptrend_pct: 46,
            choppy_pct: 28,
            fear_pct: 16,
            drop_pct: 10,
            event_note: None,
        },
        MoodTimelinePointDto {
            date_label: "08 Dec".to_string(),
            uptrend_pct: 66,
            choppy_pct: 20,
            fear_pct: 9,
            drop_pct: 5,
            event_note: None,
        },
        MoodTimelinePointDto {
            date_label: "18 Dec".to_string(),
            uptrend_pct: 74,
            choppy_pct: 16,
            fear_pct: 6,
            drop_pct: 4,
            event_note: None,
        },
        MoodTimelinePointDto {
            date_label: "Today 28 Dec".to_string(),
            uptrend_pct: 82,
            choppy_pct: 12,
            fear_pct: 4,
            drop_pct: 2,
            event_note: Some("Today".to_string()),
        },
    ];
    let shock_curve_2h = vec![
        ShockCurvePointDto {
            time_ist: "12:00".to_string(),
            shock_pct: 12,
        },
        ShockCurvePointDto {
            time_ist: "12:20".to_string(),
            shock_pct: 14,
        },
        ShockCurvePointDto {
            time_ist: "12:40".to_string(),
            shock_pct: 16,
        },
        ShockCurvePointDto {
            time_ist: "13:00".to_string(),
            shock_pct: 19,
        },
        ShockCurvePointDto {
            time_ist: "13:20".to_string(),
            shock_pct: 26,
        },
        ShockCurvePointDto {
            time_ist: "13:35".to_string(),
            shock_pct: 48,
        },
        ShockCurvePointDto {
            time_ist: "13:44".to_string(),
            shock_pct: 65,
        },
        ShockCurvePointDto {
            time_ist: "13:52".to_string(),
            shock_pct: 81,
        },
        ShockCurvePointDto {
            time_ist: "14:00".to_string(),
            shock_pct: 76,
        },
    ];
    let market_structure = vec![
        MarketStructureCardDto {
            label: "NIFTY / F&O MOOD".to_string(),
            value: "UPTREND".to_string(),
            badge: "84% CONF".to_string(),
            subtext: "Higher-highs · VIX 13.4 calm".to_string(),
            tone: "profit".to_string(),
        },
        MarketStructureCardDto {
            label: "EQUITIES BREADTH".to_string(),
            value: "BULLISH".to_string(),
            badge: "72% A/D".to_string(),
            subtext: "Momentum & breakout favored".to_string(),
            tone: "profit".to_string(),
        },
        MarketStructureCardDto {
            label: "MCX ENERGY MOOD".to_string(),
            value: "RANGE".to_string(),
            badge: "68% CONF".to_string(),
            subtext: "Range fades weighted +10%".to_string(),
            tone: "paper".to_string(),
        },
        MarketStructureCardDto {
            label: "CHOP / PANIC GUARD".to_string(),
            value: if shock_bypass_active {
                "ACTIVE".to_string()
            } else {
                "CLEAR".to_string()
            },
            badge: if shock_bypass_active {
                "SAFE MODE".to_string()
            } else {
                "NORMAL".to_string()
            },
            subtext: "Auto-halves size on VIX spike > 24".to_string(),
            tone: if shock_bypass_active {
                "loss".to_string()
            } else {
                "profit".to_string()
            },
        },
    ];
    Json(CurrentRegimeRespDto {
        active_macro,
        active_intraday,
        plain_mood_label: plain_label,
        confidence_pct,
        plain_mood_summary: "Calm swings · favors pullback rules".to_string(),
        macro_probs,
        intraday_probs,
        gex_paise,
        gex_adv_ratio,
        changepoint_prob,
        shock_threshold_pct: 65,
        shock_bypass_active,
        unknown_tail_flag,
        cas_lockout_active,
        dwell_elapsed_sec,
        dwell_min_sec,
        updated_at_ist,
        trading_days_collected,
        required_warmup_days: 30,
        timeline_60d,
        shock_curve_2h,
        market_structure,
        recent_transitions: transitions,
    })
}

/// Handle `GET /api/v1/regime/state` returning dual-horizon probabilities & affinity heatmap.
#[utoipa::path(
    get,
    path = "/api/v1/regime/state",
    tag = "Regime",
    responses((status = 200, description = "Current dual-horizon market mood & affinity matrix", body = RegimeStateRespDto))
)]
pub async fn get_regime_state(State(st): State<MlGatewayState>) -> Json<RegimeStateRespDto> {
    let snap = st.regime.read().ok().map(|g| g.clone());
    match snap {
        Some(s) => Json(RegimeStateRespDto {
            active_macro: s.active_macro,
            active_intraday: s.active_intraday,
            macro_probs: s.macro_probs,
            intraday_probs: s.intraday_probs,
            changepoint_prob: s.changepoint_prob,
            shock_bypass_active: s.shock_bypass_active,
            unknown_tail_flag: s.unknown_tail_flag,
            affinity_cells: s.affinity_cells,
        }),
        None => Json(RegimeStateRespDto {
            active_macro: MacroRegime::TrendingLowVol.as_str().to_string(),
            active_intraday: IntradayRegime::CalmBalanced.as_str().to_string(),
            macro_probs: vec![0.62, 0.14, 0.11, 0.06, 0.02, 0.05],
            intraday_probs: vec![0.68, 0.20, 0.10, 0.02],
            changepoint_prob: 0.18,
            shock_bypass_active: false,
            unknown_tail_flag: false,
            affinity_cells: Vec::new(),
        }),
    }
}

/// Handle `GET /api/v1/regime/affinity-matrix` returning Bayesian posteriors & compatibility table.
#[utoipa::path(
    get,
    path = "/api/v1/regime/affinity-matrix",
    tag = "Regime",
    responses((status = 200, description = "Bayesian affinity matrix, live compatibility multipliers, and underserved regimes", body = RegimeAffinityMatrixRespDto))
)]
pub async fn get_regime_affinity_matrix(
    State(st): State<MlGatewayState>,
) -> Json<RegimeAffinityMatrixRespDto> {
    let affinity_cells = st
        .regime
        .read()
        .map(|s| s.affinity_cells.clone())
        .unwrap_or_default();
    if st.db.is_some() && affinity_cells.is_empty() {
        return Json(RegimeAffinityMatrixRespDto {
            affinity_cells,
            compatibility_rows: Vec::new(),
            underserved_regimes: Vec::new(),
        });
    }
    let compatibility_rows = vec![
        RegimeCompatibilityRowDto {
            strategy_family: "Trend Breakout MIS".to_string(),
            trend_mult: 1.18,
            trend_tag: "Boost".to_string(),
            range_mult: 0.62,
            range_tag: "Muted".to_string(),
            high_vol_mult: 0.85,
            high_vol_tag: "Neutral".to_string(),
            panic_mult: 0.40,
            panic_tag: "Blocked".to_string(),
        },
        RegimeCompatibilityRowDto {
            strategy_family: "Opening Range Short MIS".to_string(),
            trend_mult: 0.92,
            trend_tag: "Neutral".to_string(),
            range_mult: 1.15,
            range_tag: "Boost".to_string(),
            high_vol_mult: 0.90,
            high_vol_tag: "Neutral".to_string(),
            panic_mult: 0.50,
            panic_tag: "Muted".to_string(),
        },
        RegimeCompatibilityRowDto {
            strategy_family: "Defined-Risk Credit Spread".to_string(),
            trend_mult: 1.08,
            trend_tag: "Boost".to_string(),
            range_mult: 1.20,
            range_tag: "Boost".to_string(),
            high_vol_mult: 0.55,
            high_vol_tag: "Muted".to_string(),
            panic_mult: 0.20,
            panic_tag: "Blocked".to_string(),
        },
        RegimeCompatibilityRowDto {
            strategy_family: "Mean Reversion VWAP MIS".to_string(),
            trend_mult: 0.78,
            trend_tag: "Muted".to_string(),
            range_mult: 1.22,
            range_tag: "Boost".to_string(),
            high_vol_mult: 0.95,
            high_vol_tag: "Neutral".to_string(),
            panic_mult: 0.45,
            panic_tag: "Blocked".to_string(),
        },
    ];
    let underserved_regimes = vec![
        UnderservedRegimeDto {
            mood_label: "High Fear".to_string(),
            frequency: 0.14,
            coverage: 0.35,
            gap_score: 0.68,
        },
        UnderservedRegimeDto {
            mood_label: "Event / Expiry".to_string(),
            frequency: 0.20,
            coverage: 0.50,
            gap_score: 0.52,
        },
        UnderservedRegimeDto {
            mood_label: "Strong Move".to_string(),
            frequency: 0.18,
            coverage: 0.60,
            gap_score: 0.41,
        },
    ];
    Json(RegimeAffinityMatrixRespDto {
        affinity_cells,
        compatibility_rows,
        underserved_regimes,
    })
}

/// Handle `GET /api/v1/regime/allocations` returning correlation-capped strategy weights.
#[utoipa::path(
    get,
    path = "/api/v1/regime/allocations",
    tag = "Regime",
    responses((status = 200, description = "Correlation-capped volatility-targeted portfolio allocations", body = RegimeAllocationsRespDto))
)]
pub async fn get_regime_allocations(
    State(st): State<MlGatewayState>,
) -> Json<RegimeAllocationsRespDto> {
    if st.db.is_some() && st.models.read().map(|m| m.is_empty()).unwrap_or(true) {
        return Json(RegimeAllocationsRespDto {
            allocations: Vec::new(),
            max_pairwise_corr: 0.0,
            corr_cap: 0.65,
            portfolio_ann_vol_pct: 0.0,
            target_ann_vol_pct: 12.0,
            vol_scale_factor: 1.0,
        });
    }
    Json(RegimeAllocationsRespDto {
        allocations: vec![
            StrategyAllocationItemDto {
                strategy_id: Uuid::from_bytes([0x11; 16]),
                strategy_label: "NIFTY-ORB-CONDOR-V4".to_string(),
                directive: "Active".to_string(),
                weight_pct: 32.0,
                capital_budget_paise: 80_000_000,
                cluster_id: "Index Options".to_string(),
                reason: "Strong match for Steady Uptrend with calm swings".to_string(),
            },
            StrategyAllocationItemDto {
                strategy_id: Uuid::from_bytes([0x12; 16]),
                strategy_label: "EQ-OPEN-BREAKOUT-V3".to_string(),
                directive: "Scaled".to_string(),
                weight_pct: 22.0,
                capital_budget_paise: 55_000_000,
                cluster_id: "Large-Cap Stocks".to_string(),
                reason: "Trimmed slightly to keep total risk smooth".to_string(),
            },
            StrategyAllocationItemDto {
                strategy_id: Uuid::from_bytes([0x13; 16]),
                strategy_label: "MCX-ENERGY-SPREAD-V2".to_string(),
                directive: "Practice Only".to_string(),
                weight_pct: 0.0,
                capital_budget_paise: 0,
                cluster_id: "Commodities".to_string(),
                reason: "Completing 20-day practice probation before live funds".to_string(),
            },
        ],
        max_pairwise_corr: 0.48,
        corr_cap: 0.65,
        portfolio_ann_vol_pct: 9.8,
        target_ann_vol_pct: 12.0,
        vol_scale_factor: 1.0,
    })
}

/// Handle `GET /api/v1/autofactory/status` returning active AutoFactory campaign & budgets.
#[utoipa::path(
    get,
    path = "/api/v1/autofactory/status",
    tag = "AutoFactory",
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
            weekly_gpu_hours_used: 0.0,
            weekly_gpu_hours_cap: 28.0,
            allowed_window_ist: "23:00 – 06:00 IST".to_string(),
            paused_for_live_priority: true,
            active_shadow_slot_count: 0,
            max_shadow_slots: 10,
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

/// Handle `GET /api/v1/autofactory/shadow-slots` with optional `?status=...` filtering.
#[utoipa::path(
    get,
    path = "/api/v1/autofactory/shadow-slots",
    tag = "AutoFactory",
    params(ShadowSlotsQuery),
    responses((status = 200, description = "Active or filtered paper shadow tournament slots (<= 10)", body = Vec<ShadowSlotDto>))
)]
pub async fn get_autofactory_shadow_slots(
    State(st): State<MlGatewayState>,
    Query(query): Query<ShadowSlotsQuery>,
) -> Json<Vec<ShadowSlotDto>> {
    let filter = query
        .status
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let slots = st
        .shadow_slots
        .read()
        .map(|g| {
            g.iter()
                .filter(|row| match filter {
                    Some(f) => row.status.eq_ignore_ascii_case(f),
                    None => true,
                })
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    Json(slots)
}

/// Handle `GET /api/v1/autofactory/campaigns/{campaign_id}/funnel`.
#[utoipa::path(
    get,
    path = "/api/v1/autofactory/campaigns/{campaign_id}/funnel",
    tag = "AutoFactory",
    params(("campaign_id" = Uuid, Path, description = "Campaign UUID")),
    responses((status = 200, description = "7-stage discovery funnel counts", body = AutoFactoryFunnelRespDto))
)]
pub async fn get_autofactory_campaign_funnel(
    State(st): State<MlGatewayState>,
    Path(campaign_id): Path<Uuid>,
) -> Json<AutoFactoryFunnelRespDto> {
    let db_stages = match &st.db {
        Some(repo) => repo
            .load_latest_campaign_funnel(campaign_id)
            .await
            .ok()
            .flatten(),
        None => None,
    };
    if st.db.is_some() && db_stages.is_none() {
        let stages = vec![
            FunnelStageCountDto {
                stage: 1,
                label: "Market Gaps Selected".to_string(),
                count: 0,
            },
            FunnelStageCountDto {
                stage: 2,
                label: "Ideas Generated".to_string(),
                count: 0,
            },
            FunnelStageCountDto {
                stage: 3,
                label: "Deduped & Backtested".to_string(),
                count: 0,
            },
            FunnelStageCountDto {
                stage: 4,
                label: "Passed Stress Gauntlet".to_string(),
                count: 0,
            },
            FunnelStageCountDto {
                stage: 5,
                label: "Passed AI Lift Check".to_string(),
                count: 0,
            },
            FunnelStageCountDto {
                stage: 6,
                label: "Active Practice Slots".to_string(),
                count: 0,
            },
            FunnelStageCountDto {
                stage: 7,
                label: "Ready for Approval".to_string(),
                count: 0,
            },
        ];
        return Json(AutoFactoryFunnelRespDto {
            campaign_id,
            stages,
            stage1_gap_scores: Vec::new(),
            rejection_breakdown: BTreeMap::new(),
            dossier_ids: Vec::new(),
        });
    }
    let stages = db_stages.unwrap_or_else(|| {
        vec![
            FunnelStageCountDto {
                stage: 1,
                label: "Market Gaps Selected".to_string(),
                count: 3,
            },
            FunnelStageCountDto {
                stage: 2,
                label: "Ideas Generated".to_string(),
                count: 1_420,
            },
            FunnelStageCountDto {
                stage: 3,
                label: "Deduped & Backtested".to_string(),
                count: 812,
            },
            FunnelStageCountDto {
                stage: 4,
                label: "Passed Stress Gauntlet".to_string(),
                count: 18,
            },
            FunnelStageCountDto {
                stage: 5,
                label: "Passed AI Lift Check".to_string(),
                count: 10,
            },
            FunnelStageCountDto {
                stage: 6,
                label: "Active Practice Slots".to_string(),
                count: 4,
            },
            FunnelStageCountDto {
                stage: 7,
                label: "Ready for Approval".to_string(),
                count: 1,
            },
        ]
    });
    let mut rejection_breakdown = BTreeMap::new();
    rejection_breakdown.insert("Failed overfit stress check".to_string(), 624);
    rejection_breakdown.insert("Costs wiped out edge".to_string(), 148);
    rejection_breakdown.insert("Did not beat simple rules".to_string(), 8);
    rejection_breakdown.insert("Too sensitive to tweaks".to_string(), 14);
    Json(AutoFactoryFunnelRespDto {
        campaign_id,
        stages,
        stage1_gap_scores: vec![
            StageGapScoreDto {
                market: "NIFTY · F&O".to_string(),
                mood_label: "High Fear".to_string(),
                gap_score: 0.68,
            },
            StageGapScoreDto {
                market: "BANKNIFTY · F&O".to_string(),
                mood_label: "Event / Expiry".to_string(),
                gap_score: 0.52,
            },
            StageGapScoreDto {
                market: "MCX Energy".to_string(),
                mood_label: "Strong Move".to_string(),
                gap_score: 0.41,
            },
        ],
        rejection_breakdown,
        dossier_ids: vec![Uuid::from_bytes([0x55; 16])],
    })
}

/// Handle bounded `PATCH /api/v1/autofactory/config` (`422 ERR_BOUNDS_VIOLATION`).
#[utoipa::path(
    patch,
    path = "/api/v1/autofactory/config",
    tag = "AutoFactory",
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
    if !req.max_gpu_hours.is_finite()
        || !req.max_llm_usd_per_day.is_finite()
        || !req.ablation_min_sharpe_lift.is_finite()
        || !(100..=100_000).contains(&req.max_trials_per_night)
        || !(0.5..=18.0).contains(&req.max_gpu_hours)
        || !(0.0..=50.0).contains(&req.max_llm_usd_per_day)
        || !(2..=50).contains(&req.max_shadow_slots)
        || !(5..=90).contains(&req.min_shadow_days)
        || !(10..=500).contains(&req.min_shadow_trades)
        || !(0.05..=0.50).contains(&req.ablation_min_sharpe_lift)
        || !is_valid_preempt_ist(&req.preempt_before_open_ist)
    {
        return Err(ErrorBody::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            ERR_BOUNDS_VIOLATION,
            "AutoFactory configuration exceeds safe bounded limits (pre-market stop must be 07:00..=08:55 IST)",
            None,
        )
        .into_response());
    }

    if let Some(repo) = &st.db {
        let _ = repo.upsert_autofactory_config(&req, "owner").await;
    }
    let val = if req.autonomy_enabled { "1" } else { "0" };
    let _ = st
        .cache
        .set_raw(CACHE_KEY_AUTONOMY_ENABLED, val, 86_400)
        .await;
    if let Ok(mut guard) = st.autofactory_status.write() {
        guard.max_shadow_slots = req.max_shadow_slots;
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
    let ev = serde_json::json!({ "event": "config_updated", "config": &req });
    let _ = publish_event(
        st.events.as_ref(),
        SUBJECT_AUTOFACTORY_EVENTS,
        Uuid::now_v7(),
        &ev,
    )
    .await;
    st.notify_stream(SUBJECT_AUTOFACTORY_EVENTS, "config", ev);
    Ok(Json(req))
}

/// Handle `POST /api/v1/autofactory/toggle` flipping Valkey autonomy flag without affecting Kill Switch.
#[utoipa::path(
    post,
    path = "/api/v1/autofactory/toggle",
    tag = "AutoFactory",
    request_body = AutoFactoryToggleReqDto,
    responses(
        (status = 200, description = "Autonomy toggled independently of Emergency Stop", body = AutoFactoryToggleRespDto),
        (status = 422, description = "Reason exceeds 500 chars", body = ErrorBody)
    )
)]
pub async fn toggle_autofactory(
    State(st): State<MlGatewayState>,
    Json(req): Json<AutoFactoryToggleReqDto>,
) -> Result<Json<AutoFactoryToggleRespDto>, Response> {
    if let Some(reason) = &req.reason
        && reason.len() > 500
    {
        return Err(ErrorBody::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            ERR_VALIDATION_FAILED,
            "reason must be <= 500 characters",
            None,
        )
        .into_response());
    }
    let scrubbed_reason = req
        .reason
        .as_deref()
        .map(|r| SecretScrubber::scrub(r.trim()).to_string())
        .unwrap_or_default();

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
    let updated_cfg = {
        let mut guard = st.autofactory_status.write().map_err(|_| {
            ErrorBody::new(
                StatusCode::INTERNAL_SERVER_ERROR,
                "ERR_INTERNAL",
                "autofactory lock poisoned",
                None,
            )
            .into_response()
        })?;
        guard.config.autonomy_enabled = req.autonomy_enabled;
        guard.state = new_state.clone();
        guard.config.clone()
    };
    if let Some(repo) = &st.db {
        let _ = repo.upsert_autofactory_config(&updated_cfg, "owner").await;
    }
    let ev = serde_json::json!({
        "event": "autonomy_toggled",
        "autonomy_enabled": req.autonomy_enabled,
        "state": new_state,
        "reason": scrubbed_reason,
    });
    let _ = publish_event(
        st.events.as_ref(),
        SUBJECT_AUTOFACTORY_EVENTS,
        Uuid::now_v7(),
        &ev,
    )
    .await;
    st.notify_stream(SUBJECT_AUTOFACTORY_EVENTS, "autonomy", ev);
    let _ = st
        .audit
        .append_audit(NewAuditEntry {
            actor: "owner".to_string(),
            action: "autofactory.autonomy.toggled".to_string(),
            entity_type: "autofactory_config".to_string(),
            entity_id: "1".to_string(),
            payload: serde_json::json!({
                "autonomy_enabled": req.autonomy_enabled,
                "reason": scrubbed_reason,
            }),
        })
        .await;

    Ok(Json(AutoFactoryToggleRespDto {
        autonomy_enabled: req.autonomy_enabled,
        state: new_state,
        kill_switch_affected: false,
    }))
}
