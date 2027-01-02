/**
 * Typed frontend models for View 8 · AI & Market Mood (`/ml-autofactory`, Paper `09.1`–`09.9`).
 * Mirrors enriched OpenAPI 3.1 DTOs from `services/api-gateway/src/routes/{ml,rl_closed_loop,compute,ai_engine}.rs`.
 */

export interface ModelFeatureImportance {
  label: string;
  pct: number;
  color_token: string;
}

export interface CalibrationPoint {
  predicted_pct: number;
  actual_pct: number;
}

export interface ModelVersionRow {
  version: string;
  trained_label: string;
  accuracy_pct: number;
  edge_pct: number;
  is_active: boolean;
}

export interface MlModelScorecard {
  ml_model_hash: string;
  strategy_id: string;
  model_family: string;
  role: string;
  calibration_kind: string;
  val_brier_baseline: number;
  val_pr_auc: number;
  oos_sharpe_lift: number;
  health_state: "HEALTHY" | "WARN_PSI" | "FALLBACK_DEGRADED" | string;
  display_name: string;
  version: string;
  broker_segment: string;
  plain_description: string;
  accuracy_label: string;
  edge_vs_simple_label: string;
  simple_rule_return_pct: number;
  with_ai_return_pct: number;
  ece_score: number;
  lcb_gain_label: string;
  probation_days_done: number;
  probation_days_required: number;
  deployment_badge: string;
  last_trained_ist: string;
  psi: number;
  drift_status_label: string;
  feature_importance: ModelFeatureImportance[];
  calibration_points: CalibrationPoint[];
  version_history: ModelVersionRow[];
}

export interface AllMlModelsResp {
  models: MlModelScorecard[];
  healthy_count: number;
  total_count: number;
  net_edge_pct: number;
  training_span: string;
  overall_ece: number;
  churn_guard_enabled: boolean;
  churn_otr_target: string;
  trading_days_collected: number;
  required_warmup_days: number;
}

export interface MlDriftResp {
  ml_model_hash: string;
  window_signals: number;
  psi: number;
  brier_live: number;
  brier_baseline: number;
  brier_delta: number;
  health_state: string;
  baseline_bins: number[];
  live_bins: number[];
}

export interface MlHealthCheckResp {
  ml_model_hash: string;
  psi: number;
  brier_delta: number;
  health_state: string;
  summary: string;
}

export interface ModelRollbackResp {
  ml_model_hash: string;
  from_version: string;
  to_version: string;
  summary: string;
}

export interface ClearFallbackAck {
  ml_model_hash: string;
  health_state: string;
  latch_cleared: boolean;
}

export interface MoodTimelinePoint {
  date_label: string;
  uptrend_pct: number;
  choppy_pct: number;
  fear_pct: number;
  drop_pct: number;
  event_note: string | null;
}

export interface ShockCurvePoint {
  time_ist: string;
  shock_pct: number;
}

export interface MarketStructureCard {
  label: string;
  value: string;
  badge: string;
  subtext: string;
  tone: string;
}

export interface RegimeTransitionEvent {
  transition_id: string;
  timestamp_ist: string;
  horizon: string;
  from_mood: string;
  to_mood: string;
  trigger_pct: number;
  dwell_elapsed_sec: number;
  sudden_shift_bypass: boolean;
}

export interface CurrentRegimeResp {
  active_macro: string;
  active_intraday: string;
  plain_mood_label: string;
  confidence_pct: number;
  plain_mood_summary: string;
  macro_probs: number[];
  intraday_probs: number[];
  gex_paise: number;
  gex_adv_ratio: number;
  changepoint_prob: number;
  shock_threshold_pct: number;
  shock_bypass_active: boolean;
  unknown_tail_flag: boolean;
  cas_lockout_active: boolean;
  dwell_elapsed_sec: number;
  dwell_min_sec: number;
  updated_at_ist: string;
  trading_days_collected: number;
  required_warmup_days: number;
  timeline_60d: MoodTimelinePoint[];
  shock_curve_2h: ShockCurvePoint[];
  market_structure: MarketStructureCard[];
  recent_transitions: RegimeTransitionEvent[];
}

