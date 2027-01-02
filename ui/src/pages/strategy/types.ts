export interface FunnelStageItem {
  label: string;
  count: number;
  dropped: number;
  drop_reason: string;
}

export interface DiscoveryScatterPoint {
  strategy_id: string | null;
  label: string;
  broker: string;
  return_bps: number;
  max_dd_bps: number;
  status: string;
}

export interface DiscoveryCoverageCell {
  segment_label: string;
  family_label: string;
  status: "WINNER_FOUND" | "EXPLORING" | "EXHAUSTED_DEAD" | "RETIRED_ONLY" | "UNEXPLORED" | string;
  trials: number;
  summary: string;
}

export interface StrategyRuleStep {
  kind: "ENTRY" | "RISK_GUARD" | "EXIT" | string;
  title: string;
  detail: string;
}

export interface StrategyFeeRealism {
  gross_profit_paise: number;
  brokerage_paise: number;
  stt_paise: number;
  exchange_stamp_gst_paise: number;
  slippage_paise: number;
  net_profit_paise: number;
  tax_note: string;
}

export interface UnseenMonthBar {
  month: string;
  return_bps: number;
}

export interface ValidationStageScore {
  stage: number;
  name: string;
  observed: string;
  threshold: string;
  passed: boolean;
}

export interface ParameterBound {
  name: string;
  current_value: string;
  min_bound: string;
  max_bound: string;
  note: string;
}

export interface DiscoveryCapitalSpec {
  broker: string;
  min_lot_margin_paise: number;
  min_cash_component_paise: number;
  recommended_drawdown_buffer_paise: number;
  min_required_broker_capital_paise: number;
  scaling_step_margin_paise: number;
}

export interface WinnerAttribution {
  realized_net_pnl_paise: number;
  unrealized_pnl_paise: number;
  base_pnl_paise: number;
  adjustment_pnl_paise: number;
}

export interface DiscoveryWinnerCard {
  strategy_id: string;
  title: string;
  broker: string;
  broker_label: string;
  segment: string;
  product_rule: string;
  payoff_template: string;
  fingerprint_12: string;
  after_cost_sharpe_bps: number;
  win_rate_bps: number;
  max_dd_bps: number;
  oos_trades: number;
  sparkline_bps: number[];
  rule_flow_steps: StrategyRuleStep[];
  fee_realism: StrategyFeeRealism;
  unseen_months: UnseenMonthBar[];
  six_stage_scorecard: ValidationStageScore[];
  capital_spec: DiscoveryCapitalSpec;
  live_broker_cash_paise: number | null;
  cash_shortfall_paise: number;
  attribution: WinnerAttribution | null;
  gauntlet_verdict: string;
  in_paper_shadow: boolean;
  parameter_bounds: ParameterBound[];
}

export interface SixPillarRow {
  pillar: number;
  name: string;
  plain_description: string;
  observed_label: string;
  threshold_label: string;
  passed: boolean;
}

export interface StressTierSummary {
  multiplier_label: string;
  rtt_ms: number;
  sharpe_bps: number;
  net_pnl_paise: number;
  max_dd_bps: number;
  fill_ratio_bps: number;
}

export interface SixPillarMatrix {
  reference_strategy_title: string;
  all_passed: boolean;
  bootstrap_resamples: number;
  pillars: SixPillarRow[];
  stress_tiers: StressTierSummary[];
  stress_passed: boolean;
}

export interface RejectionBucket {
  label: string;
  count: number;
  share_bps: number;
  explanation: string;
}

export interface DiscoveryEdgeCases {
  rejection_buckets: RejectionBucket[];
  overfit_alert_title: string;
  overfit_alert_detail: string;
  strictness_pct: number;
  total_cash_shortfall_paise: number;
  shortfall_broker: string | null;
  calibration_drift_pending: boolean;
  calibration_version: string | null;
  calibration_summary: string | null;
}

export interface DiscoverySystemStates {
  market_data_ready: boolean;
  sync_progress_pct: number;
  wizard_step: number;
  has_resumable_checkpoint: boolean;
  resumable_campaign_id: string | null;
  last_checkpoint_batch: number;
  checkpoint_total_batches: number;
  checkpoint_message: string;
}

export interface ShadowSlotRecord {
  slot_id: string;
  strategy_id: string;
  status: string;
  age_trading_days: number;
  shadow_trades: number;
  shadow_priority_score: number;
  shadow_max_dd_bps: number;
  backtest_max_dd_bps: number;
  slot_number?: number;
  sharpe_lift?: number;
  slippage_drift_pct?: number;
}

