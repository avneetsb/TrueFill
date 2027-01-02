import { useCallback, useEffect, useRef, useState } from "react";
import {
  Activity,
  AlertTriangle,
  Brain,
  ChevronDown,
  ChevronUp,
  History,
  Layers,
  PauseCircle,
  PlayCircle,
  RefreshCw,
  ShieldAlert,
  ShieldCheck,
  Sliders,
} from "lucide-react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import { api } from "@/lib/api";
import { ActiveLocalAiCallout } from "@/views/LocalAiEnginePanel";
import {
  DiscoveryFunnelBars,
  FeatureImportanceBarsSvg,
  MarketMoodTimelineSvg,
  ModelCalibrationCurveSvg,
  SuddenShiftGaugeSvg,
} from "@/views/ai_mood/AiMoodCharts";
import {
  EditNightlyBudgetModal,
  ResetPausedHelperModal,
  ShiftLogDrawer,
  TrainingHistoryDrawer,
} from "@/views/ai_mood/AiMoodModals";
import { DiscoveryBudgetsFallbacksTab } from "@/views/ai_mood/DiscoveryBudgetsFallbacksTab";
import { MarketStructureTab } from "@/views/ai_mood/MarketStructureTab";
import { TrainingRlGateTab } from "@/views/ai_mood/TrainingRlGateTab";
import {
  plainHealthBadge,
  plainHelperRole,
  plainSlotStatus,
  type AiMoodTab,
  type AllMlModelsResp,
  type AutoFactoryConfig,
  type AutoFactoryFunnelResp,
  type AutoFactoryStatusResp,
  type ComputeStatusResp,
  type CurrentRegimeResp,
  type MlModelScorecard,
  type RegimeAffinityMatrixResp,
  type RegimeAllocationsResp,
  type RlClosedLoopStatusResp,
  type RlFeedbackDirectivesResp,
  type RlOpeEvaluationsResp,
  type ShadowSlotItem,
} from "@/views/ai_mood/types";

export interface MlRegimeAutoFactoryProps {
  onNotify?: (msg: string) => void;
  onNavigateToMachine?: () => void;
  onNavigateToDiscovery?: () => void;
  initialTab?: AiMoodTab;
  initialViewState?: "ready" | "loading" | "warmup" | "idle_slots" | "error";
  initialAutonomyEnabled?: boolean;
  initialBoundsError?: string | null;
  initialShockActive?: boolean;
  initialOpenModal?: "reset" | "budget" | "history" | "shift_log" | null;
  disableLiveFetch?: boolean;
}

const DEFAULT_MODELS_RESP: AllMlModelsResp = {
  models: [
    {
      ml_model_hash: "a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c6d7e8f90",
      strategy_id: "11111111-1111-1111-1111-111111111111",
      model_family: "META_GBDT",
      role: "CHAMPION",
      calibration_kind: "ISOTONIC",
      val_brier_baseline: 0.162,
      val_pr_auc: 0.742,
      oos_sharpe_lift: 0.24,
      health_state: "HEALTHY",
      display_name: "Market Mood Filter · v3",
      version: "v3",
      broker_segment: "All 3 Brokers",
      plain_description: "Checks signal quality and market calm before placing intraday entries.",
      accuracy_label: "74% accurate",
      edge_vs_simple_label: "+2.4% vs simple",
      simple_rule_return_pct: 18.2,
      with_ai_return_pct: 20.6,
      ece_score: 0.026,
      lcb_gain_label: "+9.6% safe floor",
      probation_days_done: 20,
      probation_days_required: 20,
      deployment_badge: "LIVE",
      last_trained_ist: "21 Dec 2026 · 04:12 IST",
      psi: 0.08,
      drift_status_label: "Drift Low",
      feature_importance: [
        { label: "Index Trend Strength", pct: 34, color_token: "profit" },
        { label: "Options Volatility Skew", pct: 26, color_token: "paper" },
        { label: "Opening Range Balance", pct: 21, color_token: "warn" },
        { label: "Advance / Decline Breadth", pct: 19, color_token: "muted" },
      ],
      calibration_points: [
        { predicted_pct: 10, actual_pct: 12 },
        { predicted_pct: 30, actual_pct: 29 },
        { predicted_pct: 50, actual_pct: 51 },
        { predicted_pct: 70, actual_pct: 69 },
        { predicted_pct: 90, actual_pct: 88 },
      ],
      version_history: [
        { version: "v3", trained_label: "21 Dec 2026", accuracy_pct: 74, edge_pct: 2.4, is_active: true },
        { version: "v2", trained_label: "07 Dec 2026", accuracy_pct: 71, edge_pct: 1.8, is_active: false },
        { version: "v1", trained_label: "22 Nov 2026", accuracy_pct: 68, edge_pct: 1.1, is_active: false },
      ],
    },
    {
      ml_model_hash: "99887766554433221100aabbccddeeff99887766554433221100aabbccddeeff",
      strategy_id: "11111111-1111-1111-1111-111111111111",
      model_family: "SURVIVAL_CQL",
      role: "FALLBACK_DEGRADED",
      calibration_kind: "PLATT",
      val_brier_baseline: 0.181,
      val_pr_auc: 0.688,
      oos_sharpe_lift: 0.14,
      health_state: "FALLBACK_DEGRADED",
      display_name: "Trailing Exit Helper · v1.9",
      version: "v1.9",
      broker_segment: "Index Options · Intraday",
      plain_description: "Suggests calm profit-locking exits; currently paused on safe simple rules.",
      accuracy_label: "69% accurate",
      edge_vs_simple_label: "+1.4% vs simple",
      simple_rule_return_pct: 16.4,
      with_ai_return_pct: 17.8,
      ece_score: 0.034,
      lcb_gain_label: "+5.6% safe floor",
      probation_days_done: 14,
      probation_days_required: 20,
      deployment_badge: "PROBATION",
      last_trained_ist: "18 Dec 2026 · 04:08 IST",
      psi: 0.27,
      drift_status_label: "Paused · Safe Rules",
      feature_importance: [
        { label: "Intraday Momentum Decay", pct: 39, color_token: "warn" },
        { label: "Spread Width", pct: 29, color_token: "paper" },
        { label: "Time to Market Close", pct: 32, color_token: "profit" },
      ],
      calibration_points: [
        { predicted_pct: 20, actual_pct: 18 },
        { predicted_pct: 40, actual_pct: 37 },
        { predicted_pct: 60, actual_pct: 58 },
        { predicted_pct: 80, actual_pct: 79 },
      ],
      version_history: [
        { version: "v1.9", trained_label: "18 Dec 2026", accuracy_pct: 69, edge_pct: 1.4, is_active: true },
        { version: "v1.8", trained_label: "01 Dec 2026", accuracy_pct: 67, edge_pct: 0.9, is_active: false },
      ],
    },
  ],
  healthy_count: 1,
  total_count: 2,
  net_edge_pct: 1.9,
  training_span: "2021–2026",
  overall_ece: 0.029,
  churn_guard_enabled: true,
  churn_otr_target: "≤ 20:1",
  trading_days_collected: 48,
  required_warmup_days: 30,
};