export interface RegimeAffinityCell {
  strategy_label: string;
  regime_key: string;
  mu_n: number;
  affinity_lcb: number;
  n_live: number;
}

export interface RegimeCompatibilityRow {
  strategy_family: string;
  trend_mult: number;
  trend_tag: string;
  range_mult: number;
  range_tag: string;
  high_vol_mult: number;
  high_vol_tag: string;
  panic_mult: number;
  panic_tag: string;
}

export interface UnderservedRegime {
  mood_label: string;
  frequency: number;
  coverage: number;
  gap_score: number;
}

export interface RegimeAffinityMatrixResp {
  affinity_cells: RegimeAffinityCell[];
  compatibility_rows: RegimeCompatibilityRow[];
  underserved_regimes: UnderservedRegime[];
}

export interface StrategyAllocationItem {
  strategy_id: string;
  strategy_label: string;
  directive: string;
  weight_pct: number;
  capital_budget_paise: number;
  cluster_id: string;
  reason: string;
}

export interface RegimeAllocationsResp {
  allocations: StrategyAllocationItem[];
  max_pairwise_corr: number;
  corr_cap: number;
  portfolio_ann_vol_pct: number;
  target_ann_vol_pct: number;
  vol_scale_factor: number;
}

export interface AutoFactoryConfig {
  autonomy_enabled: boolean;
  max_trials_per_night: number;
  max_gpu_hours: number;
  max_llm_usd_per_day: number;
  preempt_before_open_ist: string;
  max_shadow_slots: number;
  min_shadow_days: number;
  min_shadow_trades: number;
  ablation_min_sharpe_lift: number;
}

export interface AutoFactoryStatusResp {
  active_campaign_id: string;
  state: string;
  current_stage: number;
  trials_used: number;
  gpu_hours_used: number;
  llm_usd_used: number;
  weekly_gpu_hours_used: number;
  weekly_gpu_hours_cap: number;
  allowed_window_ist: string;
  paused_for_live_priority: boolean;
  active_shadow_slot_count: number;
  max_shadow_slots: number;
  config: AutoFactoryConfig;
}

export interface ShadowSlotItem {
  slot_id: string;
  strategy_id: string;
  status: string;
  age_trading_days: number;
  shadow_trades: number;
  shadow_priority_score: number;
  shadow_max_dd_bps: number;
  backtest_max_dd_bps: number;
  slot_number: number;
  sharpe_lift: number;
  slippage_drift_pct: number;
  win_rate_drift_pp: number;
  norm_dsr: number;
}

export interface FunnelStageCount {
  stage: number;
  label: string;
  count: number;
}

export interface StageGapScore {
  market: string;
  mood_label: string;
  gap_score: number;
}

export interface AutoFactoryFunnelResp {
  campaign_id: string;
  stages: FunnelStageCount[];
  stage1_gap_scores: StageGapScore[];
  rejection_breakdown: Record<string, number>;
  dossier_ids: string[];
}

export interface AutoFactoryToggleResp {
  autonomy_enabled: boolean;
  state: string;
  kill_switch_affected: boolean;
}

export interface RlRollbackTarget {
  policy_id: string;
  label: string;
  is_safe_baseline: boolean;
  is_active: boolean;
}

export interface ReplayManifestMix {
  manifest_id: string;
  live_rows: number;
  paper_rows: number;
  counterfactual_rows: number;
  skipped_rows: number;
  skipped_fraction_bps: number;
}

export interface RlClosedLoopStatusResp {
  loop1_calibration_age_hours: number;
  active_replay_manifest: ReplayManifestMix;
  active_policy_id: string;
  active_policy_label: string;
  paper_probation_trading_days: number;
  required_probation_days: number;
  governance_gate1_eligible: boolean;
  draining_open_campaigns: number;
  backtest_to_paper_gap_r: number;
  paper_to_live_gap_r: number;
  loop1_last_run_ist: string;
  loop1_error_pct: number;
  cvar_tail_penalty_enabled: boolean;
  feature_schema_hash_hex: string;
  available_rollback_policies: RlRollbackTarget[];
}

export interface RlOpeEvaluation {
  eval_id: string;
  algorithm: string;
  dr_ope_estimate_bps: number;
  dr_ope_lcb95_bps: number;
  incumbent_ope_bps: number;
  ece_score: number;
  regime_deltas_pct: Record<string, number>;
  min_regime_delta_pct: number;
  passed_all_gates: boolean;
}