export interface DiscoveryOverviewResponse {
  total_tested: number;
  passed_all_6: number;
  failed_count: number;
  avg_after_cost_sharpe_bps: number;
  active_shadow_slots: number;
  max_shadow_slots: number;
  worker_status: string;
  last_run_at: string;
  duplicate_checks_skipped: number;
  compute_hours_saved: number;
  global_unique_trials_n: number;
  funnel: FunnelStageItem[];
  scatter_points: DiscoveryScatterPoint[];
  coverage_cells: DiscoveryCoverageCell[];
  winners: DiscoveryWinnerCard[];
  six_pillar_matrix: SixPillarMatrix;
  edge_cases: DiscoveryEdgeCases;
  system_states: DiscoverySystemStates;
  shadow_slots: ShadowSlotRecord[];
}

export interface DiscoveryCampaignAck {
  campaign_id: string;
  segment: string;
  payoff_template: string;
  status: string;
  micro_batch_size: number;
  max_micro_batches: number;
  max_trials_budget?: number | null;
  stop_time_cutoff_ist?: string | null;
  checkpoint_batch?: number;
  queued_at: string;
}

export interface CreateDiscoveryCampaignRequest {
  segment: string;
  payoff_template: string;
  seed?: number;
  max_micro_batches?: number;
  enable_ollama_copilot?: boolean;
  max_trials_budget?: number;
  stop_time_cutoff_ist?: string;
}

export interface SendToPaperResponse {
  strategy_id: string;
  slot_id: string;
  slot_number: number;
  broker: string;
  deployment_mode: string;
  status: string;
  queued_at: string;
}

export interface StrategyIrDetailResponse {
  strategy_id: string;
  canonical_ast_hex: string;
  ir_version: number;
  origin: string;
  payoff_template: string;
  ast_node_count: number;
  ir_json: Record<string, unknown>;
}

export interface StrategyGauntletResponse {
  report_id: string;
  strategy_id: string;
  cumulative_unique_trials_n: number;
  oos_trade_count: number;
  cpcv_median_sharpe: number;
  cpcv_positive_paths: number;
  wfo_efficiency: number;
  dsr: number;
  pbo: number;
  plateau_retention: number;
  stress_2x_sharpe: number;
  real_only_sharpe: number;
  synth_shock_max_dd: number;
  holdout_sharpe: number | null;
  verdict: string;
  fail_reason: string | null;
  capital_spec: DiscoveryCapitalSpec | null;
}

export interface BrokerCalibrationRow {
  broker: string;
  segment?: string;
  simulated_slippage_bps_x10: number;
  realized_live_slippage_bps_x10: number;
  drift_bps_x10: number;
  live_fill_count: number;
  status?: string;
}

export interface CalibrationReviewResponse {
  active_version: number;
  pending_version: number | null;
  status: string;
  schedule_label: string;
  sessions_compared: number;
  live_fill_count: number;
  simulated_slippage_bps_x10: number;
  realized_live_slippage_bps_x10: number;
  drift_bps_x10: number;
  drift_warning_active: boolean;
  drift_pct: number;
  ks_statistic: number;
  ks_pvalue: number;
  before_blake3_hex: string;
  after_blake3_hex: string;
  proposed_summary: string;
  approved_by: string | null;
  approved_at: string | null;
  brokers: BrokerCalibrationRow[];
}

export interface Top20QueueRow {
  rank: number;
  broker: string;
  segment: string;
  symbol: string;
  strategy_label?: string;
  conviction_bps: number;
  est_margin_paise: number;
  status: string;
  reason?: string;
  product_rule?: string;
}

export interface Top20QueueResponse {
  rows: Top20QueueRow[];
  conviction_floor_bps?: number;
  above_floor_count?: number;
  universe_total?: number;
  correlation_cap_bps?: number;
  product_rule?: string;
}

export interface RegistryCounterItem {
  universe_key: string;
  dataset_family: string;
  cumulative_unique_trials_n: number;
  holdout_touches_count: number;
  updated_at: string;
}

export interface RegistryTrialDetail {
  trial_id: string;
  fingerprint_hex: string;
  canonical_ast_hex: string;
  universe_key: string;
  dataset_family: string;
  verdict: string;
  fail_reason: string | null;
  oos_sharpe: number | null;
  dsr_score: number | null;
  max_dd_bps: number | null;
  trade_count: number | null;
  is_stale: boolean;
}