const DEFAULT_REGIME: CurrentRegimeResp = {
  active_macro: "TRENDING_LOW_VOL",
  active_intraday: "CALM_BALANCED",
  plain_mood_label: "Steady Uptrend",
  confidence_pct: 82,
  plain_mood_summary: "Prices are drifting smoothly upward with calm swings and healthy market breadth.",
  macro_probs: [0.62, 0.14, 0.11, 0.06, 0.02, 0.05],
  intraday_probs: [0.68, 0.2, 0.1, 0.02],
  gex_paise: 125_000_000_000,
  gex_adv_ratio: 0.018,
  changepoint_prob: 0.04,
  shock_threshold_pct: 65,
  shock_bypass_active: false,
  unknown_tail_flag: false,
  cas_lockout_active: false,
  dwell_elapsed_sec: 1800,
  dwell_min_sec: 900,
  updated_at_ist: "14:22 IST",
  trading_days_collected: 48,
  required_warmup_days: 30,
  timeline_60d: [
    { date_label: "06 Oct", uptrend_pct: 48, choppy_pct: 32, fear_pct: 14, drop_pct: 6, event_note: null },
    { date_label: "20 Oct", uptrend_pct: 55, choppy_pct: 28, fear_pct: 12, drop_pct: 5, event_note: null },
    { date_label: "04 Nov", uptrend_pct: 36, choppy_pct: 34, fear_pct: 22, drop_pct: 8, event_note: "Fear blip" },
    { date_label: "18 Nov", uptrend_pct: 60, choppy_pct: 24, fear_pct: 12, drop_pct: 4, event_note: null },
    { date_label: "02 Dec", uptrend_pct: 74, choppy_pct: 18, fear_pct: 6, drop_pct: 2, event_note: null },
    { date_label: "Today", uptrend_pct: 82, choppy_pct: 14, fear_pct: 3, drop_pct: 1, event_note: "Today" },
  ],
  shock_curve_2h: [
    { time_ist: "12:20", shock_pct: 6 },
    { time_ist: "12:45", shock_pct: 9 },
    { time_ist: "13:10", shock_pct: 14 },
    { time_ist: "13:35", shock_pct: 8 },
    { time_ist: "14:00", shock_pct: 5 },
    { time_ist: "14:22", shock_pct: 4 },
  ],
  market_structure: [
    { label: "Index Mood", value: "UPTREND", badge: "82% CONF", subtext: "Smooth upward drift with low volatility", tone: "profit" },
    { label: "Market Breadth", value: "BULLISH", badge: "72% A/D", subtext: "Most large stocks participating cleanly", tone: "profit" },
    { label: "Intraday Flow", value: "CALM", badge: "NORMAL", subtext: "Balanced order books, normal spreads", tone: "paper" },
    { label: "Tail Risk Guard", value: "CLEAR", badge: "LOW SHOCK", subtext: "Inside historical comfort bounds", tone: "profit" },
  ],
  recent_transitions: [
    {
      transition_id: "tr-1",
      timestamp_ist: "Today · 10:15 IST",
      horizon: "INTRADAY",
      from_mood: "Opening Range",
      to_mood: "Calm Balanced",
      trigger_pct: 78,
      dwell_elapsed_sec: 1200,
      sudden_shift_bypass: false,
    },
    {
      transition_id: "tr-2",
      timestamp_ist: "Yesterday · 14:40 IST",
      horizon: "MACRO",
      from_mood: "Choppy Range",
      to_mood: "Steady Uptrend",
      trigger_pct: 81,
      dwell_elapsed_sec: 3600,
      sudden_shift_bypass: false,
    },
  ],
};

const DEFAULT_AFFINITY: RegimeAffinityMatrixResp = {
  affinity_cells: [
    { strategy_label: "NIFTY Trend Condor", regime_key: "Steady Uptrend", mu_n: 0.64, affinity_lcb: 0.41, n_live: 42 },
    { strategy_label: "NIFTY Range Iron", regime_key: "Calm Range", mu_n: 0.52, affinity_lcb: 0.31, n_live: 27 },
    { strategy_label: "BANKNIFTY MeanRev", regime_key: "High Volatility", mu_n: 0.48, affinity_lcb: 0.25, n_live: 19 },
  ],
  compatibility_rows: [
    {
      strategy_family: "Trend Following",
      trend_mult: 1.18,
      trend_tag: "Boost",
      range_mult: 0.85,
      range_tag: "Muted",
      high_vol_mult: 1.0,
      high_vol_tag: "Neutral",
      panic_mult: 0.25,
      panic_tag: "Blocked",
    },
    {
      strategy_family: "Range Mean-Reversion",
      trend_mult: 0.8,
      trend_tag: "Muted",
      range_mult: 1.15,
      range_tag: "Boost",
      high_vol_mult: 0.9,
      high_vol_tag: "Neutral",
      panic_mult: 0.0,
      panic_tag: "Blocked",
    },
    {
      strategy_family: "Protective Spreads",
      trend_mult: 1.0,
      trend_tag: "Neutral",
      range_mult: 1.05,
      range_tag: "Boost",
      high_vol_mult: 1.1,
      high_vol_tag: "Boost",
      panic_mult: 0.6,
      panic_tag: "Muted",
    },
  ],
  underserved_regimes: [
    { mood_label: "High Volatility Chop", frequency: 0.21, coverage: 0.3, gap_score: 0.68 },
    { mood_label: "Event / Expiry Swing", frequency: 0.14, coverage: 0.25, gap_score: 0.59 },
    { mood_label: "Sharp Drop Reversal", frequency: 0.06, coverage: 0.1, gap_score: 0.51 },
  ],
};

const DEFAULT_ALLOCATIONS: RegimeAllocationsResp = {
  allocations: [
    {
      strategy_id: "s-1",
      strategy_label: "NIFTY Intraday Trend",
      directive: "Active",
      weight_pct: 38.0,
      capital_budget_paise: 38_000_000,
      cluster_id: "Index Trend",
      reason: "Strong fit with steady uptrend",
    },
    {
      strategy_id: "s-2",
      strategy_label: "BANKNIFTY Mean-Rev",
      directive: "Scaled",
      weight_pct: 22.0,
      capital_budget_paise: 22_000_000,
      cluster_id: "Index Range",
      reason: "Reduced weight during smooth trend",
    },
    {
      strategy_id: "s-3",
      strategy_label: "Gold Intraday Breakout",
      directive: "Active",
      weight_pct: 18.0,
      capital_budget_paise: 18_000_000,
      cluster_id: "Commodities",
      reason: "Low overlap with equity index sleeves",
    },
  ],
  max_pairwise_corr: 0.42,
  corr_cap: 0.65,
  portfolio_ann_vol_pct: 9.8,
  target_ann_vol_pct: 12.0,
  vol_scale_factor: 1.0,
};

const DEFAULT_AUTOFACTORY: AutoFactoryStatusResp = {
  active_campaign_id: "00000000-0000-0000-0000-000000000001",
  state: "PAUSED_OPERATOR",
  current_stage: 6,
  trials_used: 1420,
  gpu_hours_used: 2.1,
  llm_usd_used: 0.0,
  weekly_gpu_hours_used: 9.4,
  weekly_gpu_hours_cap: 20.0,
  allowed_window_ist: "16:30 – 08:30 IST",
  paused_for_live_priority: false,
  active_shadow_slot_count: 6,
  max_shadow_slots: 10,
  config: {
    autonomy_enabled: false,
    max_trials_per_night: 2500,
    max_gpu_hours: 4.0,
    max_llm_usd_per_day: 0.0,
    preempt_before_open_ist: "08:30",
    max_shadow_slots: 10,
    min_shadow_days: 10,
    min_shadow_trades: 30,
    ablation_min_sharpe_lift: 0.1,
  },
};

const DEFAULT_FUNNEL: AutoFactoryFunnelResp = {
  campaign_id: "00000000-0000-0000-0000-000000000001",
  stages: [
    { stage: 1, label: "Market Gap Scoring", count: 48 },
    { stage: 2, label: "Candidate Idea Generation", count: 1420 },
    { stage: 3, label: "Fast History Screen", count: 240 },
    { stage: 4, label: "Walk-Forward & Overfit Gate", count: 36 },
    { stage: 5, label: "AI Lift Safety Check", count: 18 },
    { stage: 6, label: "Paper Practice Tournament", count: 6 },
    { stage: 7, label: "Ready for Human Review", count: 1 },
  ],
  stage1_gap_scores: [
    { market: "BANKNIFTY", mood_label: "High Volatility", gap_score: 0.68 },
    { market: "NIFTY", mood_label: "Expiry Swing", gap_score: 0.59 },
  ],
  rejection_breakdown: { "Overfit Guard": 184, "Low Net Edge": 112 },
  dossier_ids: [],
};