export interface RlOpeEvaluationsResp {
  total: number;
  items: RlOpeEvaluation[];
}

export interface RlFeedbackDirective {
  directive_id: string;
  source_eval_id: string;
  trading_week_end: string;
  target_component: string;
  global_n_before: number;
  global_n_after: number;
  brief_blake3_hex: string;
  discovery_priors_bps: Record<string, number>;
}

export interface RlFeedbackDirectivesResp {
  total: number;
  items: RlFeedbackDirective[];
}

export interface RlRollbackResp {
  from_policy_id: string;
  to_policy_id: string;
  to_policy_hash_hex: string;
  draining_open_campaigns: number;
  emitted_p1_alert_code: string;
}

export interface ComputeStatusResp {
  chip_id: string;
  backend_active: string;
  unified_mem_cap_pct: number;
  active_tile_bytes: number;
  unaligned_copy_total: number;
  host_profile_label: string;
  total_ram_gb: number;
  local_ai_ram_gate_gb: number;
  local_ai_eligible: boolean;
}

export type AiMoodTab = "overview" | "structure" | "training" | "budgets";

/** Translate internal family identifiers into plain-English labels (zero jargon). */
export function plainHelperRole(family: string): string {
  switch (family.toUpperCase()) {
    case "META_GBDT":
      return "Market Mood Filter";
    case "EXEC_TIMING":
      return "Fill-Slippage Helper";
    case "QUANTILE_MAE_MFE":
      return "Option Skew Helper";
    case "SURVIVAL_CQL":
    case "SURVIVAL_EXIT":
      return "Trailing Exit Helper";
    default:
      return "AI Helper";
  }
}

/** Translate raw training method codes into plain-English descriptions. */
export function plainTrainingMethod(code: string): string {
  switch (code.toUpperCase()) {
    case "CQL":
      return "Conservative Replay";
    case "IQL":
      return "Quiet-Value Replay";
    case "LINUCB":
      return "Linear Explorer";
    case "THOMPSON":
      return "Balanced Explorer";
    default:
      return "Guided Replay";
  }
}

/** Translate raw learning target codes into plain-English labels. */
export function plainTargetLabel(code: string): string {
  switch (code.toUpperCase()) {
    case "STRATEGY_DISCOVERY":
      return "Idea Search";
    case "ML_RUNTIME":
      return "AI Helpers";
    case "OMS_SIM_CAL":
      return "Fill Simulator";
    default:
      return "Learning Loop";
  }
}

/** Translate raw health enum codes into plain-English status pill text. */
export function plainHealthBadge(state: string): {
  label: string;
  tone: "profit" | "warn" | "loss";
} {
  if (state === "HEALTHY") return { label: "Healthy", tone: "profit" };
  if (state === "WARN_PSI") return { label: "Watch Drift", tone: "warn" };
  return { label: "Paused · Safe Rules", tone: "loss" };
}

/** Translate raw slot status into plain-English text. */
export function plainSlotStatus(status: string): {
  label: string;
  tone: "profit" | "paper" | "warn" | "muted";
} {
  switch (status.toUpperCase()) {
    case "GRADUATED":
      return { label: "Ready for Review", tone: "profit" };
    case "ACTIVE":
    case "PAPER_SHADOW":
      return { label: "Practicing", tone: "paper" };
    case "GRACE_WINDOW":
      return { label: "Grace Window", tone: "warn" };
    case "EVICTED_LOW_RANK":
      return { label: "Rotated Out", tone: "muted" };
    case "SHADOW_FAILED":
      return { label: "Stopped Early", tone: "warn" };
    default:
      return { label: "Practicing", tone: "paper" };
  }
}

/** Format integer paise as Indian Rupees (₹1 = 100 paise, zero floating-point money math). */
export function formatPaiseInr(paise: number): string {
  const safe = Math.trunc(paise);
  const abs = Math.abs(safe);
  const rupees = Math.floor(abs / 100);
  const sign = safe < 0 ? "-" : "";
  return `${sign}₹${rupees.toLocaleString("en-IN")}`;
}