const DEFAULT_SLOTS: ShadowSlotItem[] = [
  {
    slot_id: "slot-1",
    strategy_id: "NIFTY-VWAP-TREND-V3",
    status: "ACTIVE",
    age_trading_days: 14,
    shadow_trades: 38,
    shadow_priority_score: 0.84,
    shadow_max_dd_bps: 140,
    backtest_max_dd_bps: 130,
    slot_number: 1,
    sharpe_lift: 0.21,
    slippage_drift_pct: 4.2,
    win_rate_drift_pp: 1.1,
    norm_dsr: 0.96,
  },
  {
    slot_id: "slot-2",
    strategy_id: "BANKNIFTY-VOL-IRON-V2",
    status: "ACTIVE",
    age_trading_days: 11,
    shadow_trades: 31,
    shadow_priority_score: 0.77,
    shadow_max_dd_bps: 185,
    backtest_max_dd_bps: 170,
    slot_number: 2,
    sharpe_lift: 0.16,
    slippage_drift_pct: 6.1,
    win_rate_drift_pp: -0.8,
    norm_dsr: 0.95,
  },
  {
    slot_id: "slot-3",
    strategy_id: "GOLDM-BREAKOUT-V1",
    status: "GRADUATED",
    age_trading_days: 20,
    shadow_trades: 44,
    shadow_priority_score: 0.89,
    shadow_max_dd_bps: 110,
    backtest_max_dd_bps: 115,
    slot_number: 3,
    sharpe_lift: 0.25,
    slippage_drift_pct: 2.3,
    win_rate_drift_pp: 2.0,
    norm_dsr: 0.97,
  },
];

const DEFAULT_RL_STATUS: RlClosedLoopStatusResp = {
  loop1_calibration_age_hours: 18,
  active_replay_manifest: {
    manifest_id: "manifest-1",
    live_rows: 1240,
    paper_rows: 3820,
    counterfactual_rows: 940,
    skipped_rows: 610,
    skipped_fraction_bps: 920,
  },
  active_policy_id: "pol-active",
  active_policy_label: "Conservative Replay v2",
  paper_probation_trading_days: 16,
  required_probation_days: 20,
  governance_gate1_eligible: false,
  draining_open_campaigns: 2,
  backtest_to_paper_gap_r: -0.06,
  paper_to_live_gap_r: -0.04,
  loop1_last_run_ist: "Sat 06:00 IST",
  loop1_error_pct: 8.4,
  cvar_tail_penalty_enabled: true,
  feature_schema_hash_hex: "0000",
  available_rollback_policies: [
    { policy_id: "pol-active", label: "Conservative Replay v2", is_safe_baseline: false, is_active: true },
    { policy_id: "pol-safe", label: "Simple Fixed Rules", is_safe_baseline: true, is_active: false },
  ],
};

const DEFAULT_OPE: RlOpeEvaluationsResp = {
  total: 2,
  items: [
    {
      eval_id: "eval-1",
      algorithm: "CQL",
      dr_ope_estimate_bps: 18.4,
      dr_ope_lcb95_bps: 9.2,
      incumbent_ope_bps: 6.1,
      ece_score: 0.024,
      regime_deltas_pct: {
        Steady_Uptrend: 4.1,
        Calm_Range: 2.3,
        High_Volatility: 1.5,
        Event_Swing: 0.9,
        Sharp_Drop: 1.2,
      },
      min_regime_delta_pct: 0.9,
      passed_all_gates: true,
    },
    {
      eval_id: "eval-2",
      algorithm: "IQL",
      dr_ope_estimate_bps: 12.1,
      dr_ope_lcb95_bps: 3.4,
      incumbent_ope_bps: 6.1,
      ece_score: 0.038,
      regime_deltas_pct: {
        Steady_Uptrend: 3.2,
        Calm_Range: 1.8,
        High_Volatility: -0.6,
        Event_Swing: 0.4,
        Sharp_Drop: 0.1,
      },
      min_regime_delta_pct: -0.6,
      passed_all_gates: false,
    },
  ],
};

const DEFAULT_DIRECTIVES: RlFeedbackDirectivesResp = {
  total: 1,
  items: [
    {
      directive_id: "dir-1",
      source_eval_id: "eval-1",
      trading_week_end: "2026-12-25",
      target_component: "C04_DISCOVERY",
      global_n_before: 18420,
      global_n_after: 18590,
      brief_blake3_hex: "0000",
      discovery_priors_bps: {
        trend_pullback: 120,
        expiry_whipsaw: -80,
      },
    },
  ],
};

const DEFAULT_COMPUTE: ComputeStatusResp = {
  chip_id: "Apple Silicon",
  backend_active: "METAL",
  unified_mem_cap_pct: 50,
  active_tile_bytes: 268_435_456,
  unaligned_copy_total: 0,
  host_profile_label: "Apple Silicon · 128 GB",
  total_ram_gb: 128,
  local_ai_ram_gate_gb: 64,
  local_ai_eligible: true,
};

const MACRO_LABELS = [
  "Steady Uptrend",
  "Calm Range",
  "Choppy High Vol",
  "Fast Trend High Vol",
  "Sharp Drop / Panic",
  "Event / Expiry",
];

const INTRADAY_LABELS = [
  "Calm Balanced",
  "Directional Impulse",
  "Whipsaw Chop",
  "Liquidity Vacuum",
];

/**
 * View 8 · AI & Market Mood (`/ml-autofactory`, shortcut `g 8`, Paper `09.1`–`09.9`).
 * Fully wired to live REST + WebSocket updates with zero internal jargon and zero manual trade UI.
 */
export function MlRegimeAutoFactory({
  onNotify,
  onNavigateToMachine,
  onNavigateToDiscovery,
  initialTab = "overview",
  initialViewState = "ready",
  initialAutonomyEnabled,
  initialBoundsError = null,
  initialShockActive = false,
  initialOpenModal = null,
  disableLiveFetch = false,
}: MlRegimeAutoFactoryProps) {
  const [activeTab, setActiveTab] = useState<AiMoodTab>(initialTab);
  const [viewState, setViewState] = useState<"ready" | "loading" | "warmup" | "idle_slots" | "error">(
    initialViewState,
  );
  const liveEmptyModels: AllMlModelsResp = {
    models: [],
    healthy_count: 0,
    total_count: 0,
    net_edge_pct: 0,
    training_span: "2021–2026",
    overall_ece: 0,
    churn_guard_enabled: true,
    churn_otr_target: "<= 20:1",
    trading_days_collected: 0,
    required_warmup_days: 30,
  };
  const liveEmptyRegime: CurrentRegimeResp = {
    active_macro: "AWAITING_DATA",
    active_intraday: "AWAITING_DATA",
    plain_mood_label: "Awaiting Live Data",
    confidence_pct: 0,
    plain_mood_summary: "Connect a live broker feed to compute intraday market mood.",
    macro_probs: [0, 0, 0, 0, 0, 0],
    intraday_probs: [0, 0, 0, 0],
    gex_paise: 0,
    gex_adv_ratio: 0,
    changepoint_prob: 0,
    shock_threshold_pct: 65,
    shock_bypass_active: initialShockActive,
    unknown_tail_flag: false,
    cas_lockout_active: false,
    dwell_elapsed_sec: 0,
    dwell_min_sec: 900,
    updated_at_ist: "Awaiting live data",
    trading_days_collected: 0,
    required_warmup_days: 30,
    timeline_60d: [],
    shock_curve_2h: [],
    market_structure: [],
    recent_transitions: [],
  };
  const liveEmptyAutoFactory: AutoFactoryStatusResp = {
    active_campaign_id: "00000000-0000-0000-0000-000000000000",
    state: initialAutonomyEnabled ? "RUNNING_CAMPAIGN" : "PAUSED_OPERATOR",
    current_stage: 1,
    trials_used: 0,
    gpu_hours_used: 0,
    llm_usd_used: 0,
    weekly_gpu_hours_used: 0,
    weekly_gpu_hours_cap: 28,
    allowed_window_ist: "23:00 – 06:00 IST",
    paused_for_live_priority: true,
    active_shadow_slot_count: 0,
    max_shadow_slots: 10,
    config: {
      autonomy_enabled: initialAutonomyEnabled ?? false,
      max_trials_per_night: 5000,
      max_gpu_hours: 6,
      max_llm_usd_per_day: 25,
      preempt_before_open_ist: "08:45",
      max_shadow_slots: 10,
      min_shadow_days: 20,
      min_shadow_trades: 30,
      ablation_min_sharpe_lift: 0.15,
    },
  };
  const liveEmptyFunnel: AutoFactoryFunnelResp = {
    campaign_id: "00000000-0000-0000-0000-000000000000",
    stages: [
      { stage: 1, label: "Market Gaps Selected", count: 0 },
      { stage: 2, label: "Ideas Generated", count: 0 },
      { stage: 3, label: "Deduped & Backtested", count: 0 },
      { stage: 4, label: "Passed Stress Gauntlet", count: 0 },
      { stage: 5, label: "Passed AI Lift Check", count: 0 },
      { stage: 6, label: "Active Practice Slots", count: 0 },
      { stage: 7, label: "Ready for Approval", count: 0 },
    ],
    stage1_gap_scores: [],
    rejection_breakdown: {},
    dossier_ids: [],
  };

  const [modelsResp, setModelsResp] = useState<AllMlModelsResp>(
    disableLiveFetch ? DEFAULT_MODELS_RESP : liveEmptyModels,
  );
  const [regime, setRegime] = useState<CurrentRegimeResp>(() =>
    disableLiveFetch
      ? initialShockActive
        ? { ...DEFAULT_REGIME, shock_bypass_active: true, changepoint_prob: 0.78 }
        : DEFAULT_REGIME
      : liveEmptyRegime,
  );
  const [affinity, setAffinity] = useState<RegimeAffinityMatrixResp>(
    disableLiveFetch
      ? DEFAULT_AFFINITY
      : { affinity_cells: [], compatibility_rows: [], underserved_regimes: [] },
  );
  const [allocations, setAllocations] = useState<RegimeAllocationsResp>(
    disableLiveFetch
      ? DEFAULT_ALLOCATIONS
      : {
          allocations: [],
          max_pairwise_corr: 0,
          corr_cap: 0.65,
          portfolio_ann_vol_pct: 0,
          target_ann_vol_pct: 12,
          vol_scale_factor: 1,
        },
  );
  const [autoFactory, setAutoFactory] = useState<AutoFactoryStatusResp>(() =>
    disableLiveFetch
      ? initialAutonomyEnabled === undefined
        ? DEFAULT_AUTOFACTORY
        : {
            ...DEFAULT_AUTOFACTORY,
            state: initialAutonomyEnabled ? "RUNNING_CAMPAIGN" : "PAUSED_OPERATOR",
            config: { ...DEFAULT_AUTOFACTORY.config, autonomy_enabled: initialAutonomyEnabled },
          }
      : liveEmptyAutoFactory,
  );
  const [funnel, setFunnel] = useState<AutoFactoryFunnelResp>(
    disableLiveFetch ? DEFAULT_FUNNEL : liveEmptyFunnel,
  );
  const [slots, setSlots] = useState<ShadowSlotItem[]>(
    disableLiveFetch ? (initialViewState === "idle_slots" ? [] : DEFAULT_SLOTS) : [],
  );
  const [slotFilter, setSlotFilter] = useState<string>("ALL");
  const [rlStatus, setRlStatus] = useState<RlClosedLoopStatusResp>(
    disableLiveFetch
      ? DEFAULT_RL_STATUS
      : {
          ...DEFAULT_RL_STATUS,
          active_policy_label: "Awaiting live data",
          loop1_last_run_ist: "Not yet run",
          loop1_error_pct: 0,
          paper_probation_trading_days: 0,
          governance_gate1_eligible: false,
          draining_open_campaigns: 0,
          backtest_to_paper_gap_r: 0,
          paper_to_live_gap_r: 0,
          active_replay_manifest: {
            manifest_id: "awaiting-live-data",
            live_rows: 0,
            paper_rows: 0,
            counterfactual_rows: 0,
            skipped_rows: 0,
            skipped_fraction_bps: 0,
          },
          available_rollback_policies: [],
        },
  );
  const [opeResp, setOpeResp] = useState<RlOpeEvaluationsResp>(
    disableLiveFetch ? DEFAULT_OPE : { total: 0, items: [] },
  );
  const [directivesResp, setDirectivesResp] = useState<RlFeedbackDirectivesResp>(
    disableLiveFetch ? DEFAULT_DIRECTIVES : { total: 0, items: [] },
  );
  const [compute, setCompute] = useState<ComputeStatusResp>(
    disableLiveFetch
      ? DEFAULT_COMPUTE
      : { ...DEFAULT_COMPUTE, active_tile_bytes: 0, unaligned_copy_total: 0 },
  );
  const [localAi, setLocalAi] = useState<{
    preset: "splash" | "omlx" | "openai_compatible" | "disabled";
    baseUrl: string;
    model: string;
    reachable: boolean;
  }>({
    preset: "splash",
    baseUrl: "http://127.0.0.1:8000/v1",
    model: "mlx-community/Qwen3.6-35B-A3B-6bit",
    reachable: disableLiveFetch,
  });

  const [expandedHash, setExpandedHash] = useState<string | null>(
    disableLiveFetch ? (DEFAULT_MODELS_RESP.models[0]?.ml_model_hash ?? null) : null,
  );
  const [boundsError, setBoundsError] = useState<string | null>(initialBoundsError);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [toggleBusy, setToggleBusy] = useState(false);
  const [budgetBusy, setBudgetBusy] = useState(false);
  const [resetBusy, setResetBusy] = useState(false);
  const [resetError, setResetError] = useState<string | null>(null);
  const [rollbackBusy, setRollbackBusy] = useState(false);

  const [openModal, setOpenModal] = useState<"reset" | "budget" | "history" | "shift_log" | null>(
    initialOpenModal,
  );
  const [selectedModel, setSelectedModel] = useState<MlModelScorecard | null>(
    disableLiveFetch
      ? (DEFAULT_MODELS_RESP.models.find((m) => m.health_state !== "HEALTHY") ??
        DEFAULT_MODELS_RESP.models[0] ??
        null)
      : null,
  );

  const wsDebounceRef = useRef<number | null>(null);

  const loadAll = useCallback(async () => {
    try {
      const results = await Promise.allSettled([
        api.listAllMlModels(),
        api.getRegimeCurrent(),
        api.getRegimeAffinityMatrix(),
        api.getRegimeAllocations(),
        api.getAutoFactoryStatus(),
        api.getAutoFactoryShadowSlots(),
        api.getRlClosedLoopStatus(),
        api.getRlOpeEvaluations({ limit: 25 }),
        api.getRlFeedbackDirectives({ limit: 25 }),
        api.getComputeStatus(),
        api.getAiEngineConfig(),
      ]);

      let anyOk = false;
      const [mR, rR, aR, alR, afR, slR, rlR, oR, dR, cR, aiR] = results;

      if (mR.status === "fulfilled") {
        setModelsResp(mR.value);
        anyOk = true;
      }
      if (rR.status === "fulfilled") {
        setRegime(rR.value);
        anyOk = true;
      }
      if (aR.status === "fulfilled") {
        setAffinity(aR.value);
        anyOk = true;
      }
      if (alR.status === "fulfilled") {
        setAllocations(alR.value);
        anyOk = true;
      }
      if (afR.status === "fulfilled") {
        setAutoFactory(afR.value);
        anyOk = true;
        try {
          const fn = await api.getAutoFactoryFunnel(afR.value.active_campaign_id);
          setFunnel(fn);
        } catch {
          // Keep existing funnel snapshot if unavailable.
        }
      }
      if (slR.status === "fulfilled") {
        setSlots(slR.value);
        anyOk = true;
      }
      if (rlR.status === "fulfilled") {
        setRlStatus(rlR.value);
        anyOk = true;
      }
      if (oR.status === "fulfilled") {
        setOpeResp(oR.value);
        anyOk = true;
      }
      if (dR.status === "fulfilled") {
        setDirectivesResp(dR.value);
        anyOk = true;
      }
      if (cR.status === "fulfilled") {
        setCompute(cR.value);
        anyOk = true;
      }
      if (aiR.status === "fulfilled") {
        const p = aiR.value.preset?.toLowerCase();
        setLocalAi({
          preset:
            p === "omlx"
              ? "omlx"
              : p === "openai_compatible"
                ? "openai_compatible"
                : p === "disabled"
                  ? "disabled"
                  : "splash",
          baseUrl: aiR.value.base_url || "http://127.0.0.1:8000/v1",
          model: aiR.value.model || "mlx-community/Qwen3.6-35B-A3B-6bit",
          reachable: Boolean(aiR.value.reachable),
        });
        anyOk = true;
      }

      if (anyOk) {
        setLoadError(null);
        setViewState((prev) => (prev === "loading" || prev === "error" ? "ready" : prev));
      }
    } catch (err) {
      setLoadError(err instanceof Error ? err.message : "Could not reach gateway");
    }
  }, []);

  useEffect(() => {
    if (disableLiveFetch) return;
    void loadAll();
  }, [disableLiveFetch, loadAll]);

  // Subscribe to real-time updates on `/ws/v1/stream` with clean teardown
  useEffect(() => {
    if (disableLiveFetch || typeof window === "undefined" || typeof WebSocket === "undefined") {
      return;
    }
    const proto = window.location.protocol === "https:" ? "wss:" : "ws:";
    let ws: WebSocket | null = null;
    try {
      ws = new WebSocket(`${proto}//${window.location.host}/ws/v1/stream`);
      ws.onopen = () => {
        ws?.send(
          JSON.stringify({
            action: "subscribe",
            topics: [
              "tf.ml.drift.alert",
              "tf.autofactory.status",
              "tf.rl.policy.changed",
              "tf.regime.shift",
            ],
          }),
        );
      };
      ws.onmessage = () => {
        if (wsDebounceRef.current !== null) window.clearTimeout(wsDebounceRef.current);
        wsDebounceRef.current = window.setTimeout(() => {
          void loadAll();
        }, 350);
      };
    } catch {
      // Non-fatal: UI still functions cleanly via REST refresh.
    }
    return () => {
      if (wsDebounceRef.current !== null) window.clearTimeout(wsDebounceRef.current);
      ws?.close();
    };
  }, [disableLiveFetch, loadAll]);

  const handleToggleDiscovery = async (enabled: boolean) => {
    setToggleBusy(true);
    try {
      if (!disableLiveFetch) {
        const ack = await api.toggleAutoFactory(
          enabled,
          enabled ? "Operator resumed overnight discovery" : "Operator paused overnight discovery",
        );
        setAutoFactory((prev) => ({
          ...prev,
          state: ack.state,
          config: { ...prev.config, autonomy_enabled: ack.autonomy_enabled },
        }));
      } else {
        setAutoFactory((prev) => ({
          ...prev,
          state: enabled ? "RUNNING_CAMPAIGN" : "PAUSED_OPERATOR",
          config: { ...prev.config, autonomy_enabled: enabled },
        }));
      }
      onNotify?.(
        enabled
          ? "Overnight Discovery resumed (live trading & stop safety stay independent)."
          : "Overnight Discovery paused (live positions & risk limits unaffected).",
      );
    } catch (err) {
      onNotify?.(err instanceof Error ? err.message : "Could not update discovery switch.");
    } finally {
      setToggleBusy(false);
    }
  };

  const handleSaveBudgets = async (patch: Partial<AutoFactoryConfig>) => {
    if (
      patch.max_trials_per_night !== undefined &&
      (patch.max_trials_per_night < 100 || patch.max_trials_per_night > 100_000)
    ) {
      setBoundsError("Nightly trial budget must stay between 100 and 100,000.");
      return;
    }
    if (
      patch.max_gpu_hours !== undefined &&
      (patch.max_gpu_hours < 0.5 || patch.max_gpu_hours > 18.0)
    ) {
      setBoundsError("Nightly GPU hours must stay between 0.5 and 18.0 hrs.");
      return;
    }
    setBudgetBusy(true);
    setBoundsError(null);
    try {
      if (!disableLiveFetch) {
        const updated = await api.patchAutoFactoryConfig(patch);
        setAutoFactory((prev) => ({
          ...prev,
          max_shadow_slots: updated.max_shadow_slots,
          config: updated,
        }));
      } else {
        setAutoFactory((prev) => ({
          ...prev,
          config: { ...prev.config, ...patch },
        }));
      }
      setOpenModal(null);
      onNotify?.("Nightly discovery budget limits saved.");
    } catch (err) {
      setBoundsError(err instanceof Error ? err.message : "Budget update rejected by safety limits.");
    } finally {
      setBudgetBusy(false);
    }
  };

  const handleConfirmResetHelper = async (totpCode: string, reason: string) => {
    if (!selectedModel) return;
    setResetBusy(true);
    setResetError(null);
    try {
      if (!disableLiveFetch) {
        await api.clearMlFallback(selectedModel.ml_model_hash, totpCode, reason);
        await loadAll();
      } else {
        setModelsResp((prev) => ({
          ...prev,
          models: prev.models.map((m) =>
            m.ml_model_hash === selectedModel.ml_model_hash
              ? { ...m, health_state: "HEALTHY", role: "CHAMPION", drift_status_label: "Drift Low" }
              : m,
          ),
        }));
      }
      setOpenModal(null);
      onNotify?.("AI helper re-enabled after 6-Digit Phone Code confirmation.");
    } catch (err) {
      setResetError(err instanceof Error ? err.message : "Verification failed. Check your 6-digit phone code.");
    } finally {
      setResetBusy(false);
    }
  };

  const handleRetryHealthCheck = async (modelHash: string) => {
    try {
      if (!disableLiveFetch) {
        const res = await api.retryMlHealthCheck(modelHash);
        onNotify?.(res.summary);
        await loadAll();
      } else {
        onNotify?.("Health check completed.");
      }
    } catch (err) {
      onNotify?.(err instanceof Error ? err.message : "Health check could not complete.");
    }
  };

  const handleRollbackModelVersion = async (modelHash: string, targetVersion: string) => {
    setRollbackBusy(true);
    try {
      if (!disableLiveFetch) {
        const res = await api.rollbackMlModel(
          modelHash,
          targetVersion,
          "Operator restored prior verified model version",
        );
        onNotify?.(res.summary);
        await loadAll();
      } else {
        onNotify?.(`Restored model version ${targetVersion}.`);
      }
      setOpenModal(null);
    } catch (err) {
      onNotify?.(err instanceof Error ? err.message : "Could not restore model version.");
    } finally {
      setRollbackBusy(false);
    }
  };

  const handleInstantRlRollback = async (policyId: string) => {
    setRollbackBusy(true);
    try {
      if (!disableLiveFetch) {
        await api.rollbackRlPolicy(policyId, "Operator triggered instant safe rollback");
        await loadAll();
      }
      onNotify?.("Rolled back immediately to safe baseline policy. Open trades drain safely.");
    } catch (err) {
      onNotify?.(err instanceof Error ? err.message : "Could not roll back learning policy.");
    } finally {
      setRollbackBusy(false);
    }
  };

  const handleFilterOpe = async (algorithm: string | null, passedOnly: boolean) => {
    if (disableLiveFetch) return;
    try {
      const next = await api.getRlOpeEvaluations({
        algorithm: algorithm ?? undefined,
        passed_only: passedOnly,
        limit: 25,
      });
      setOpeResp(next);
    } catch {
      // Keep previous view on transient error.
    }
  };

  const autonomyEnabled = autoFactory.config.autonomy_enabled;
  const shockPct = Math.round(regime.changepoint_prob * 100);
  const filteredSlots =
    slotFilter === "ALL" ? slots : slots.filter((s) => s.status.toUpperCase() === slotFilter);
  const activeSlotCount = Math.min(
    autoFactory.max_shadow_slots || 10,
    Math.max(autoFactory.active_shadow_slot_count, slots.filter((s) => s.status === "ACTIVE").length),
  );
  const trialsPct = Math.min(
    100,
    Math.round((autoFactory.trials_used / Math.max(1, autoFactory.config.max_trials_per_night)) * 100),
  );
  const gpuPct = Math.min(
    100,
    Math.round((autoFactory.gpu_hours_used / Math.max(0.5, autoFactory.config.max_gpu_hours)) * 100),
  );

  return (
    <div className="space-y-5" data-testid="ml-regime-autofactory-view">
      {/* Header Strip */}
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="space-y-1">
          <div className="flex flex-wrap items-center gap-2">
            <h2 className="flex items-center gap-2 text-lg font-semibold">
              <Brain className="h-5 w-5 text-primary" />
              AI &amp; Market Mood
            </h2>
            <Badge variant={regime.shock_bypass_active ? "destructive" : "success"}>
              {regime.plain_mood_label} · {regime.confidence_pct}%
            </Badge>
            <Badge variant="outline" className="hidden sm:inline-flex">
              Updated {regime.updated_at_ist}
            </Badge>
          </div>
          <p className="text-xs text-muted-foreground">
            Live market mood radar, helper accuracy vs simple rules, overnight discovery funnel, and self-learning safety gates.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <Button
            variant="outline"
            size="sm"
            onClick={() => setOpenModal("budget")}
            data-testid="edit-nightly-budget-btn"
          >
            <Sliders className="h-3.5 w-3.5" /> Edit Nightly Budget
          </Button>
          <Badge variant={autonomyEnabled ? "success" : "secondary"}>
            {autonomyEnabled ? "Discovery Active" : "Discovery Paused"}
          </Badge>
          <Button
            variant={autonomyEnabled ? "outline" : "default"}
            size="sm"
            disabled={toggleBusy}
            data-testid="toggle-autonomy-btn"
            onClick={() => void handleToggleDiscovery(!autonomyEnabled)}
          >
            {autonomyEnabled ? (
              <>
                <PauseCircle className="h-4 w-4" /> Pause Discovery
              </>
            ) : (
              <>
                <PlayCircle className="h-4 w-4" /> Resume Discovery
              </>
            )}
          </Button>
        </div>
      </div>

      {/* Sudden-Shift Safety Banner (Paper 09.2) */}
      {regime.shock_bypass_active && (
        <Alert variant="destructive" data-testid="sudden-shift-alert">
          <ShieldAlert className="h-4 w-4" />
          <AlertTitle>Sudden Shift Safeguard Active ({shockPct}%)</AlertTitle>
          <AlertDescription className="flex flex-wrap items-center justify-between gap-2 text-xs">
            <span>
              Market conditions shifted rapidly above the {regime.shock_threshold_pct}% threshold. AI helpers
              are paused and safe simple rules are protecting capital.
            </span>
            <Button variant="outline" size="sm" onClick={() => setOpenModal("shift_log")}>
              Inspect Shift Log
            </Button>
          </AlertDescription>
        </Alert>
      )}

      {/* Navigation Tabs (Paper 09.1, 09.5, 09.6, 09.2/09.7) */}
      <div
        role="tablist"
        aria-label="AI and Market Mood sections"
        className="flex flex-wrap gap-1.5 border-b pb-2"
      >
        {(
          [
            { id: "overview", label: "Mood & Helpers", icon: Activity },
            { id: "structure", label: "Market Structure", icon: Layers },
            { id: "training", label: "Training & Safety Gate", icon: ShieldCheck },
            { id: "budgets", label: "Budgets & Fallbacks", icon: Sliders },
          ] as const
        ).map(({ id, label, icon: Icon }) => (
          <Button
            key={id}
            role="tab"
            aria-selected={activeTab === id}
            size="sm"
            variant={activeTab === id ? "default" : "ghost"}
            data-testid={`ai-mood-tab-${id}`}
            onClick={() => setActiveTab(id)}
          >
            <Icon className="h-3.5 w-3.5" /> {label}
          </Button>
        ))}
      </div>

      {/* Operational States (Paper 09.3) */}
      {viewState === "loading" && (
        <div className="grid gap-4 md:grid-cols-2" data-testid="ai-mood-loading-state">
          {[1, 2, 3, 4].map((n) => (
            <Card key={n} className="animate-pulse">
              <CardHeader>
                <div className="h-4 w-40 rounded bg-muted" />
                <div className="h-3 w-64 rounded bg-muted" />
              </CardHeader>
              <CardContent>
                <div className="h-28 rounded bg-muted/60" />
              </CardContent>
            </Card>
          ))}
        </div>
      )}

      {viewState === "error" && (
        <Alert variant="destructive" data-testid="ai-mood-error-state">
          <AlertTriangle className="h-4 w-4" />
          <AlertTitle>Could not load AI &amp; Market Mood</AlertTitle>
          <AlertDescription className="flex flex-wrap items-center justify-between gap-2 text-xs">
            <span>{loadError ?? "Temporary connection issue. Trading safety rules remain active."}</span>
            <Button size="sm" variant="outline" onClick={() => void loadAll()}>
              <RefreshCw className="h-3.5 w-3.5" /> Retry
            </Button>
          </AlertDescription>
        </Alert>
      )}

      {viewState === "warmup" && (
        <Alert data-testid="ai-mood-warmup-state">
          <Activity className="h-4 w-4" />
          <AlertTitle>
            Collecting History · {Math.min(modelsResp.trading_days_collected, modelsResp.required_warmup_days)} /{" "}
            {modelsResp.required_warmup_days} Trading Days
          </AlertTitle>
          <AlertDescription className="text-xs">
            AI helpers stay safely on simple fixed rules until 30 full trading days of live market history are collected.
          </AlertDescription>
        </Alert>
      )}

      {/* TAB 1: OVERVIEW (09.1 Desktop, 09.8 Mobile, 09.9 Tablet) */}
      {activeTab === "overview" && viewState !== "loading" && (
        <div className="space-y-5">
          {/* Mobile Compact Summary (Paper 09.8 < sm) */}
          <div className="grid gap-3 sm:hidden" data-testid="mobile-mood-summary">
            <Card>
              <CardHeader className="pb-2">
                <CardTitle className="text-sm">Live Market Mood Probabilities</CardTitle>
              </CardHeader>
              <CardContent className="space-y-2 text-xs">
                {[
                  { label: regime.plain_mood_label || "Awaiting Live Data", pct: regime.confidence_pct, color: "var(--color-profit, #10b981)" },
                  { label: "Calm Range", pct: Math.round((regime.macro_probs[1] ?? 0) * 100), color: "var(--color-paper-bright, #3b82f6)" },
                  { label: "Shock / High Vol (Safe)", pct: shockPct, color: "var(--color-warn, #f59e0b)" },
                ].map((row) => (
                  <div key={row.label} className="space-y-1">
                    <div className="flex justify-between">
                      <span>{row.label}</span>
                      <span className="font-mono font-semibold">{row.pct}%</span>
                    </div>
                    <div className="h-2 rounded-full bg-muted overflow-hidden">
                      <div className="h-full rounded-full" style={{ width: `${row.pct}%`, backgroundColor: row.color }} />
                    </div>
                  </div>
                ))}
              </CardContent>
            </Card>
            <Card>
              <CardHeader className="pb-2">
                <div className="flex items-center justify-between">
                  <CardTitle className="text-sm">Overnight AI Funnel</CardTitle>
                  <Badge variant="outline">
                    {activeSlotCount} / {autoFactory.max_shadow_slots || 10} Slots
                  </Badge>
                </div>
              </CardHeader>
              <CardContent className="text-xs text-muted-foreground">
                {funnel.stages.find((s) => s.stage === 2)?.count.toLocaleString("en-IN") ?? "0"} Explored →{" "}
                {funnel.stages.find((s) => s.stage === 4)?.count.toLocaleString("en-IN") ?? "0"} Passed →{" "}
                {activeSlotCount} Practice →{" "}
                {funnel.stages.find((s) => s.stage === 7)?.count.toLocaleString("en-IN") ?? "0"} Ready
              </CardContent>
            </Card>
          </div>

          {/* Row 1: Market Mood Radar + AI Helpers vs Simple Rules (09.1 & 09.9 Tablet split) */}
          <div className="grid gap-4 md:grid-cols-2">
            {/* Market Mood Radar */}
            <Card>
              <CardHeader>
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <CardTitle className="text-base">Market Mood Radar</CardTitle>
                    <CardDescription>{regime.plain_mood_summary}</CardDescription>
                  </div>
                  <Button variant="outline" size="sm" onClick={() => setOpenModal("shift_log")}>
                    Inspect Shift Log
                  </Button>
                </div>
              </CardHeader>
              <CardContent className="space-y-4">
                <MarketMoodTimelineSvg points={regime.timeline_60d} />

                <div className="grid gap-3 lg:grid-cols-2">
                  <div className="space-y-1.5">
                    <p className="text-xs font-semibold">Daily Mood Mix</p>
                    {MACRO_LABELS.map((label, i) => {
                      const pct = Math.round((regime.macro_probs[i] ?? 0) * 100);
                      return (
                        <div key={label} className="space-y-0.5 text-[11px]">
                          <div className="flex justify-between">
                            <span className="text-muted-foreground">{label}</span>
                            <span className="font-mono tabular-nums">{pct}%</span>
                          </div>
                          <div className="h-1.5 rounded-full bg-muted overflow-hidden">
                            <div
                              className="h-full rounded-full"
                              style={{ width: `${pct}%`, backgroundColor: "var(--color-profit, #10b981)" }}
                            />
                          </div>
                        </div>
                      );
                    })}
                  </div>

                  <div className="space-y-2 flex flex-col items-center justify-between">
                    <div className="w-full space-y-1.5">
                      <p className="text-xs font-semibold">Intraday Flow Mix</p>
                      {INTRADAY_LABELS.map((label, i) => {
                        const pct = Math.round((regime.intraday_probs[i] ?? 0) * 100);
                        return (
                          <div key={label} className="space-y-0.5 text-[11px]">
                            <div className="flex justify-between">
                              <span className="text-muted-foreground">{label}</span>
                              <span className="font-mono tabular-nums">{pct}%</span>
                            </div>
                            <div className="h-1.5 rounded-full bg-muted overflow-hidden">
                              <div
                                className="h-full rounded-full"
                                style={{ width: `${pct}%`, backgroundColor: "var(--color-paper-bright, #3b82f6)" }}
                              />
                            </div>
                          </div>
                        );
                      })}
                    </div>
                    <SuddenShiftGaugeSvg
                      probabilityPct={shockPct}
                      thresholdPct={regime.shock_threshold_pct}
                    />
                  </div>
                </div>
              </CardContent>
            </Card>

            {/* AI Helpers vs Simple Rules */}
            <Card>
              <CardHeader>
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <CardTitle className="text-base">AI Helpers vs Simple Rules</CardTitle>
                    <CardDescription>
                      Every helper stays live only when it beats simple fixed rules safely.
                    </CardDescription>
                  </div>
                  <Badge variant="success">+{modelsResp.net_edge_pct.toFixed(1)}% Net Edge</Badge>
                </div>
              </CardHeader>
              <CardContent className="space-y-3">
                {modelsResp.models.map((m) => {
                  const badge = plainHealthBadge(m.health_state);
                  const isOpen = expandedHash === m.ml_model_hash;
                  return (
                    <div key={m.ml_model_hash} className="rounded-lg border p-3 space-y-3">
                      <div className="flex flex-wrap items-start justify-between gap-2">
                        <div className="space-y-0.5">
                          <div className="flex flex-wrap items-center gap-2">
                            <span className="text-sm font-semibold">{m.display_name}</span>
                            <Badge variant={badge.tone === "profit" ? "success" : badge.tone === "warn" ? "warning" : "destructive"}>
                              {badge.label}
                            </Badge>
                          </div>
                          <p className="text-[11px] text-muted-foreground">
                            {plainHelperRole(m.model_family)} · {m.broker_segment} · Drift Score {m.psi.toFixed(2)}
                          </p>
                        </div>
                        <div className="flex items-center gap-1.5">
                          <Badge variant="outline" className="font-mono">
                            {m.edge_vs_simple_label}
                          </Badge>
                          <Button
                            variant="ghost"
                            size="icon"
                            className="h-7 w-7"
                            aria-label={isOpen ? "Collapse helper details" : "Expand helper details"}
                            onClick={() => setExpandedHash(isOpen ? null : m.ml_model_hash)}
                          >
                            {isOpen ? <ChevronUp className="h-4 w-4" /> : <ChevronDown className="h-4 w-4" />}
                          </Button>
                        </div>
                      </div>

                      {isOpen && (
                        <div className="space-y-3 border-t pt-3">
                          <div className="grid gap-3 lg:grid-cols-2">
                            <div>
                              <p className="mb-1 text-xs font-medium">Accuracy &amp; Honesty Curve</p>
                              <ModelCalibrationCurveSvg points={m.calibration_points} />
                            </div>
                            <div>
                              <p className="mb-1 text-xs font-medium">Top Decision Drivers</p>
                              <FeatureImportanceBarsSvg items={m.feature_importance} />
                            </div>
                          </div>
                          <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
                            <div className="text-[11px] text-muted-foreground">
                              Simple Rules {m.simple_rule_return_pct.toFixed(1)}% vs With AI{" "}
                              <span className="font-semibold text-foreground">{m.with_ai_return_pct.toFixed(1)}%</span>
                            </div>
                            <div className="flex flex-wrap items-center gap-1.5">
                              <Button
                                variant="outline"
                                size="sm"
                                onClick={() => {
                                  setSelectedModel(m);
                                  setOpenModal("history");
                                }}
                              >
                                <History className="h-3.5 w-3.5" /> History
                              </Button>
                              <Button
                                variant="outline"
                                size="sm"
                                onClick={() => void handleRetryHealthCheck(m.ml_model_hash)}
                              >
                                <RefreshCw className="h-3.5 w-3.5" /> Check Health
                              </Button>
                              {m.health_state !== "HEALTHY" && (
                                <Button
                                  size="sm"
                                  data-testid="card-reset-helper-btn"
                                  onClick={() => {
                                    setSelectedModel(m);
                                    setOpenModal("reset");
                                  }}
                                >
                                  Reset Paused AI Helper
                                </Button>
                              )}
                            </div>
                          </div>
                        </div>
                      )}
                    </div>
                  );
                })}
              </CardContent>
            </Card>
          </div>

          {/* Row 2: Overnight Discovery Funnel & Practice Slots */}
          <Card>
            <CardHeader>
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <CardTitle className="text-base">Overnight Discovery Funnel &amp; Practice Slots</CardTitle>
                  <CardDescription>
                    Automated idea screening with hard nightly caps and up to {autoFactory.max_shadow_slots || 10} active practice slots.
                  </CardDescription>
                </div>
                <div className="flex items-center gap-2">
                  <Badge variant="outline">
                    {activeSlotCount} / {autoFactory.max_shadow_slots || 10} Active Slots
                  </Badge>
                  {onNavigateToDiscovery && (
                    <Button variant="outline" size="sm" onClick={onNavigateToDiscovery}>
                      Open Strategy Discovery →
                    </Button>
                  )}
                </div>
              </div>
            </CardHeader>
            <CardContent className="space-y-4">
              {boundsError && (
                <Alert variant="destructive" data-testid="bounds-violation-alert">
                  <AlertTriangle className="h-4 w-4" />
                  <AlertTitle>Budget Limit Rejected</AlertTitle>
                  <AlertDescription className="text-xs">{boundsError}</AlertDescription>
                </Alert>
              )}

              <div className="grid gap-5 lg:grid-cols-2">
                <DiscoveryFunnelBars stages={funnel.stages} />

                <div className="space-y-4">
                  {/* Nightly Budget Burn Bars */}
                  <div className="space-y-2.5 rounded-lg border p-3 text-xs">
                    <p className="font-semibold">Nightly Budget Usage</p>
                    <div className="space-y-1">
                      <div className="flex justify-between">
                        <span>Trials Tonight</span>
                        <span className="font-mono tabular-nums">
                          {autoFactory.trials_used.toLocaleString("en-IN")} /{" "}
                          {autoFactory.config.max_trials_per_night.toLocaleString("en-IN")}
                        </span>
                      </div>
                      <div className="h-2 rounded-full bg-muted overflow-hidden">
                        <div
                          className="h-full rounded-full"
                          style={{ width: `${trialsPct}%`, backgroundColor: "var(--color-paper-bright, #3b82f6)" }}
                        />
                      </div>
                    </div>
                    <div className="space-y-1">
                      <div className="flex justify-between">
                        <span>Machine Hours Tonight</span>
                        <span className="font-mono tabular-nums">
                          {autoFactory.gpu_hours_used.toFixed(1)} / {autoFactory.config.max_gpu_hours.toFixed(1)} hrs
                        </span>
                      </div>
                      <div className="h-2 rounded-full bg-muted overflow-hidden">
                        <div
                          className="h-full rounded-full"
                          style={{ width: `${gpuPct}%`, backgroundColor: "var(--color-profit, #10b981)" }}
                        />
                      </div>
                    </div>
                  </div>

                  {/* Visual 1..10 Practice Slot Bar */}
                  <div className="space-y-2">
                    <p className="text-xs font-semibold">Practice Slot Capacity (Max 10)</p>
                    <div className="grid grid-cols-10 gap-1" aria-label="Practice slot occupancy">
                      {Array.from({ length: 10 }, (_, idx) => {
                        const occupied = idx < activeSlotCount;
                        return (
                          <div
                            key={idx}
                            title={`Slot ${idx + 1}: ${occupied ? "Active" : "Open"}`}
                            className="h-5 rounded-xs border text-[10px] font-mono flex items-center justify-center"
                            style={{
                              backgroundColor: occupied
                                ? "var(--color-paper-bright, #3b82f6)"
                                : "transparent",
                              color: occupied ? "#ffffff" : "var(--color-text-muted, #64748b)",
                            }}
                          >
                            {idx + 1}
                          </div>
                        );
                      })}
                    </div>
                  </div>
                </div>
              </div>

              {/* Ranked Practice Slots Table + Empty State */}
              <div className="space-y-2.5 pt-2">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <p className="text-xs font-semibold">Ranked Practice Slots</p>
                  <div className="flex flex-wrap gap-1.5">
                    {["ALL", "ACTIVE", "GRADUATED", "EVICTED_LOW_RANK"].map((code) => (
                      <Button
                        key={code}
                        size="sm"
                        variant={slotFilter === code ? "default" : "outline"}
                        className="h-6 px-2 text-[11px]"
                        onClick={() => setSlotFilter(code)}
                      >
                        {code === "ALL"
                          ? "All"
                          : code === "ACTIVE"
                            ? "Practicing"
                            : code === "GRADUATED"
                              ? "Ready"
                              : "Rotated Out"}
                      </Button>
                    ))}
                  </div>
                </div>

                {filteredSlots.length === 0 ? (
                  <div
                    className="rounded-lg border border-dashed py-6 text-center text-xs text-muted-foreground"
                    data-testid="idle-slots-empty-state"
                  >
                    No ideas are currently in this practice slot view. Resume overnight discovery to queue new candidates.
                  </div>
                ) : (
                  <Table>
                    <TableHeader>
                      <TableRow>
                        <TableHead>Slot</TableHead>
                        <TableHead>Candidate</TableHead>
                        <TableHead className="text-right">Days</TableHead>
                        <TableHead className="text-right">Trades</TableHead>
                        <TableHead className="text-right">Lift</TableHead>
                        <TableHead>Status</TableHead>
                      </TableRow>
                    </TableHeader>
                    <TableBody>
                      {filteredSlots.map((slot) => {
                        const st = plainSlotStatus(slot.status);
                        return (
                          <TableRow key={slot.slot_id}>
                            <TableCell className="font-mono text-xs">#{slot.slot_number || 1}</TableCell>
                            <TableCell className="font-medium text-xs">{slot.strategy_id}</TableCell>
                            <TableCell className="text-right font-mono text-xs tabular-nums">
                              {slot.age_trading_days}d
                            </TableCell>
                            <TableCell className="text-right font-mono text-xs tabular-nums">
                              {slot.shadow_trades}
                            </TableCell>
                            <TableCell className="text-right font-mono text-xs tabular-nums">
                              +{slot.sharpe_lift.toFixed(2)}
                            </TableCell>
                            <TableCell>
                              <Badge
                                variant={
                                  st.tone === "profit"
                                    ? "success"
                                    : st.tone === "warn"
                                      ? "warning"
                                      : "secondary"
                                }
                              >
                                {st.label}
                              </Badge>
                            </TableCell>
                          </TableRow>
                        );
                      })}
                    </TableBody>
                  </Table>
                )}
              </div>
            </CardContent>
          </Card>

          {/* Row 3: 3-Loop Self-Learning Summary + Host Local AI Callout */}
          <Card>
            <CardHeader>
              <CardTitle className="text-base">3-Loop Self-Learning Health</CardTitle>
              <CardDescription>
                Connects real fills, practice replays, and weekly calibration with zero live-risk shortcuts.
              </CardDescription>
            </CardHeader>
            <CardContent className="grid gap-3 md:grid-cols-3 text-xs">
              <div className="rounded-lg border p-3 space-y-1">
                <p className="font-semibold">Loop 1 · Fill Simulator Accuracy</p>
                <p className="font-mono text-base font-bold tabular-nums">
                  {rlStatus.loop1_error_pct.toFixed(1)}% Error
                </p>
                <p className="text-muted-foreground">
                  Last calibrated {rlStatus.loop1_last_run_ist} ({rlStatus.loop1_calibration_age_hours}h ago)
                </p>
              </div>
              <div className="rounded-lg border p-3 space-y-1">
                <p className="font-semibold">Loop 2 · Experience Replay Mix</p>
                <p className="font-mono text-base font-bold tabular-nums">
                  {rlStatus.active_replay_manifest.live_rows.toLocaleString("en-IN")} Live ·{" "}
                  {rlStatus.active_replay_manifest.paper_rows.toLocaleString("en-IN")} Practice
                </p>
                <p className="text-muted-foreground">
                  {rlStatus.active_replay_manifest.counterfactual_rows.toLocaleString("en-IN")} What-If ·{" "}
                  {rlStatus.active_replay_manifest.skipped_rows.toLocaleString("en-IN")} Skipped
                </p>
              </div>
              <div className="rounded-lg border p-3 space-y-1">
                <p className="font-semibold">Loop 3 · Paper Probation Gate</p>
                <p className="font-mono text-base font-bold tabular-nums">
                  {rlStatus.paper_probation_trading_days} / {rlStatus.required_probation_days} Days
                </p>
                <p className="text-muted-foreground">
                  Backtest→Paper {rlStatus.backtest_to_paper_gap_r.toFixed(2)}R · Paper→Live{" "}
                  {rlStatus.paper_to_live_gap_r.toFixed(2)}R
                </p>
              </div>
            </CardContent>
          </Card>

          <ActiveLocalAiCallout
            preset={localAi.preset}
            model={localAi.model}
            reachable={localAi.reachable}
            baseUrl={localAi.baseUrl}
            ramGb={compute.total_ram_gb}
            onConfigure={onNavigateToMachine}
          />
        </div>
      )}

      {/* TAB 2: MARKET STRUCTURE (Paper 09.5) */}
      {activeTab === "structure" && (
        <MarketStructureTab regime={regime} affinity={affinity} allocations={allocations} />
      )}

      {/* TAB 3: TRAINING & SAFETY GATE (Paper 09.6) */}
      {activeTab === "training" && (
        <TrainingRlGateTab
          modelsResp={modelsResp}
          rlStatus={rlStatus}
          opeResp={opeResp}
          directivesResp={directivesResp}
          rollbackBusy={rollbackBusy}
          onInstantRollback={(id) => void handleInstantRlRollback(id)}
          onRefreshOpeFilter={(algo, passed) => void handleFilterOpe(algo, passed)}
        />
      )}

      {/* TAB 4: BUDGETS & FALLBACKS (Paper 09.2 + 09.7) */}
      {activeTab === "budgets" && (
        <DiscoveryBudgetsFallbacksTab
          regime={regime}
          models={modelsResp.models}
          autoFactory={autoFactory}
          compute={compute}
          localAiPreset={localAi.preset}
          localAiModel={localAi.model}
          localAiReachable={localAi.reachable}
          localAiBaseUrl={localAi.baseUrl}
          toggleBusy={toggleBusy}
          budgetBusy={budgetBusy}
          budgetError={boundsError}
          onToggleDiscovery={(en) => void handleToggleDiscovery(en)}
          onSaveBudgets={(patch) => void handleSaveBudgets(patch)}
          onInspectShiftLog={() => setOpenModal("shift_log")}
          onOpenResetModal={(m) => {
            setSelectedModel(m);
            setResetError(null);
            setOpenModal("reset");
          }}
          onRetryHealthCheck={(hash) => void handleRetryHealthCheck(hash)}
          onConfigureLocalAi={onNavigateToMachine}
        />
      )}

      {/* Modals & Drawers (Paper 09.4) */}
      <ResetPausedHelperModal
        model={selectedModel}
        open={openModal === "reset"}
        busy={resetBusy}
        error={resetError}
        onClose={() => setOpenModal(null)}
        onConfirm={(code, reason) => void handleConfirmResetHelper(code, reason)}
      />
      <EditNightlyBudgetModal
        open={openModal === "budget"}
        config={autoFactory.config}
        busy={budgetBusy}
        error={boundsError}
        onClose={() => setOpenModal(null)}
        onSave={(patch) => void handleSaveBudgets(patch)}
      />
      <TrainingHistoryDrawer
        model={selectedModel}
        open={openModal === "history"}
        busy={rollbackBusy}
        onClose={() => setOpenModal(null)}
        onRollback={(hash, ver) => void handleRollbackModelVersion(hash, ver)}
      />
      <ShiftLogDrawer
        open={openModal === "shift_log"}
        events={regime.recent_transitions}
        onClose={() => setOpenModal(null)}
      />
    </div>
  );
}
