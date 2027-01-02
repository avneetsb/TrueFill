import type { components as ApiComponents, paths as ApiPaths } from "@/api/schema";
import type { components as MlComponents } from "@/generated/ml-service";
import type { components as StudioComponents } from "@/generated/factory-control";
import { encodeBlobKeyPath } from "@/lib/encoding";
import type {
  AllMlModelsResp,
  AutoFactoryConfig,
  AutoFactoryFunnelResp,
  AutoFactoryStatusResp,
  AutoFactoryToggleResp,
  ClearFallbackAck,
  ComputeStatusResp,
  CurrentRegimeResp,
  MlDriftResp,
  MlHealthCheckResp,
  MlModelScorecard,
  ModelRollbackResp,
  RegimeAffinityMatrixResp,
  RegimeAllocationsResp,
  RlClosedLoopStatusResp,
  RlFeedbackDirectivesResp,
  RlOpeEvaluationsResp,
  RlRollbackResp,
  ShadowSlotItem,
} from "@/views/ai_mood/types";

export type { ApiPaths };

export type ErrorBody = ApiComponents["schemas"]["ErrorBody"];
export type DependencyStatus = ApiComponents["schemas"]["DependencyStatus"];
export type HealthStatus = ApiComponents["schemas"]["HealthStatus"];
export type ServiceNames = ApiComponents["schemas"]["ServiceNamesDto"];
export type PlatformMeta = ApiComponents["schemas"]["PlatformMetaDto"];
export type ItemDto = ApiComponents["schemas"]["ItemDto"];
export type ItemPageDto = ApiComponents["schemas"]["ItemPageDto"];
export type CreateItemRequest = ApiComponents["schemas"]["CreateItemRequest"];
export interface AuthMeResponse {
  authenticated: boolean;
  operator_id?: string;
  subject: string;
  username?: string;
  method: string;
  session_id?: string | null;
  is_locked?: boolean;
  idle_lock_minutes?: number;
  max_session_hours?: number;
  totp_enabled?: boolean;
  needs_totp_repair?: boolean;
  recovery_codes_remaining?: number;
  passkeys_count?: number;
  active_sessions_count?: number;
  failed_logins_7d?: number;
  lockouts_7d?: number;
  vault_sealed?: boolean;
  csrf_token?: string;
}

export type AuthStatus = AuthMeResponse;

export interface BootstrapStateDto {
  setup_required: boolean;
  vault_sealed: boolean;
  webauthn_rp_id: string;
  idle_lock_minutes: number;
  max_session_hours: number;
  is_production: boolean;
}

export interface SetupInitDto {
  setup_token: string;
  totp_base32: string;
  totp_otpauth_uri: string;
}

export interface OwnerSetupResultDto {
  operator_id: string;
  username: string;
  totp_base32: string;
  totp_otpauth_uri: string;
  recovery_codes: string[];
  csrf_token: string;
}

export interface ActiveSessionDto {
  session_id: string;
  family_id?: string;
  device_label: string;
  user_agent_short?: string;
  ip_addr: string;
  auth_method?: string;
  is_locked: boolean;
  is_current: boolean;
  created_at?: string;
  last_seen_at: string;
  expires_at?: string;
}

export interface PasskeyItemDto {
  credential_id_b64: string;
  label: string;
  sign_count?: number;
  created_at?: string;
  last_used_at?: string | null;
}

export interface PasskeyChallengeDto {
  challenge_id: string;
  challenge_b64: string;
  rp_id: string;
  timeout_ms: number;
  allow_credentials?: string[];
  exclude_credentials?: string[];
}

export interface ScopedApiKeyDto {
  key_id: string;
  label: string;
  key_prefix: string;
  scopes: string[];
  expires_at?: string | null;
  revoked_at?: string | null;
  last_used_at?: string | null;
  created_at?: string;
}

export interface CreatedApiKeyDto {
  key_id: string;
  label: string;
  key_prefix: string;
  scopes: string[];
  plaintext_token: string;
}

export interface SecurityEventItemDto {
  event_type: string;
  category?: string;
  operator_id?: string | null;
  ip_addr: string;
  detail_redacted: string;
  created_at: string;
}

export interface SecurityEventCountsDto {
  all: number;
  sign_ins: number;
  step_up: number;
  failed_lockouts: number;
  api_keys: number;
}

export interface SecurityEventsListDto {
  events: SecurityEventItemDto[];
  counts: SecurityEventCountsDto;
}

export interface TotpRotateStartDto {
  rotation_token: string;
  totp_base32: string;
  totp_otpauth_uri: string;
}

export interface UiPreferencesDto {
  default_mode: string;
  ws_conflation_ms: number;
  p0_audio_siren_enabled: boolean;
  colorblind_palette: boolean;
  pinned_underlyings: string[];
}
export type AuditEntryDto = ApiComponents["schemas"]["AuditEntryDto"];
export type TrashRecordDto = ApiComponents["schemas"]["TrashRecordDto"];
export type RestoreTrashResponse = ApiComponents["schemas"]["RestoreTrashResponse"];
export type JobDto = ApiComponents["schemas"]["JobDto"];
export type JobRunDto = ApiComponents["schemas"]["JobRunDto"];
export type CreateJobRequest = ApiComponents["schemas"]["CreateJobRequest"];
export type JobCancelResponse = ApiComponents["schemas"]["JobCancelResponse"];
export type BlobListDto = ApiComponents["schemas"]["BlobListDto"];
export type BlobObjectDto = ApiComponents["schemas"]["BlobObjectDto"];
export type PutBlobRequest = ApiComponents["schemas"]["PutBlobRequest"];

// Phase 1 TrueFill domain schemas
export type CircularImpactReportDto = ApiComponents["schemas"]["CircularImpactReportDto"];
export type ScreenerFactorsDto = ApiComponents["schemas"]["ScreenerFactorsDto"];
export interface FourPillarScoreDto {
  liquidity_bps: number;
  volatility_bps: number;
  tight_spreads_bps: number;
  clean_trend_bps: number;
}
export interface ScreenerWeightsDto {
  liquidity_bps: number;
  volatility_bps: number;
  tight_spreads_bps: number;
  clean_trend_bps: number;
  applies_at_label: string;
  seven_factor_sum_bps: number;
}
export interface ScreenerBrokerCardDto {
  broker_key: string;
  display_name: string;
  top_picks_count: number;
  top20_queue_label: string;
  active_trade_symbol: string;
  available_cash_paise: number;
  can_fund: boolean;
  daily_data_bytes: number;
  updated_ago_secs: number;
  description: string;
}
export interface ScreenerFunnelDto {
  market_universe_count: number;
  active_top20_cap: number;
  active_tier_a_count: number;
  watchlist_backup_count: number;
  excluded_count: number;
}
export interface ScreenerStorageBudgetDto {
  live_annual_mb: number;
  five_yr_bootstrap_mb: number;
  ssd_cap_mb: number;
  current_five_yr_used_mb: number;
  projected_annual_mb: number;
  trim_guard_active: boolean;
  raw_buffer_days: number;
  losing_trials_ttl_days: number;
  outer_wing_aged_days: number;
  tier_b_aged_days: number;
}
export interface ScreenerQueuedSwapDto {
  swap_id: string;
  broker_segment: string;
  out_canonical_id: string;
  out_symbol_short: string;
  out_score_bps: number;
  in_canonical_id: string;
  in_symbol_short: string;
  in_score_bps: number;
  score_gain_bps: number;
  daily_bytes_delta: number;
  out_has_open_position: boolean;
  out_reason: string;
  in_reason: string;
  decision_status: string;
}
export interface ScreenerReviewGuardDto {
  guard_id: string;
  guard_name: string;
  status_label: string;
  severity: string;
  protection_summary: string;
  last_checked_ist: string;
}
export interface ScreenerMemberDto {
  canonical_id: string;
  instrument_key: number;
  symbol_short?: string;
  subtitle?: string;
  rank?: number;
  broker_segment: string;
  tier: string;
  composite_score_bps: number;
  pin_reason: string;
  system_protected: boolean;
  pending_demotion?: boolean;
  pending_approval_lock?: boolean;
  manual_excluded?: boolean;
  dwell_days: number;
  turnover_20d_paise?: number;
  median_spread_bps?: number;
  spread_vs_market_pct_bps?: number;
  slippage_savings_paise?: number;
  win_rate_bps?: number;
  est_daily_bytes?: number;
  est_five_yr_bytes?: number;
  lot_margin_paise?: number;
  broker_free_cash_paise?: number;
  can_fund?: boolean;
  open_position_summary?: string | null;
  slot_status_label?: string;
  plain_explainer?: string;
  monthly_win_history?: number[];
  backup_age_days?: number;
  backup_compacted_180d?: boolean;
  four_pillar_bps?: FourPillarScoreDto;
}
export interface ScreenerUniverseDto {
  run_id: string;
  universe_hash: string;
  updated_at: string;
  universe_status?: string;
  next_review_ist?: string;
  next_review_countdown?: string;
  tier_a_used: number;
  tier_a_cap: number;
  tier_b_used: number;
  tier_b_cap: number;
  tier_c_used: number;
  tier_c_cap: number;
  pinned_saturation_warn: boolean;
  broker_cards?: ScreenerBrokerCardDto[];
  funnel?: ScreenerFunnelDto;
  storage_budget?: ScreenerStorageBudgetDto;
  weights?: ScreenerWeightsDto;
  queued_swaps?: ScreenerQueuedSwapDto[];
  review_guards?: ScreenerReviewGuardDto[];
  members: ScreenerMemberDto[];
}
export interface ScreenerScoreRowDto {
  canonical_id: string;
  symbol_short?: string;
  instrument_key: number;
  composite_score_bps: number;
  tie_break_hash: number;
  factors: ScreenerFactorsDto;
  four_pillar_bps?: FourPillarScoreDto;
  disqualifier_reason: string | null;
}
export interface ScreenerScoresDto {
  run_id: string;
  scores: ScreenerScoreRowDto[];
}
export interface ScreenerRunHistoryItemDto {
  run_id: string;
  run_kind: string;
  as_of_date: string;
  universe_hash: string;
  evaluated_symbols: number;
  disqualified_count: number;
  tier_a_used: number;
  tier_b_used: number;
  tier_c_used: number;
  est_daily_bytes: number;
  status: string;
  created_at: string;
}
export interface TriggerScreenerRunRequest {
  run_kind?: string;
  target_tier_b_cap?: number;
}
export interface ScreenerRunAckDto {
  run_id: string;
  run_kind?: string;
  universe_hash: string;
  evaluated_symbols: number;
  tier_a_used: number;
  tier_b_used: number;
  tier_c_used: number;
  demoted_from_tier_b?: string[];
}
export interface ScreenerPinAckDto {
  canonical_id: string;
  instrument_key: number;
  pin_reason: string;
  pending_demotion?: boolean;
  universe_hash: string;
}
export interface ScreenerExcludeAckDto {
  canonical_id: string;
  instrument_key: number;
  manual_excluded: boolean;
  pending_demotion: boolean;
  universe_hash: string;
}
export interface SymbolDiskFootprintDto {
  canonical_id: string;
  symbol_short: string;
  broker_segment: string;
  tier: string;
  est_daily_bytes: number;
  est_five_yr_bytes: number;
  pin_reason: string;
  system_protected: boolean;
  open_position_summary?: string | null;
}
export interface ScreenerTierBudgetsDto {
  tier_a_used: number;
  tier_a_cap: number;
  tier_b_used: number;
  tier_b_cap: number;
  tier_c_used: number;
  tier_c_cap: number;
  storage_budget: ScreenerStorageBudgetDto;
  per_symbol_disk: SymbolDiskFootprintDto[];
}
export interface ScreenerExcludedItemDto {
  symbol: string;
  canonical_id?: string | null;
  category: string;
  reason_code: string;
  segment: string;
  block_severity: string;
  effective_at_ist: string;
  plain_english_reason: string;
  operator_removable: boolean;
}
export interface ScreenerExcludedRespDto {
  total: number;
  hard_blocks: number;
  temp_bans: number;
  manual_excludes: number;
  shortable_eq_callout: string;
  items: ScreenerExcludedItemDto[];
}
export interface SebiThresholdEraDto {
  era_label: string;
  mqsos_paise: number;
  mwpl_paise: number;
  addv_paise: number;
  psf_review_day: number;
}
export interface LotTransitionRowDto {
  label: string;
  exchange: string;
  era_1: string;
  era_2: string;
  era_3: string;
  expiry_cadence: string;
  rule_count: number;
}
export interface FoMembershipEventDto {
  symbol: string;
  isin: string;
  exchange: string;
  circular_ref: string;
  exit_reason?: string | null;
}
export interface ScreenerFnoHistoryRespDto {
  pre_aug_2024: SebiThresholdEraDto;
  post_aug_2024: SebiThresholdEraDto;
  lot_transitions: LotTransitionRowDto[];
  membership_events: FoMembershipEventDto[];
  multi_lot_callout: string;
}
export interface UpdateWeightsRequest {
  liquidity_bps: number;
  volatility_bps: number;
  tight_spreads_bps: number;
  clean_trend_bps: number;
}
export interface ScreenerWeightsAckDto {
  weights: ScreenerWeightsDto;
  affected_swaps: ScreenerQueuedSwapDto[];
  universe_hash: string;
}
export type CoverageDayCellDto = ApiComponents["schemas"]["CoverageDayCellDto"];
export interface SymbolCalendarCellDto {
  trade_date: string;
  coverage_bps: number;
  dominant_source: string;
  total_quotes: number;
  gap_secs: number;
  status_label: string;
}
export interface SymbolCalendarRowDto {
  symbol: string;
  instrument_key: number;
  exchange: string;
  broker_name: string;
  tier: string;
  cells: SymbolCalendarCellDto[];
}
export interface BrokerProvenanceMixDto {
  broker_name: string;
  segment: string;
  live_real_bps: number;
  hist_real_bps: number;
  backfill_synth_bps: number;
  full_synth_bps: number;
  missing_bps: number;
}
export interface SymbolStorageAuditDto {
  symbol: string;
  instrument_key: number;
  broker_name: string;
  tier: string;
  bytes_on_disk: number;
  share_bps: number;
  rows_captured: number;
  last_verified_ist: string;
}
export type CoverageSummaryDto = ApiComponents["schemas"]["CoverageSummaryDto"] & {
  scan_state?: string;
  checked_pct_bps?: number;
  open_p0_gaps?: number;
  total_gap_duration_secs?: number;
  last_checked_ist?: string;
  last_scan_files?: number;
  last_scan_corrupt_files?: number;
  symbol_calendar_matrix?: SymbolCalendarRowDto[];
  provenance_by_broker?: BrokerProvenanceMixDto[];
  symbol_storage_audit?: SymbolStorageAuditDto[];
};
export type SymbolCoverageDto = ApiComponents["schemas"]["SymbolCoverageDto"];
export type AnalyticsGapDto = ApiComponents["schemas"]["AnalyticsGapDto"] & {
  symbol?: string;
  exchange?: string;
  broker_name?: string;
  gap_kind?: string;
  severity?: string;
  duration_secs?: number;
  window_ist?: string;
  plain_english_cause?: string;
  impact_summary?: string;
  backfill_strategy?: string;
  est_quotes_to_fetch?: number;
  est_bytes?: number;
  est_duration_secs?: number;
  progress_pct?: number;
};
export type GapBackfillAckDto = ApiComponents["schemas"]["GapBackfillAckDto"] & {
  step_label?: string;
  broker_name?: string;
};
export interface BackfillAllAckDto {
  queued_count: number;
  skipped_count: number;
  gap_ids: string[];
  batch_job_id: string;
}
export interface ScanAckDto {
  scan_id: string;
  files_scanned: number;
  bytes_scanned: number;
  skipped_unchanged: number;
  corrupt_files: number;
  scan_state: string;
  evaluated_at: string;
}
export interface StrikeCellDto {
  offset: number;
  label: string;
  ce_status: string;
  pe_status: string;
  svi_residual_bps: number;
}
export type OptionChainHealthDto = ApiComponents["schemas"]["OptionChainHealthDto"] & {
  quoted_both_sides_bps?: number;
  iv_valid_bps?: number;
  greeks_valid_bps?: number;
  svi_p95_residual_bps?: number;
  svi_max_residual_bps?: number;
  health_status?: string;
  wing_gap_detail?: string | null;
  linked_gap_id?: string | null;
  strikes?: StrikeCellDto[];
};
export interface GateCheckItemDto {
  check_key: string;
  label: string;
  passed: boolean;
  required_display: string;
  actual_display: string;
  blocking: boolean;
}
export interface AnomalyAlertDto {
  alert_id: string;
  severity: string;
  kind: string;
  title: string;
  summary: string;
  action_label?: string | null;
}
export type ReadinessStageDto = ApiComponents["schemas"]["ReadinessStageDto"] & {
  plain_english_meaning?: string;
  remediation_action?: string | null;
  checks?: GateCheckItemDto[];
};
export type ReadinessGatesResponseDto = ApiComponents["schemas"]["ReadinessGatesResponseDto"] & {
  evaluated_at?: string;
  cache_ttl_secs?: number;
  anomaly_alerts?: AnomalyAlertDto[];
};
export interface IntegrityRestoreAckDto {
  restored: boolean;
  verified_files: number;
  message: string;
  readiness: ReadinessGatesResponseDto;
}
export type FeedQualityDto = ApiComponents["schemas"]["FeedQualityDto"] & {
  rtt_ms?: number;
  max_clock_skew_ms?: number;
  cross_broker_diff_bps?: number;
  nan_inf_count?: number;
  stale_episodes_gt3s?: number;
};
export type StorageHealthDto = ApiComponents["schemas"]["StorageHealthDto"] & {
  bootstrap_5yr_bytes?: number;
  analytics_pg_bytes?: number;
  analytics_pg_cap_bytes?: number;
  analytics_pg_util_bps?: number;
  analytics_pg_budget_warn?: boolean;
  c23_pg_bytes?: number;
  c23_pg_cap_bytes?: number;
  c23_pg_util_bps?: number;
  c23_pg_budget_warn?: boolean;
  runway_256gb_years?: number;
  runway_512gb_years?: number;
  within_budget?: boolean;
};
export type AnalyticsExportReportDto = ApiComponents["schemas"]["AnalyticsExportReportDto"] & {
  window_label?: string;
  row_count?: number;
  report_blake3_hex?: string;
};
export interface ExportAnalyticsReportOptions {
  format: "json" | "csv";
  window_label?: string;
  include_readiness?: boolean;
  include_gaps?: boolean;
  include_coverage?: boolean;
}
export type WsLaneHealthRowDto = ApiComponents["schemas"]["WsLaneHealthRowDto"] & {
  assigned_symbols?: number;
  max_symbols_per_socket?: number;
  fyers_plan_tier?: string;
  p99_ms?: number;
  ticks_per_sec?: number;
  daily_mb?: number;
  rate_cap_summary?: string;
};
export interface SegmentYearCoverageDto {
  segment_label: string;
  year_bps: number[];
  size_display: string;
  storage_mode: string;
}
export interface RuleEpochReadinessDto {
  epoch_id: string;
  effective_date_ist: string;
  summary: string;
  verified: boolean;
}
export interface CasAndSynthesisAuditDto {
  black76_synthesis_ready: boolean;
  cold_synth_share_bps: number;
  estimated_ssd_saved_gb: number;
  cas_entries_blocked_or_zero: number;
  cas_modifies_crossing: number;
  cas_holds_crossing: number;
  cas_audit_clean: boolean;
}
export interface RulesReadinessMatrixDto {
  rules_snapshot_hash: string;
  years: number[];
  live_l5_coverage_bps: number;
  cold_1m_coverage_bps: number;
  rules_corpus_bps: number;
  rules_corpus_bytes: number;
  segments: SegmentYearCoverageDto[];
  epochs: RuleEpochReadinessDto[];
  cas_and_synthesis: CasAndSynthesisAuditDto;
}
export interface AnalyticsWsEvent {
  event_type: string;
  emitted_at: string;
  payload: Record<string, unknown>;
}
export interface AnalyticsGapsFilter {
  status?: string;
  severity?: string;
  gap_kind?: string;
  symbol?: string;
  from?: string;
  to?: string;
}
export type WsLaneShardSummaryDto = ApiComponents["schemas"]["WsLaneShardSummaryDto"];
export type WsLanesStatusDto = ApiComponents["schemas"]["WsLanesStatusDto"];
export type RebalanceWsLanesAckDto = ApiComponents["schemas"]["RebalanceWsLanesAckDto"];
export type StorageTierBucketDto = ApiComponents["schemas"]["StorageTierBucketDto"];
export type StorageTieringBreakdownDto = ApiComponents["schemas"]["StorageTieringBreakdownDto"];
export type BrokerHealthDto = ApiComponents["schemas"]["BrokerHealthDto"];
export type ReconciliationDiffDto = ApiComponents["schemas"]["ReconciliationDiffDto"];
export type ManualAuthAckDto = ApiComponents["schemas"]["ManualAuthAckDto"];
export type ChainDepthLevelDto = ApiComponents["schemas"]["ChainDepthLevelDto"];
export type OptionLegDto = ApiComponents["schemas"]["OptionLegDto"];
export type OptionChainRowDto = ApiComponents["schemas"]["OptionChainRowDto"];
export type OptionChainResponseDto = ApiComponents["schemas"]["OptionChainResponseDto"];

// Enriched Option Chain & Lakehouse Quality DTOs (matching api-gateway option_chain.rs)
export interface OptionChainKpisDto {
  spot_1e4: number;
  prev_close_1e4: number;
  spot_change_1e4: number;
  spot_change_bps: number;
  atm_iv_bps: number;
  atm_iv_delta_bps: number;
  iv_rank_pct: number;
  pcr_oi_bps: number;
  pcr_label: string;
  total_call_oi: number;
  total_put_oi: number;
  max_pain_1e4: number;
  expected_move_1e4: number;
  expected_low_1e4: number;
  expected_high_1e4: number;
  pin_risk_score_bps: number;
  pin_risk_label: string;
}

export interface SmilePointDto {
  strike_1e4: number;
  log_moneyness_bps: number;
  market_iv_bps: number;
  svi_iv_bps: number;
  call_gex_paise: number;
  put_gex_paise: number;
  net_gex_paise: number;
}

export interface SviSummaryDto {
  calibrated: boolean;
  arbitrage_free: boolean;
  status_label: string;
  param_a: number;
  param_b: number;
  param_rho: number;
  param_m: number;
  param_sigma: number;
  skew_25d_bps: number;
  points: SmilePointDto[];
}

export interface DealerGexSummaryDto {
  total_net_gex_paise: number;
  call_wall_strike_1e4?: number | null;
  put_wall_strike_1e4?: number | null;
  zero_gamma_flip_1e4?: number | null;
  long_gamma_pct: number;
  hedging_pressure_label: string;
}

export interface OptionChainRuleMetaDto {
  as_of_date: string;
  broker_id: number;
  broker_name: string;
  lot_size: number;
  tick_size_1e4: number;
  strike_step_1e4: number;
  freeze_qty: number;
  expiry_weekday: number;
  expiry_weekday_label: string;
  is_weekly_enabled: boolean;
  is_expiry_day: boolean;
  source_ref: string;
  product_type: string;
  session_phase: string;
  is_holiday: boolean;
  holiday_label?: string | null;
  cas_lockout_window: string;
  auto_flatten_ist: string;
  mcx_close_ist?: string | null;
  mcx_us_dst_active: boolean;
  stt_opt_sell_bps: number;
  stt_fut_sell_bps: number;
  fee_regime_label: string;
  expiry_elm_active: boolean;
  expiry_elm_bps: number;
  calendar_spread_benefit_paise: number;
  base_span_margin_paise: number;
  expiry_elm_addon_paise: number;
  required_short_margin_paise: number;
  live_broker_margin_paise: number;
  enforced_margin_paise: number;
  margin_source_label: string;
}

export interface ThetaDecayPointDto {
  dte_days: number;
  date_label: string;
  theta_per_day_paise: number;
  remaining_time_value_paise: number;
}

export interface PayoffPointDto {
  spot_1e4: number;
  expiry_pnl_paise: number;
  t0_pnl_paise: number;
}

export interface EmbeddedPayoffDto {
  strategy_label: string;
  max_profit_paise?: number | null;
  max_loss_paise?: number | null;
  max_profit_unlimited: boolean;
  max_loss_unlimited: boolean;
  breakevens_1e4: number[];
  pop_bps: number;
  points: PayoffPointDto[];
}

export interface McxContractStatusDto {
  symbol: string;
  display_name: string;
  category: string;
  lot_size: number;
  status: string;
  reason: string;
  session_hours_ist: string;
  tender_ramp_label?: string | null;
  ctt_opt_sell_bps: number;
  exchange_fee_per_lakh_paise: number;
}

export interface UpcomingHolidayDto {
  date: string;
  exchange: string;
  session_type: string;
  label: string;
}

export interface RuleHistoryEntryDto {
  effective_date: string;
  lot_size: number;
  expiry_weekday_label: string;
  fee_regime_label: string;
  note: string;
}

export interface ChainDataCompletenessDto {
  captured_pct_bps: number;
  live_real_rows: number;
  hist_real_rows: number;
  backfill_synth_rows: number;
  crossed_book_rows: number;
  illiquid_legs: number;
  open_gap_count: number;
  snapshot_hash: string;
  storage_live_annual_gb_x10: number;
  storage_bootstrap_5yr_gb_x10: number;
  storage_cap_gb: number;
}

export interface ChainCatalogItemDto {
  exchange: string;
  underlying: string;
  display_name: string;
  asset_class: string;
  broker_id: number;
  broker_name: string;
  spot_1e4: number;
  lot_size: number;
  strike_step_1e4: number;
  freeze_qty: number;
  is_weekly_enabled: boolean;
  expiry_weekday_label: string;
  available_expiries: string[];
  atm_iv_bps: number;
  coverage_bps: number;
  status: string;
}

export interface ChainCatalogResponseDto {
  items: ChainCatalogItemDto[];
  blocked_agri_contracts: string[];
  updated_at: string;
}

export interface PayoffLegInputDto {
  option_type: "CE" | "PE";
  side: "BUY" | "SELL";
  strike_1e4: number;
  lots: number;
  premium_1e4?: number | null;
}

export interface PayoffPreviewRequestDto {
  exchange: string;
  underlying: string;
  expiry: string;
  as_of_date?: string;
  legs: PayoffLegInputDto[];
}

export interface PayoffChargesDto {
  brokerage_paise: number;
  stt_or_ctt_paise: number;
  stt_or_ctt_label: string;
  exchange_txn_paise: number;
  sebi_fee_paise: number;
  stamp_duty_paise: number;
  ipft_paise: number;
  gst_paise: number;
  total_charges_paise: number;
  estimated_slippage_paise: number;
  total_friction_paise: number;
  fee_regime_label: string;
}

export interface PayoffLegSummaryDto {
  option_type: string;
  side: string;
  strike_1e4: number;
  lots: number;
  qty: number;
  premium_1e4: number;
  delta_1e4: number;
  gamma_1e6: number;
  theta_1e4: number;
  vega_1e4: number;
}

export interface PayoffPreviewResponseDto {
  exchange: string;
  underlying: string;
  expiry: string;
  spot_1e4: number;
  lot_size: number;
  dte_days: number;
  is_expiry_day: boolean;
  read_only_simulation: boolean;
  legs: PayoffLegSummaryDto[];
  points: PayoffPointDto[];
  max_profit_paise?: number | null;
  max_loss_paise?: number | null;
  max_profit_unlimited: boolean;
  max_loss_unlimited: boolean;
  breakevens_1e4: number[];
  net_delta_1e4: number;
  net_gamma_1e6: number;
  net_theta_paise_per_day: number;
  net_vega_paise_per_vol_pt: number;
  charges: PayoffChargesDto;
  base_span_margin_paise: number;
  expiry_elm_addon_paise: number;
  calendar_spread_benefit_paise: number;
  required_margin_paise: number;
  cash_half_required_paise: number;
  cash_ratio_check_passed: boolean;
  hedge_first_required: boolean;
  freeze_qty_split_required: boolean;
  freeze_order_slices: number;
  plain_english_summary: string;
}

export interface LakehouseUnderlyingHealthDto {
  underlying: string;
  exchange: string;
  coverage_bps: number;
  live_real_pct_bps: number;
  hist_real_pct_bps: number;
  backfill_synth_pct_bps: number;
  open_gaps: number;
  last_verified_at: string;
}

export interface LakehouseQualityDto {
  overall_coverage_bps: number;
  live_real_pct_bps: number;
  hist_real_pct_bps: number;
  backfill_synth_pct_bps: number;
  snapshot_hash: string;
  storage_live_annual_gb_x10: number;
  storage_bootstrap_5yr_gb_x10: number;
  storage_cap_gb: number;
  host_ssd_gb: number;
  open_gaps_count: number;
  active_backfill_pct: number;
  active_backfill_label: string | null;
  underlyings: LakehouseUnderlyingHealthDto[];
  updated_at: string;
}

export interface SnapshotVerifyDto {
  snapshot_hash: string;
  verified: boolean;
  tamper_check_label: string;
  dataset_label: string;
  recorded_at: string | null;
  row_count: number;
  size_bytes: number;
  checked_at: string;
}
export type JobDlqItemDto = ApiComponents["schemas"]["JobDlqItemDto"];
export type JobDlqReplayAckDto = ApiComponents["schemas"]["JobDlqReplayAckDto"];
export type HostStorageStatusDto = ApiComponents["schemas"]["HostStorageStatusDto"];

export type EmbedResponse = MlComponents["schemas"]["EmbedResponse"];
export type SimilarityResponse = MlComponents["schemas"]["SimilarityResponse"];
export type ModelsResponse = MlComponents["schemas"]["ModelsResponse"];

export type StudioStatus = StudioComponents["schemas"]["StudioStatusDto"];
export type DoctorCheckDto = StudioComponents["schemas"]["DoctorCheckDto"];
export type StudioDoctorDto = StudioComponents["schemas"]["StudioDoctorDto"];
export type BlueprintDto = StudioComponents["schemas"]["BlueprintDto"];
export type SpecDraftResponse = StudioComponents["schemas"]["SpecDraftResponse"];
export type SpecFilePreviewDto = StudioComponents["schemas"]["SpecFilePreviewDto"];
export type SpecPreviewResponse = StudioComponents["schemas"]["SpecPreviewResponse"];
export type SpecApplyResponse = StudioComponents["schemas"]["SpecApplyResponse"];
export type TimeMachineDto = StudioComponents["schemas"]["TimeMachineDto"];
export type IncidentsResponse = StudioComponents["schemas"]["IncidentsResponse"];
export type SelfHealResponse = StudioComponents["schemas"]["SelfHealResponse"];
export type IntegrationsDto = StudioComponents["schemas"]["IntegrationsDto"];

// Phase 5 Control Plane (Broker Hub, Logs & Monitor, Search & Webhooks)
export type GlobalSearchHitDto = ApiComponents["schemas"]["GlobalSearchHitDto"];
export type InboundWebhookReceiptDto = ApiComponents["schemas"]["InboundWebhookReceiptDto"];

// ── Home (02 · Home) DTOs ──────────────────────────────────────────────────────────────────
type S = ApiComponents["schemas"];
export type HeaderSnapshotDto = S["HeaderSnapshotDto"];
export type BrokerSlotScalingDto = S["BrokerSlotScalingDto"];
export type HomeSystemStatusDto = S["HomeSystemStatusDto"];
export type PortfolioPnlDto = S["PortfolioPnlDto"];
export type PortfolioPositionsPageDto = S["PortfolioPositionsPageDto"];
export type PositionSummaryDto = S["PositionSummaryDto"];
export type OmsOrdersPageDto = S["OmsOrdersPageDto"];
export type OmsOrderDto = S["OmsOrderDto"];
export type SwitchTradingModeAckDto = S["SwitchTradingModeAckDto"];
export type ClosePositionAckDto = S["ClosePositionAckDto"];
export type TightenStopAckDto = S["TightenStopAckDto"];
export type TightenRiskLimitsAckDto = S["TightenRiskLimitsAckDto"];
export type CancelOrderAckDto = S["CancelOrderAckDto"];
export type BrokerBalanceHistoryDto = S["BrokerBalanceHistoryDto"];
export type KernelShardStatusDto = S["KernelShardStatusDto"];
export type KillLatchStatusDto = S["KillLatchStatusDto"];
export type RearmPreflightResponseDto = S["RearmPreflightResponseDto"];
export type RearmConfirmResponseDto = S["RearmConfirmResponseDto"];
export type UiSavedViewDto = S["UiSavedViewDto"];
export type Top20QueueRespDto = S["Top20QueueRespDto"];
export type Top20CandidateDto = S["Top20CandidateDto"];
export type PremarketPlanRespDto = S["PremarketPlanRespDto"];
export type SavedMonitorViewDto = ApiComponents["schemas"]["SavedMonitorViewDto"];
export type IncidentBookmarkDto = ApiComponents["schemas"]["IncidentBookmarkDto"];

export interface BrokerHubCardDto {
  broker_account_id: string;
  provider_slug: "dhan" | "zerodha" | "fyers" | string;
  display_name: string;
  role_badge: string;
  execution_mode: "PAPER" | "LIVE_DISABLED" | "LIVE_ARMED" | string;
  vault_kv_version: number;
  credentials_masked: Record<string, string>;
  client_id_masked: string;
  auth_state: string;
  token_issued_at?: string | null;
  token_expires_at?: string | null;
  last_probe_status: string;
  last_probe_at?: string | null;
  static_ip_verified: boolean;
  available_cash_paise: number;
  collateral_margin_paise: number;
  sebi_algo_id?: string;
  segment_lock_subtitle?: string;
  slots_summary?: string;
  funds_updated_at?: string | null;
  funds_stale_secs?: number;
  symbols_synced_count?: number;
  symbols_synced_at?: string | null;
  last_latency_ms?: number;
  rate_limit_used_pct?: number;
  rate_limit_strikes?: number;
  backfill_paused?: boolean;
  open_positions_count?: number;
  open_positions_summary?: string[];
  order_tag_echo_ok?: boolean;
  cash_ratio_bps?: number;
  live_depth_label?: string;
}

export interface BrokerTimelineItemDto {
  time_ist: string;
  label: string;
  status_pill: string;
  tone: string;
}

export interface BrokersListResponseDto {
  brokers: BrokerHubCardDto[];
  dev_memory_vault_warning: boolean;
  latest_egress_ip?: EgressIpCheckResponseDto | null;
  timeline?: BrokerTimelineItemDto[];
}

export interface BrokerFieldSpecDto {
  key: string;
  label: string;
  is_secret: boolean;
  regex_hint: string;
  optional_on_rotate: boolean;
}

export interface BrokerDescriptorDto {
  slug: string;
  display_name: string;
  role_badge: string;
  segment_lock_subtitle?: string;
  slots_summary?: string;
  segments: string[];
  portal_setup_url: string;
  redirect_uri_template: string;
  postback_uri_template?: string;
  portal_steps?: string[];
  required_fields: BrokerFieldSpecDto[];
  oauth_flow_kind: string;
  token_ttl_hours: number;
  daily_cutoff_ist: string;
  sebi_static_ip_required: boolean;
}

export interface BrokerCatalogResponseDto {
  providers: BrokerDescriptorDto[];
}

export interface EgressIpCheckResponseDto {
  check_id: string;
  observed_ipv4: string;
  expected_sebi_ipv4: string;
  source_a_ip: string;
  source_b_ip: string;
  is_match: boolean;
  message?: string;
  checked_at: string;
}

export interface BrokerProbeCheckItemDto {
  check_no?: number;
  code?: string;
  label?: string;
  status?: "PASS" | "WARN" | "FAIL" | string;
  name?: string;
  passed?: boolean;
  detail: string;
  latency_ms?: number | null;
}

export interface BrokerProbeReportResponseDto {
  probe_id: string;
  broker_account_id: string;
  provider_slug?: string;
  overall_status: string;
  checks: BrokerProbeCheckItemDto[];
  latency_ms: number;
  available_cash_paise: number;
  collateral_margin_paise: number;
  verified_segments?: string[];
  created_at: string;
}

export interface BrokerAuditEventItemDto {
  event_id: number;
  broker_account_id?: string | null;
  action: string;
  actor_session_id?: string | null;
  result_code: string;
  detail_redacted: string;
  created_at: string;
}

export interface BrokerDryRunResponseDto {
  provider_slug: string;
  ok: boolean;
  message: string;
  totp_preview_valid?: boolean | null;
  totp_preview_code?: string | null;
  totp_remaining_secs?: number | null;
  vault_reachable: boolean;
}

export interface BrokerCredentialsUpdatedDto {
  broker_account_id: string;
  provider_slug: string;
  vault_kv_version: number;
  credentials_masked: Record<string, string>;
  write_only: boolean;
}

export interface BrokerOAuthInitiationDto {
  authorize_url: string;
  state_nonce: string;
  code_challenge?: string;
  expires_at?: string;
}

export interface BrokerOAuthCompletionDto {
  broker_account_id: string;
  provider_slug: string;
  vault_kv_version: number;
  token_expires_at: string;
}

export interface BrokerExecutionModeUpdatedDto {
  broker_account_id: string;
  provider_slug: string;
  execution_mode: string;
}

export interface TotpPreviewResponseDto {
  code: string;
  remaining_secs: number;
}

export interface MonitorServiceHealthDto {
  service: string;
  status: string;
  latency_ms: number;
  display_name?: string;
  tier?: string;
  detail: string;
}

export interface MonitorHealthResponseDto {
  status: string;
  services: MonitorServiceHealthDto[];
  healthy_count: number;
  total_core_count: number;
  errors_1h: number;
  warnings_1h: number;
  order_p99_us: number;
  dropped_logs_total: number;
  obs_profile_active: boolean;
  storage_within_cap: boolean;
  as_of: string;
}

export interface MonitorLogEntryDto {
  seq?: number;
  ts: string;
  service: string;
  level: string;
  target?: string;
  message: string;
  trace_id?: string | null;
  fields?: Record<string, unknown>;
}

export interface MonitorLogsResponseDto {
  entries: MonitorLogEntryDto[];
  dropped_total: number;
  limit: number;
  since?: string | null;
}

export interface MonitorLogBatchFrameDto {
  batch_interval_ms: number;
  max_lines_per_frame: number;
  dropped_total: number;
  lines: MonitorLogEntryDto[];
}

export interface MonitorMetricPointDto {
  ts: number;
  value: number;
}

export interface MonitorMetricRangeResponseDto {
  query_id: string;
  window: string;
  unit?: string;
  degraded: boolean;
  source: string;
  points: MonitorMetricPointDto[];
}

export interface MonitorTraceSpanRowDto {
  span_id: string;
  parent_span_id?: string | null;
  depth?: number;
  service: string;
  operation: string;
  offset_pct: number;
  width_pct: number;
  duration_us: number;
  status: string;
  attributes: Record<string, string>;
}

export interface MonitorTraceSummaryDto {
  trace_id: string;
  root_service: string;
  root_operation: string;
  duration_us: number;
  start_time_ns: number;
  span_count: number;
}

export interface MonitorTraceSearchResponseDto {
  traces: MonitorTraceSummaryDto[];
  degraded: boolean;
}

export interface MonitorTraceWaterfallResponseDto {
  trace_id: string;
  root_service?: string;
  total_duration_us: number;
  degraded: boolean;
  spans: MonitorTraceSpanRowDto[];
}

export interface MonitorAlertItemDto {
  alert_id: string;
  name?: string;
  severity: "P0" | "P1" | "P2" | string;
  title?: string;
  service: string;
  state: string;
  summary: string;
  silenceable?: boolean;
  starts_at?: string;
  started_at?: string;
  silenced_until?: string | null;
  labels?: Record<string, string>;
}

export interface MonitorAlertsResponseDto {
  alerts: MonitorAlertItemDto[];
  degraded: boolean;
}

export interface MonitorSilenceCreatedDto {
  silence_id: string;
  alert_id: string;
  duration_mins?: number;
  silenced_until?: string | null;
  ends_at?: string | null;
  degraded_local?: boolean;
}

export interface MonitorStorageBudgetDto {
  prometheus_bytes: number;
  nats_tf_logs_bytes: number;
  zstd_archive_bytes: number;
  tempo_bytes: number;
  total_bytes: number;
  cap_bytes: number;
  utilization_pct: number;
  within_cap: boolean;
  auto_trim_recommended: boolean;
  audited_at: string;
}

export interface MonitorStorageTrimResponseDto {
  trimmed: boolean;
  files_pruned: number;
  bytes_freed: number;
  storage: MonitorStorageBudgetDto;
  cap_bytes: number;
}

export interface MonitorGrafanaStatusDto {
  reachable?: boolean;
  enabled?: boolean;
  sso_enabled?: boolean;
  sso_ready?: boolean;
  auth_proxy_header?: string;
  deep_link_url?: string;
  deep_link_path?: string;
  sign_up_disabled?: boolean;
  anonymous_disabled?: boolean;
  caddy_forward_auth?: boolean;
  version?: string | null;
  status_note?: string;
  note?: string;
  as_of?: string;
}

export interface MonitorSavedViewDto {
  view_id: string;
  title: string;
  filter_json: Record<string, unknown>;
  created_at: string;
}

export interface MonitorBookmarkDto {
  bookmark_id: string;
  kind: "log_filter" | "trace_id" | "metric_window" | string;
  title: string;
  query_json: Record<string, unknown>;
  note: string;
  created_at: string;
}

export interface MonitorExportBundleResult {
  blob: Blob;
  filename: string;
  blake3: string;
  sizeBytes: number;
}

export type MonitorWsStatus = "connecting" | "open" | "closed" | "locked" | "error";

// Phase 5 Control Plane: Secret Vault
export interface VaultHealthDto {
  initialized: boolean;
  sealed: boolean;
  seal_progress: [number, number];
  total_shares: number;
  storage_mode: "PersistentRaft" | "LocalDevMemoryOnly" | string;
  version: string;
  cluster_name?: string | null;
  reachable: boolean;
  open_positions_count: number;
  emergency_stop_active: boolean;
}

export interface VaultInitializeResultDto {
  initialized: boolean;
  threshold: number;
  shares: string[];
  root_token: string;
}

export interface VaultCatalogItemDto {
  secret_id: string;
  domain: "broker" | "alerting" | "backup" | "internal" | "tls";
  display_name: string;
  openbao_rel_path: string;
  kv_version: number;
  masked_preview: string;
  field_masks: Record<string, string>;
  fingerprint_hmac: string;
  rotation_interval_days: number;
  last_rotated_at?: string | null;
  last_tested_at?: string | null;
  last_test_status: string;
  is_configured: boolean;
  freshness: "UNCONFIGURED" | "HEALTHY" | "DUE_SOON" | "OVERDUE";
  non_secret_meta?: Record<string, string>;
}

export interface VaultVersionInfoDto {
  version: number;
  created_time?: string | null;
  deleted: boolean;
  destroyed: boolean;
}

export interface VaultSecretTestResultDto {
  secret_id: string;
  passed: boolean;
  message: string;
  latency_ms?: number;
  tested_at: string;
}

export interface VaultPolicyAuditItemDto {
  policy_name: string;
  expected_sha256: string;
  actual_sha256: string;
  compliant: boolean;
  drift_reason: string;
}

export interface VaultPolicyAuditReportDto {
  audited_at: string;
  all_compliant: boolean;
  critical_autofactory_drift: boolean;
  policies: VaultPolicyAuditItemDto[];
}

export interface VaultSnapshotRunDto {
  snapshot_id: string;
  storage_target: "usb_vault" | "local_staging" | string;
  file_name: string;
  size_bytes: number;
  blake3_hex: string;
  cipher_algo: string;
  verified_at?: string | null;
  created_at: string;
  pruned_count?: number;
}

export interface VaultVerifySnapshotResultDto {
  snapshot_id: string;
  verified: boolean;
  blake3_hex: string;
  verified_at: string;
}

export interface VaultUsbStatusDto {
  mounted: boolean;
  writable: boolean;
  mount_path: string;
  snapshot_count: number;
  total_bytes: number;
  keyfile_detected: boolean;
}

export interface VaultExportRecoveryKitResultDto {
  file_name: string;
  blake3_hex: string;
  size_bytes: number;
  kit_b64: string;
  saved_to_usb: boolean;
}

export interface VaultAuditEventDto {
  event_id: number;
  action: string;
  secret_id?: string | null;
  actor_session_id?: string | null;
  result_code: string;
  detail_redacted: string;
  created_at: string;
}

// FACTORY_ANCHOR:api_types

const API_VERSION_HEADER = "x-truefill-api-version";
const CSRF_HEADER = "x-csrf-token";
const CSRF_COOKIE_NAME = "tf_csrf";
const IDEMPOTENCY_KEY_HEADER = "x-idempotency-key";

export type ApiVersionMismatchListener = (previousVersion: string, currentVersion: string) => void;

let cachedCsrfToken: string | null = null;
let observedApiVersion: string | null = null;
const versionMismatchListeners = new Set<ApiVersionMismatchListener>();

/** Subscribe to mid-session `X-TrueFill-Api-Version` drift alerts. */
export function onApiVersionMismatch(listener: ApiVersionMismatchListener): () => void {
  versionMismatchListeners.add(listener);
  return () => {
    versionMismatchListeners.delete(listener);
  };
}

/** Explicitly update the in-memory CSRF token (never stored in localStorage/sessionStorage). */
export function setCsrfToken(token: string | null): void {
  cachedCsrfToken = token;
}

/** Reset module-level client state between unit tests. */
export function resetApiClientStateForTests(): void {
  cachedCsrfToken = null;
  observedApiVersion = null;
  versionMismatchListeners.clear();
}

function readCsrfFromCookie(): string | null {
  if (typeof document === "undefined" || !document.cookie) return null;
  for (const part of document.cookie.split(";")) {
    const trimmed = part.trim();
    if (trimmed.startsWith(`${CSRF_COOKIE_NAME}=`)) {
      return decodeURIComponent(trimmed.slice(CSRF_COOKIE_NAME.length + 1));
    }
  }
  return null;
}

function resolveCsrfToken(): string | null {
  return cachedCsrfToken ?? readCsrfFromCookie();
}

function generateIdempotencyKey(): string {
  if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") {
    return crypto.randomUUID();
  }
  const nowHex = BigInt(Date.now()).toString(16).padStart(12, "0");
  return `00000000-0000-4000-8000-${nowHex}`;
}

function isMutatingMethod(method: string | undefined): boolean {
  const m = (method ?? "GET").toUpperCase();
  return m === "POST" || m === "PUT" || m === "PATCH" || m === "DELETE";
}

function isIdempotentEligible(method: string | undefined): boolean {
  const m = (method ?? "GET").toUpperCase();
  return m === "POST" || m === "PUT" || m === "PATCH";
}

/** Typed RFC 7807 `application/problem+json` error surfaced by `api.ts`. */
export class ApiProblemError extends Error {
  readonly status: number;
  readonly code: string;
  readonly title: string;
  readonly detail: string;
  readonly type: string;
  readonly instance?: string | null;
  readonly requestId?: string | null;
  readonly retryable: boolean;
  readonly retryAfterSecs?: number;
  readonly fields: Record<string, string>;

  constructor(problem: Partial<ErrorBody>, fallbackStatus: number, retryAfterSecs?: number) {
    const detail = problem.detail ?? problem.message ?? `Request failed (${fallbackStatus})`;
    super(detail);
    this.name = "ApiProblemError";
    this.status = problem.status ?? fallbackStatus;
    this.code = problem.code ?? "ERR_UNKNOWN";
    this.title = problem.title ?? "Request Error";
    this.detail = detail;
    this.type = problem.type ?? "about:blank";
    this.instance = problem.instance;
    this.requestId = problem.request_id ?? problem.correlation_id;
    this.retryable = Boolean(problem.retryable);
    this.retryAfterSecs = retryAfterSecs;
    this.fields = problem.fields ?? {};
  }
}

/** Group non-negative integer digits using the Indian numbering system (`12,34,567`). */
function groupIndianDigits(rawDigits: string): string {
  if (rawDigits.length <= 3) return rawDigits;
  const lastThree = rawDigits.slice(-3);
  let rest = rawDigits.slice(0, -3);
  const parts: string[] = [];
  while (rest.length > 2) {
    parts.unshift(rest.slice(-2));
    rest = rest.slice(0, -2);
  }
  if (rest.length > 0) parts.unshift(rest);
  parts.push(lastThree);
  return parts.join(",");
}

/**
 * Pure integer fixed-point formatter for exact paise (`i64`) -> INR (`₹1,23,456.78`).
 * Uses `BigInt` strictly — zero floating-point division or rounding.
 */
export function formatPaiseInr(paise: number | bigint | string): string {
  const val = typeof paise === "bigint" ? paise : BigInt(Math.trunc(Number(paise)));
  const neg = val < 0n;
  const abs = neg ? -val : val;
  const rupees = abs / 100n;
  const rem = (abs % 100n).toString().padStart(2, "0");
  const grouped = groupIndianDigits(rupees.toString());
  return `${neg ? "−" : ""}₹${grouped}.${rem}`;
}

/**
 * Compact integer-only INR (`₹1.23 Cr`, `₹4.50 L`, `₹12.3 K`) for dense Home tiles.
 * Uses `BigInt` strictly — zero floating-point math.
 */
export function formatPaiseCompactInr(paise: number | bigint | string): string {
  const val = typeof paise === "bigint" ? paise : BigInt(Math.trunc(Number(paise)));
  const neg = val < 0n;
  const abs = neg ? -val : val;
  const rupees = abs / 100n;
  const sign = neg ? "−" : "";
  const fmt = (num: bigint, unit: bigint, suffix: string): string => {
    const whole = num / unit;
    const frac = ((num % unit) * 100n) / unit;
    return `${sign}₹${whole.toString()}.${frac.toString().padStart(2, "0")} ${suffix}`;
  };
  if (rupees >= 10_000_000n) return fmt(rupees, 10_000_000n, "Cr");
  if (rupees >= 100_000n) return fmt(rupees, 100_000n, "L");
  return formatPaiseInr(val);
}

/**
 * Pure integer fixed-point formatter for `Price(i64)` (`1e-4` INR) -> display string.
 * Uses `BigInt` strictly — zero floating-point math.
 */
export function formatPrice1e4(price1e4: number | bigint | string): string {
  const val = typeof price1e4 === "bigint" ? price1e4 : BigInt(Math.trunc(Number(price1e4)));
  const neg = val < 0n;
  const abs = neg ? -val : val;
  const whole = abs / 10_000n;
  const frac4 = (abs % 10_000n).toString().padStart(4, "0");
  const frac = frac4.endsWith("00") ? frac4.slice(0, 2) : frac4;
  return `${neg ? "−" : ""}${groupIndianDigits(whole.toString())}.${frac}`;
}

/** Pure integer basis-point formatter (`9960` -> `"99.60%"`, zero float math). */
export function formatBpsPct(bps: number | bigint): string {
  const val = typeof bps === "bigint" ? bps : BigInt(Math.trunc(bps));
  const neg = val < 0n;
  const abs = neg ? -val : val;
  const whole = abs / 100n;
  const frac = (abs % 100n).toString().padStart(2, "0");
  return `${neg ? "−" : ""}${whole.toString()}.${frac}%`;
}

/** Signed basis-point percentage formatter (`42` -> `"+0.42%"`, `-18` -> `"−0.18%"`). */
export function formatSignedBpsPct(bps: number | bigint): string {
  const val = typeof bps === "bigint" ? bps : BigInt(Math.trunc(bps));
  if (val > 0n) return `+${formatBpsPct(val)}`;
  return formatBpsPct(val);
}

/** Pure BigInt Indian Lakh/Crore compact count formatter (`245000` -> `"2.45L"`). */
export function formatIndianLakhsCr(count: number | bigint): string {
  const val = typeof count === "bigint" ? count : BigInt(Math.trunc(count));
  const neg = val < 0n;
  const abs = neg ? -val : val;
  const sign = neg ? "−" : "";
  if (abs >= 10_000_000n) {
    const scaled = (abs * 100n) / 10_000_000n;
    return `${sign}${(scaled / 100n).toString()}.${(scaled % 100n).toString().padStart(2, "0")} Cr`;
  }
  if (abs >= 100_000n) {
    const scaled = (abs * 100n) / 100_000n;
    return `${sign}${(scaled / 100n).toString()}.${(scaled % 100n).toString().padStart(2, "0")} L`;
  }
  return `${sign}${groupIndianDigits(abs.toString())}`;
}

/** Pure integer byte-size formatter (`BigInt` scaled to GB/MB/KB with zero float math). */
export function formatStorageBytes(bytes: number | bigint): string {
  const val = typeof bytes === "bigint" ? bytes : BigInt(Math.max(0, Math.trunc(bytes)));
  const gbScaled = (val * 100n) / 1_000_000_000n;
  if (gbScaled >= 100n) {
    const whole = gbScaled / 100n;
    const frac = (gbScaled % 100n).toString().padStart(2, "0");
    return `${whole.toString()}.${frac} GB`;
  }
  const mbScaled = (val * 10n) / 1_000_000n;
  if (mbScaled >= 10n) {
    const whole = mbScaled / 10n;
    const frac = (mbScaled % 10n).toString();
    return `${whole.toString()}.${frac} MB`;
  }
  const kbScaled = val / 1_000n;
  if (kbScaled >= 1n) return `${kbScaled.toString()} KB`;
  return `${val.toString()} B`;
}

function trackResponseHeaders(res: Response): void {
  const nextCsrf = res.headers.get(CSRF_HEADER);
  if (nextCsrf) {
    cachedCsrfToken = nextCsrf;
  }
  const apiVer = res.headers.get(API_VERSION_HEADER);
  if (apiVer) {
    if (observedApiVersion !== null && observedApiVersion !== apiVer) {
      const prev = observedApiVersion;
      observedApiVersion = apiVer;
      versionMismatchListeners.forEach((cb) => cb(prev, apiVer));
      if (typeof window !== "undefined") {
        window.dispatchEvent(
          new CustomEvent("app:version-mismatch", {
            detail: { previous: prev, current: apiVer },
          }),
        );
      }
    } else if (observedApiVersion === null) {
      observedApiVersion = apiVer;
    }
  }
}

let inFlightRefreshPromise: Promise<boolean> | null = null;

async function attemptSilentRefresh(): Promise<boolean> {
  if (inFlightRefreshPromise) return inFlightRefreshPromise;
  inFlightRefreshPromise = (async () => {
    try {
      const csrf = resolveCsrfToken();
      const headers: Record<string, string> = {};
      if (csrf) headers[CSRF_HEADER] = csrf;
      const res = await fetch("/api/v1/auth/refresh", {
        method: "POST",
        credentials: "include",
        headers,
      });
      trackResponseHeaders(res);
      return res.ok;
    } catch {
      return false;
    } finally {
      inFlightRefreshPromise = null;
    }
  })();
  return inFlightRefreshPromise;
}

function isAuthEndpoint(url: string): boolean {
  return url.startsWith("/api/v1/auth/");
}

export async function requestJson<T>(
  url: string,
  init?: RequestInit & { timeoutMs?: number; _retriedRefresh?: boolean },
): Promise<T> {
  const {
    timeoutMs = 30_000,
    headers: customHeaders,
    body,
    signal,
    method,
    _retriedRefresh = false,
    ...rest
  } = init ?? {};
  const headers: Record<string, string> = {};
  if (body !== undefined && body !== null) {
    headers["Content-Type"] = "application/json";
  }
  if (isMutatingMethod(method)) {
    const csrf = resolveCsrfToken();
    if (csrf) {
      headers[CSRF_HEADER] = csrf;
    }
  }
  if (isIdempotentEligible(method)) {
    headers[IDEMPOTENCY_KEY_HEADER] = generateIdempotencyKey();
  }
  if (customHeaders) {
    new Headers(customHeaders).forEach((value, key) => {
      headers[key] = value;
    });
  }
  const effectiveSignal =
    signal ??
    (typeof AbortSignal !== "undefined" && "timeout" in AbortSignal
      ? AbortSignal.timeout(timeoutMs)
      : undefined);

  const res = await fetch(url, {
    credentials: "include",
    method,
    headers,
    body,
    signal: effectiveSignal,
    ...rest,
  });
  trackResponseHeaders(res);

  if (!res.ok) {
    // Single-flight silent refresh on expired 15m access cookie before notifying UI
    if (res.status === 401 && !_retriedRefresh && !isAuthEndpoint(url)) {
      const refreshed = await attemptSilentRefresh();
      if (refreshed) {
        return requestJson<T>(url, { ...init, _retriedRefresh: true });
      }
    }
    if (res.status === 423 && typeof window !== "undefined") {
      window.dispatchEvent(new CustomEvent("app:session-locked"));
    }
    if (
      res.status === 401 &&
      typeof window !== "undefined" &&
      !url.startsWith("/api/v1/auth/me") &&
      !url.startsWith("/api/v1/auth/login") &&
      !url.startsWith("/api/v1/auth/bootstrap-state") &&
      !url.startsWith("/api/v1/auth/refresh") &&
      !url.startsWith("/api/v1/auth/setup") &&
      !url.startsWith("/api/v1/auth/recovery-login")
    ) {
      window.dispatchEvent(new CustomEvent("app:unauthorized"));
    }
    const retryAfterRaw = res.headers.get("retry-after");
    const retryAfterParsed = retryAfterRaw ? Number.parseInt(retryAfterRaw, 10) : Number.NaN;
    const retryAfterSecs = Number.isFinite(retryAfterParsed) && retryAfterParsed > 0
      ? retryAfterParsed
      : undefined;
    try {
      const errBody = (await res.json()) as Partial<ErrorBody>;
      throw new ApiProblemError(errBody, res.status, retryAfterSecs);
    } catch (parseErr) {
      if (parseErr instanceof ApiProblemError) throw parseErr;
      throw new ApiProblemError(
        { message: `Request failed (${res.status})` },
        res.status,
        retryAfterSecs,
      );
    }
  }
  if (res.status === 204) return undefined as T;
  return (await res.json()) as T;
}

/** OpenAPI-typed client helper over `ApiPaths` generated from `services/api-gateway`. */
export function createApiClient(baseUrl = "") {
  return {
    get: <P extends keyof ApiPaths & string, T = unknown>(path: P, query?: string): Promise<T> =>
      requestJson<T>(`${baseUrl}${path}${query ? `?${query}` : ""}`),
    post: <P extends keyof ApiPaths & string, T = unknown>(
      path: P,
      body?: unknown,
      extraHeaders?: Record<string, string>,
    ): Promise<T> =>
      requestJson<T>(`${baseUrl}${path}`, {
        method: "POST",
        body: body !== undefined ? JSON.stringify(body) : undefined,
        headers: extraHeaders,
      }),
    del: <P extends keyof ApiPaths & string, T = unknown>(
      path: P,
      extraHeaders?: Record<string, string>,
    ): Promise<T> =>
      requestJson<T>(`${baseUrl}${path}`, {
        method: "DELETE",
        headers: extraHeaders,
      }),
  };
}

export const apiClient = createApiClient();

export const api = {
  bootstrapState: () => requestJson<BootstrapStateDto>("/api/v1/auth/bootstrap-state"),
  setupInit: (username: string) =>
    requestJson<SetupInitDto>("/api/v1/auth/setup/init", {
      method: "POST",
      body: JSON.stringify({ username }),
    }),
  setupComplete: (payload: {
    username: string;
    password: string;
    idle_lock_minutes: number;
    max_session_hours: number;
    setup_token?: string;
    totp_code?: string;
  }) =>
    requestJson<OwnerSetupResultDto>("/api/v1/auth/setup", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  c27Login: (username: string, password: string, totpCode: string, deviceLabel = "TrueFill Browser") =>
    requestJson<AuthMeResponse>("/api/v1/auth/login", {
      method: "POST",
      body: JSON.stringify({
        username,
        password,
        totp_code: totpCode,
        device_label: deviceLabel,
      }),
    }),
  login: (username: string, password: string, totpCode?: string, deviceLabel?: string) =>
    requestJson<AuthMeResponse>("/api/v1/auth/login", {
      method: "POST",
      body: JSON.stringify({
        username,
        password,
        ...(totpCode ? { totp_code: totpCode } : {}),
        ...(deviceLabel ? { device_label: deviceLabel } : {}),
      }),
    }),
  refreshSession: () =>
    requestJson<{ refreshed?: boolean; csrf_token?: string }>("/api/v1/auth/refresh", {
      method: "POST",
    }),
  recoveryLogin: (username: string, password: string, recoveryCode: string) =>
    requestJson<{ recovered?: boolean; needs_totp_repair?: boolean; recovery_codes_remaining?: number }>(
      "/api/v1/auth/recovery-login",
      {
        method: "POST",
        body: JSON.stringify({
          username,
          password,
          recovery_code: recoveryCode,
        }),
      },
    ),
  logout: () => requestJson<void>("/api/v1/auth/logout", { method: "POST" }),
  lockSession: () =>
    requestJson<{ locked: boolean }>("/api/v1/auth/lock", { method: "POST" }),
  unlockSession: (payload: { totp_code?: string; password?: string }) =>
    requestJson<{ unlocked: boolean }>("/api/v1/auth/unlock", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  me: () => requestJson<AuthMeResponse>("/api/v1/auth/me"),
  listSessions: () =>
    requestJson<{ sessions: ActiveSessionDto[] }>("/api/v1/auth/sessions").then(
      (r) => r.sessions ?? [],
    ),
  revokeSession: (sessionId: string) =>
    requestJson<{ revoked: boolean }>(`/api/v1/auth/sessions/${encodeURIComponent(sessionId)}`, {
      method: "DELETE",
    }),
  remoteLockSession: (sessionId: string) =>
    requestJson<{ locked: boolean }>(`/api/v1/auth/sessions/${encodeURIComponent(sessionId)}/lock`, {
      method: "POST",
    }),
  revokeOtherSessions: (phoneCode: string) =>
    requestJson<{ revoked_count: number }>("/api/v1/auth/sessions/revoke-others", {
      method: "POST",
      headers: { "x-totp-code": phoneCode },
    }),
  changePassword: (currentPassword: string, newPassword: string, phoneCode: string) =>
    requestJson<{ changed: boolean; other_sessions_revoked?: number }>("/api/v1/auth/password", {
      method: "POST",
      headers: { "x-totp-code": phoneCode },
      body: JSON.stringify({ current_password: currentPassword, new_password: newPassword }),
    }),
  totpRotateStart: (opts: { phoneCode?: string; currentPassword?: string }) =>
    requestJson<TotpRotateStartDto>("/api/v1/auth/totp/rotate/start", {
      method: "POST",
      headers: opts.phoneCode ? { "x-totp-code": opts.phoneCode } : undefined,
      body: JSON.stringify(opts.currentPassword ? { current_password: opts.currentPassword } : {}),
    }),
  totpRotateFinish: (rotationToken: string, totpCode: string) =>
    requestJson<{ rotated: boolean }>("/api/v1/auth/totp/rotate/finish", {
      method: "POST",
      body: JSON.stringify({ rotation_token: rotationToken, totp_code: totpCode }),
    }),
  regenerateRecoveryCodes: (phoneCode: string) =>
    requestJson<{ recovery_codes: string[] }>("/api/v1/auth/recovery-codes/regenerate", {
      method: "POST",
      headers: { "x-totp-code": phoneCode },
    }),
  listPasskeys: () =>
    requestJson<{ passkeys: PasskeyItemDto[] }>("/api/v1/auth/passkeys").then(
      (r) => r.passkeys ?? [],
    ),
  deletePasskey: (credentialIdB64: string, phoneCode: string) =>
    requestJson<{ deleted: boolean }>(
      `/api/v1/auth/passkey/${encodeURIComponent(credentialIdB64)}`,
      {
        method: "DELETE",
        headers: { "x-totp-code": phoneCode },
      },
    ),
  passkeyRegisterStart: (phoneCode: string) =>
    requestJson<PasskeyChallengeDto>("/api/v1/auth/passkey/register/start", {
      method: "POST",
      headers: { "x-totp-code": phoneCode },
    }),
  passkeyRegisterFinish: (payload: {
    challenge_id: string;
    label: string;
    credential_id_b64: string;
    client_data_json_b64: string;
    attestation_object_b64: string;
  }) =>
    requestJson<PasskeyItemDto>("/api/v1/auth/passkey/register/finish", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  passkeyLoginStart: () =>
    requestJson<PasskeyChallengeDto>("/api/v1/auth/passkey/login/start", { method: "POST" }),
  passkeyLoginFinish: (payload: {
    challenge_id: string;
    credential_id_b64: string;
    authenticator_data_b64: string;
    client_data_json_b64: string;
    signature_b64: string;
  }) =>
    requestJson<AuthMeResponse>("/api/v1/auth/passkey/login/finish", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  passkeyUnlockStart: () =>
    requestJson<PasskeyChallengeDto>("/api/v1/auth/passkey/unlock/start", { method: "POST" }),
  passkeyUnlockFinish: (payload: {
    challenge_id: string;
    credential_id_b64: string;
    authenticator_data_b64: string;
    client_data_json_b64: string;
    signature_b64: string;
  }) =>
    requestJson<{ unlocked: boolean }>("/api/v1/auth/passkey/unlock/finish", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  listApiKeys: () =>
    requestJson<{ api_keys: ScopedApiKeyDto[] }>("/api/v1/auth/api-keys").then(
      (r) => r.api_keys ?? [],
    ),
  createApiKey: (
    payload: { label: string; scopes: string[]; expires_in_days?: number },
    phoneCode: string,
  ) =>
    requestJson<CreatedApiKeyDto>("/api/v1/auth/api-keys", {
      method: "POST",
      headers: { "x-totp-code": phoneCode },
      body: JSON.stringify(payload),
    }),
  revokeApiKey: (keyId: string) =>
    requestJson<{ revoked: boolean }>(`/api/v1/auth/api-keys/${encodeURIComponent(keyId)}`, {
      method: "DELETE",
    }),
  updateSecuritySettings: (idleLockMinutes: number, maxSessionHours: number, phoneCode: string) =>
    requestJson<{ idle_lock_minutes: number; max_session_hours: number }>(
      "/api/v1/auth/settings",
      {
        method: "PUT",
        headers: { "x-totp-code": phoneCode },
        body: JSON.stringify({
          idle_lock_minutes: idleLockMinutes,
          max_session_hours: maxSessionHours,
        }),
      },
    ),
  listSecurityEvents: (params: { category?: string; limit?: number } = {}) => {
    const q = new URLSearchParams();
    q.set("format", "json");
    if (params.category && params.category !== "all") q.set("category", params.category);
    if (params.limit) q.set("limit", String(params.limit));
    return requestJson<SecurityEventsListDto>(`/api/v1/auth/security-events?${q.toString()}`);
  },
  exportSecurityEventsCsv: async (category = "all"): Promise<string> => {
    const q = new URLSearchParams({ format: "csv", limit: "500" });
    if (category && category !== "all") q.set("category", category);
    const res = await fetch(`/api/v1/auth/security-events?${q.toString()}`, {
      credentials: "include",
    });
    trackResponseHeaders(res);
    if (!res.ok) throw new Error(`Audit CSV export failed (${res.status})`);
    return res.text();
  },
  getUiPreferences: () => requestJson<UiPreferencesDto>("/api/v1/ui/preferences"),
  putUiPreferences: (prefs: UiPreferencesDto) =>
    requestJson<UiPreferencesDto>("/api/v1/ui/preferences", {
      method: "PUT",
      body: JSON.stringify(prefs),
    }),
  meta: () => requestJson<PlatformMeta>("/api/v1/meta"),
  readyz: async (): Promise<HealthStatus> => {
    const res = await fetch("/readyz", { credentials: "include" });
    trackResponseHeaders(res);
    try {
      const body = (await res.json()) as HealthStatus;
      if (body && typeof body.status === "string" && Array.isArray(body.checks)) {
        return body;
      }
    } catch {
      // fall through to status error
    }
    if (!res.ok) {
      throw new Error(`Readiness check failed (${res.status})`);
    }
    throw new Error("Invalid readiness response payload");
  },

  // Phase 1 Broker Feed Health, Option Chain, Circular Radar, Jobs DLQ & Host Storage
  brokersHealth: () => requestJson<BrokerHealthDto[]>("/api/v1/brokers/health"),
  brokerReconciliationDiffs: () =>
    requestJson<ReconciliationDiffDto[]>("/api/v1/brokers/reconciliation/diffs"),
  completeBrokerManualAuth: (brokerId: number, requestToken: string, phoneCode: string) =>
    requestJson<ManualAuthAckDto>(`/api/v1/brokers/${brokerId}/manual-auth`, {
      method: "POST",
      headers: { "x-totp-code": phoneCode },
      body: JSON.stringify({ request_token: requestToken }),
    }),
  optionChain: (params: {
    exchange?: string;
    underlying?: string;
    expiry?: string;
    strikesAroundAtm?: number;
    asOfDate?: string;
    simulateHoliday?: boolean;
  }) => {
    const q = new URLSearchParams();
    if (params.exchange) q.set("exchange", params.exchange);
    if (params.underlying) q.set("underlying", params.underlying);
    if (params.expiry) q.set("expiry", params.expiry);
    if (params.strikesAroundAtm !== undefined) {
      q.set("strikes_around_atm", String(params.strikesAroundAtm));
    }
    if (params.asOfDate) q.set("as_of_date", params.asOfDate);
    if (params.simulateHoliday) q.set("simulate_holiday", "true");
    return requestJson<OptionChainResponseDto>(`/api/v1/instruments/chain?${q.toString()}`);
  },
  optionChainCatalog: () =>
    requestJson<ChainCatalogResponseDto>("/api/v1/instruments/chain/catalog"),
  optionChainPayoffPreview: (body: PayoffPreviewRequestDto) =>
    requestJson<PayoffPreviewResponseDto>("/api/v1/instruments/chain/payoff-preview", {
      method: "POST",
      body: JSON.stringify(body),
    }),
  lakehouseQuality: () => requestJson<LakehouseQualityDto>("/api/v1/lakehouse/quality"),
  verifyLakehouseSnapshot: (hash: string) =>
    requestJson<SnapshotVerifyDto>(
      `/api/v1/lakehouse/snapshots/${encodeURIComponent(hash)}/verify`,
    ),
  rulesUpcoming: (horizonDays = 30) =>
    requestJson<CircularImpactReportDto[]>(
      `/api/v1/rules/upcoming?horizon_days=${encodeURIComponent(String(horizonDays))}`,
    ),
  listJobsDlq: () => requestJson<JobDlqItemDto[]>("/api/v1/jobs/dlq"),
  replayJobDlq: (dlqId: string) =>
    requestJson<JobDlqReplayAckDto>(`/api/v1/jobs/dlq/${encodeURIComponent(dlqId)}/replay`, {
      method: "POST",
    }),
  hostStorage: () => requestJson<HostStorageStatusDto>("/api/v1/system/host-storage"),

  // Symbol Picker (C22 Screener · Paper 12.1–12.9)
  screenerUniverse: (params?: { tier?: string; broker?: string; pinned_only?: boolean; search?: string }) => {
    const qs = new URLSearchParams();
    if (params?.tier) qs.set("tier", params.tier);
    if (params?.broker) qs.set("broker", params.broker);
    if (params?.pinned_only !== undefined) qs.set("pinned_only", String(params.pinned_only));
    if (params?.search) qs.set("search", params.search);
    const suffix = qs.toString();
    return requestJson<ScreenerUniverseDto>(`/api/v1/screener/universe${suffix ? `?${suffix}` : ""}`);
  },
  screenerScores: (params?: string | { runId?: string; underlying?: string; minScore?: number; limit?: number }) => {
    const qs = new URLSearchParams();
    if (typeof params === "string") {
      qs.set("run_id", params);
    } else if (params) {
      if (params.runId) qs.set("run_id", params.runId);
      if (params.underlying) qs.set("underlying", params.underlying);
      if (params.minScore !== undefined) qs.set("min_score", String(params.minScore));
      if (params.limit !== undefined) qs.set("limit", String(params.limit));
    }
    const suffix = qs.toString();
    return requestJson<ScreenerScoresDto>(`/api/v1/screener/scores${suffix ? `?${suffix}` : ""}`);
  },
  screenerRuns: (limit = 20) =>
    requestJson<ScreenerRunHistoryItemDto[]>(`/api/v1/screener/runs?limit=${limit}`),
  triggerScreenerRun: (body?: TriggerScreenerRunRequest, idempotencyKey?: string) =>
    requestJson<ScreenerRunAckDto>("/api/v1/screener/runs", {
      method: "POST",
      headers: idempotencyKey ? { "Idempotency-Key": idempotencyKey } : undefined,
      body: JSON.stringify(body ?? {}),
    }),
  pinScreenerSymbol: (canonicalId: string, note = "", totpCode?: string, idempotencyKey?: string) => {
    const headers: Record<string, string> = {};
    if (totpCode) headers["X-Totp-Code"] = totpCode;
    if (idempotencyKey) headers["Idempotency-Key"] = idempotencyKey;
    return requestJson<ScreenerPinAckDto>("/api/v1/screener/pins", {
      method: "POST",
      headers: Object.keys(headers).length ? headers : undefined,
      body: JSON.stringify({ canonical_id: canonicalId, note }),
    });
  },
  unpinScreenerSymbol: (
    instrumentKey: number | string,
    totpCode?: string,
    queueAfterExit?: boolean,
    idempotencyKey?: string,
  ) => {
    const headers: Record<string, string> = {};
    if (totpCode) headers["X-Totp-Code"] = totpCode;
    if (idempotencyKey) headers["Idempotency-Key"] = idempotencyKey;
    const qs = queueAfterExit ? "?queue_after_exit=true" : "";
    return requestJson<ScreenerPinAckDto>(
      `/api/v1/screener/pins/${encodeURIComponent(String(instrumentKey))}${qs}`,
      { method: "DELETE", headers: Object.keys(headers).length ? headers : undefined },
    );
  },
  excludeScreenerSymbol: (
    canonicalId: string,
    reason: string,
    queueAfterExit = false,
    idempotencyKey?: string,
  ) =>
    requestJson<ScreenerExcludeAckDto>("/api/v1/screener/exclude", {
      method: "POST",
      headers: idempotencyKey ? { "Idempotency-Key": idempotencyKey } : undefined,
      body: JSON.stringify({ canonical_id: canonicalId, reason, queue_after_exit: queueAfterExit }),
    }),
  clearScreenerExclude: (instrumentKey: number | string) =>
    requestJson<ScreenerExcludeAckDto>(
      `/api/v1/screener/exclude/${encodeURIComponent(String(instrumentKey))}`,
      { method: "DELETE" },
    ),
  screenerTierBudgets: () => requestJson<ScreenerTierBudgetsDto>("/api/v1/screener/tier-budgets"),
  screenerExcluded: (params?: { reason?: string; search?: string }) => {
    const qs = new URLSearchParams();
    if (params?.reason) qs.set("reason", params.reason);
    if (params?.search) qs.set("search", params.search);
    const suffix = qs.toString();
    return requestJson<ScreenerExcludedRespDto>(`/api/v1/screener/excluded${suffix ? `?${suffix}` : ""}`);
  },
  screenerFnoHistory: (params?: { underlying?: string }) => {
    const qs = new URLSearchParams();
    if (params?.underlying) qs.set("underlying", params.underlying);
    const suffix = qs.toString();
    return requestJson<ScreenerFnoHistoryRespDto>(`/api/v1/screener/fno-history${suffix ? `?${suffix}` : ""}`);
  },
  updateScreenerWeights: (weights: UpdateWeightsRequest, totpCode: string, idempotencyKey?: string) => {
    const headers: Record<string, string> = { "X-Totp-Code": totpCode };
    if (idempotencyKey) headers["Idempotency-Key"] = idempotencyKey;
    return requestJson<ScreenerWeightsAckDto>("/api/v1/screener/weights", {
      method: "PUT",
      headers,
      body: JSON.stringify(weights),
    });
  },
  decideScreenerSwap: (
    swapId: string,
    decision: "APPROVE_FOR_SATURDAY" | "KEEP_INCUMBENT",
    totpCode: string,
    note = "",
    idempotencyKey?: string,
  ) => {
    const headers: Record<string, string> = { "X-Totp-Code": totpCode };
    if (idempotencyKey) headers["Idempotency-Key"] = idempotencyKey;
    return requestJson<ScreenerQueuedSwapDto>(
      `/api/v1/screener/swaps/${encodeURIComponent(swapId)}/decide`,
      {
        method: "POST",
        headers,
        body: JSON.stringify({ decision, note }),
      },
    );
  },

  // Phase 1 Data Analytics (View 13), WS Lanes & Storage Tiering
  analyticsCoverageSummary: () =>
    requestJson<CoverageSummaryDto>("/api/v1/analytics/coverage/summary"),
  analyticsCoverageSymbol: (instrumentKey: string | number) =>
    requestJson<SymbolCoverageDto>(
      `/api/v1/analytics/coverage/symbol/${encodeURIComponent(String(instrumentKey))}`,
    ),
  analyticsGaps: (filters?: string | AnalyticsGapsFilter) => {
    const params = new URLSearchParams();
    if (typeof filters === "string") {
      if (filters) params.set("status", filters);
    } else if (filters) {
      if (filters.status) params.set("status", filters.status);
      if (filters.severity) params.set("severity", filters.severity);
      if (filters.gap_kind) params.set("gap_kind", filters.gap_kind);
      if (filters.symbol) params.set("symbol", filters.symbol);
      if (filters.from) params.set("from", filters.from);
      if (filters.to) params.set("to", filters.to);
    }
    const qs = params.toString();
    return requestJson<AnalyticsGapDto[]>(qs ? `/api/v1/analytics/gaps?${qs}` : "/api/v1/analytics/gaps");
  },
  triggerGapBackfill: (gapId: string) =>
    requestJson<GapBackfillAckDto>(
      `/api/v1/analytics/gaps/${encodeURIComponent(gapId)}/backfill`,
      { method: "POST" },
    ),
  analyticsBackfillAll: () =>
    requestJson<BackfillAllAckDto>("/api/v1/analytics/gaps/backfill-all", {
      method: "POST",
    }),
  analyticsOptionChainHealth: () =>
    requestJson<OptionChainHealthDto[]>("/api/v1/analytics/option-chain-health"),
  analyticsReadiness: () => requestJson<ReadinessGatesResponseDto>("/api/v1/analytics/readiness"),
  recomputeAnalyticsReadiness: () =>
    requestJson<ReadinessGatesResponseDto>("/api/v1/analytics/readiness/recompute", {
      method: "POST",
    }),
  analyticsScan: () =>
    requestJson<ScanAckDto>("/api/v1/analytics/scan", {
      method: "POST",
    }),
  analyticsIntegrityRestore: () =>
    requestJson<IntegrityRestoreAckDto>("/api/v1/analytics/integrity/restore", {
      method: "POST",
    }),
  analyticsFeedQuality: () => requestJson<FeedQualityDto[]>("/api/v1/analytics/feed-quality"),
  analyticsStorageHealth: () => requestJson<StorageHealthDto>("/api/v1/analytics/storage-health"),
  analyticsRulesReadinessMatrix: () =>
    requestJson<RulesReadinessMatrixDto>("/api/v1/analytics/rules-readiness-matrix"),
  exportAnalyticsReport: (req: "json" | "csv" | ExportAnalyticsReportOptions) =>
    requestJson<AnalyticsExportReportDto>("/api/v1/analytics/export-report", {
      method: "POST",
      body: JSON.stringify(typeof req === "string" ? { format: req } : req),
    }),
  analyticsWsLaneHealth: () =>
    requestJson<WsLaneHealthRowDto[]>("/api/v1/analytics/ws-lane-health"),
  brokerWsLanes: () => requestJson<WsLanesStatusDto>("/api/v1/brokers/ws-lanes"),
  rebalanceBrokerWsLanes: (fyersPlanTier: "STANDARD" | "PRIME") =>
    requestJson<RebalanceWsLanesAckDto>("/api/v1/brokers/ws-lanes/rebalance", {
      method: "POST",
      body: JSON.stringify({ fyers_plan_tier: fyersPlanTier }),
    }),
  storageTieringBreakdown: () =>
    requestJson<StorageTieringBreakdownDto>("/api/v1/storage/tiering-breakdown"),

  // Core platform endpoints
  listItems: (page = 1, perPage = 20) =>
    requestJson<ItemPageDto>(`/api/v1/items?page=${page}&per_page=${perPage}`),
  createItem: (payload: CreateItemRequest) =>
    requestJson<ItemDto>("/api/v1/items", { method: "POST", body: JSON.stringify(payload) }),
  updateItem: (id: string, payload: CreateItemRequest) =>
    requestJson<ItemDto>(`/api/v1/items/${encodeURIComponent(id)}`, {
      method: "PUT",
      body: JSON.stringify(payload),
    }),
  deleteItem: (id: string) =>
    requestJson<void>(`/api/v1/items/${encodeURIComponent(id)}`, { method: "DELETE" }),
  exportItems: async (format: "csv" | "json" | "ndjson") => {
    const res = await fetch(`/api/v1/items/export?format=${format}`, { credentials: "include" });
    trackResponseHeaders(res);
    if (!res.ok) {
      throw new Error(`Export failed (${res.status})`);
    }
    const blob = await res.blob();
    const disp = res.headers.get("content-disposition") ?? "";
    const match = disp.match(/filename="?([^";]+)"?/i);
    const filename = match?.[1] ?? `items.${format}`;
    const exportedRows = Number(res.headers.get("x-exported-rows") ?? "0");
    return { blob, filename, exportedRows };
  },
  listAudit: (limit = 25) => requestJson<AuditEntryDto[]>(`/api/v1/audit?limit=${limit}`),
  listTrash: (limit = 25) => requestJson<TrashRecordDto[]>(`/api/v1/trash?limit=${limit}`),
  restoreTrash: (id: string) =>
    requestJson<RestoreTrashResponse>(`/api/v1/trash/${encodeURIComponent(id)}/restore`, {
      method: "POST",
    }),
  listJobs: () => requestJson<JobDto[]>("/api/v1/jobs"),
  createJob: (payload: CreateJobRequest) =>
    requestJson<JobDto>("/api/v1/jobs", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  cancelJob: (id: string) =>
    requestJson<JobCancelResponse>(`/api/v1/jobs/${encodeURIComponent(id)}/cancel`, {
      method: "POST",
    }),
  listJobRuns: (id: string) =>
    requestJson<JobRunDto[]>(`/api/v1/jobs/${encodeURIComponent(id)}/runs`),
  listBlobs: () => requestJson<BlobListDto>("/api/v1/blobs"),
  uploadBlob: (key: string, contentBase64: string) =>
    requestJson<BlobObjectDto>("/api/v1/blobs", {
      method: "POST",
      body: JSON.stringify({ key, content_base64: contentBase64 } satisfies PutBlobRequest),
    }),
  getBlob: (key: string) =>
    requestJson<BlobObjectDto>(`/api/v1/blobs/${encodeBlobKeyPath(key)}`),
  deleteBlob: (key: string) =>
    requestJson<void>(`/api/v1/blobs/${encodeBlobKeyPath(key)}`, { method: "DELETE" }),
  listModels: () => requestJson<ModelsResponse>("/ml/api/v1/models"),
  embed: (text: string, model?: string) =>
    requestJson<EmbedResponse>("/ml/api/v1/embed", {
      method: "POST",
      body: JSON.stringify({ text, model }),
    }),
  similarity: (a: number[], b: number[]) =>
    requestJson<SimilarityResponse>("/ml/api/v1/similarity", {
      method: "POST",
      body: JSON.stringify({ a, b }),
    }),
  openApi: (path: "/openapi.json" | "/openapi/ml.json") =>
    requestJson<Record<string, unknown>>(path),
  metricsText: async (): Promise<string> => {
    const res = await fetch("/metrics", { credentials: "include" });
    if (!res.ok) {
      throw new Error(`Failed to fetch metrics (${res.status})`);
    }
    return res.text();
  },
  studioStatus: () => requestJson<StudioStatus>("/studio-api/api/v1/studio/status"),
  studioDoctor: () => requestJson<StudioDoctorDto>("/studio-api/api/v1/studio/doctor"),
  studioBlueprints: () => requestJson<BlueprintDto[]>("/studio-api/api/v1/studio/blueprints"),
  studioDraftSpec: (prompt: string) =>
    requestJson<SpecDraftResponse>("/studio-api/api/v1/studio/specs/draft", {
      method: "POST",
      timeoutMs: 130_000,
      body: JSON.stringify({ prompt }),
    }),
  studioPreviewSpec: (yaml: string, layers: string[] = []) =>
    requestJson<SpecPreviewResponse>("/studio-api/api/v1/studio/specs/preview", {
      method: "POST",
      body: JSON.stringify({ yaml, layers }),
    }),
  studioApplySpec: (yaml: string, saveSpecFile = true, layers: string[] = []) =>
    requestJson<SpecApplyResponse>("/studio-api/api/v1/studio/specs/apply", {
      method: "POST",
      body: JSON.stringify({ yaml, save_spec_file: saveSpecFile, layers }),
    }),
  studioUncompileSpec: (yaml: string) =>
    requestJson<SpecApplyResponse>("/studio-api/api/v1/studio/specs/uncompile", {
      method: "POST",
      body: JSON.stringify({ yaml, save_spec_file: false, layers: [] }),
    }),
  studioTimeMachine: () => requestJson<TimeMachineDto>("/studio-api/api/v1/studio/timemachine"),
  studioIncidents: () =>
    requestJson<IncidentsResponse>("/studio-api/api/v1/studio/health/incidents"),
  studioSelfHeal: (action: string, targetId?: string) =>
    requestJson<SelfHealResponse>("/studio-api/api/v1/studio/self-heal", {
      method: "POST",
      body: JSON.stringify({ action, target_id: targetId }),
    }),
  studioIntegrations: () =>
    requestJson<IntegrationsDto>("/studio-api/api/v1/studio/integrations"),

  // Phase 5 Control Plane: Broker Hub
  listBrokerCards: () => requestJson<BrokersListResponseDto>("/api/v1/brokers"),
  brokerCatalog: () => requestJson<BrokerCatalogResponseDto>("/api/v1/brokers/catalog"),
  verifyEgressIp: () => requestJson<EgressIpCheckResponseDto>("/api/v1/brokers/egress-ip/verify"),
  brokerAuditEvents: (limit = 25, offset = 0) =>
    requestJson<{ events: BrokerAuditEventItemDto[]; limit: number; offset: number }>(
      `/api/v1/brokers/audit-events?limit=${limit}&offset=${offset}`,
    ),
  brokerProbeHistory: (brokerId: string, limit = 10, offset = 0) =>
    requestJson<{
      broker_account_id: string;
      provider_slug: string;
      history: BrokerProbeReportResponseDto[];
      limit: number;
      offset: number;
    }>(
      `/api/v1/brokers/${encodeURIComponent(brokerId)}/probe-history?limit=${limit}&offset=${offset}`,
    ),
  previewBrokerTotp: (totpSeed: string) =>
    requestJson<TotpPreviewResponseDto>("/api/v1/brokers/totp-preview", {
      method: "POST",
      body: JSON.stringify({ totp_seed: totpSeed }),
    }),
  dryRunBrokerCredentials: (brokerId: string, fields: Record<string, string>) =>
    requestJson<BrokerDryRunResponseDto>(
      `/api/v1/brokers/${encodeURIComponent(brokerId)}/dry-run`,
      {
        method: "POST",
        body: JSON.stringify({ fields }),
      },
    ),
  putBrokerCredentials: (
    brokerId: string,
    fields: Record<string, string>,
    isRotation: boolean,
    phoneCode: string,
  ) =>
    requestJson<BrokerCredentialsUpdatedDto>(
      `/api/v1/brokers/${encodeURIComponent(brokerId)}/credentials`,
      {
        method: "PUT",
        headers: { "x-totp-code": phoneCode },
        body: JSON.stringify({ fields, is_rotation: isRotation }),
      },
    ),
  deleteBrokerCredentials: (brokerId: string, phoneCode: string) =>
    requestJson<{ broker_account_id: string; provider_slug: string; wiped: boolean }>(
      `/api/v1/brokers/${encodeURIComponent(brokerId)}/credentials`,
      {
        method: "DELETE",
        headers: { "x-totp-code": phoneCode },
      },
    ),
  initiateBrokerSession: (brokerId: string) =>
    requestJson<BrokerOAuthInitiationDto>(
      `/api/v1/brokers/${encodeURIComponent(brokerId)}/oauth/initiate`,
      { method: "POST" },
    ),
  completeManualBrokerSession: (brokerId: string, pastedRedirectOrCode: string) =>
    requestJson<BrokerOAuthCompletionDto>(
      `/api/v1/brokers/${encodeURIComponent(brokerId)}/oauth/complete-manual`,
      {
        method: "POST",
        body: JSON.stringify({ pasted_redirect_or_code: pastedRedirectOrCode }),
      },
    ),
  probeBroker: (brokerId: string) =>
    requestJson<BrokerProbeReportResponseDto>(
      `/api/v1/brokers/${encodeURIComponent(brokerId)}/probe`,
      { method: "POST" },
    ),
  setBrokerExecutionMode: (brokerId: string, executionMode: string, phoneCode: string) =>
    requestJson<BrokerExecutionModeUpdatedDto>(
      `/api/v1/brokers/${encodeURIComponent(brokerId)}/execution-mode`,
      {
        method: "POST",
        headers: { "x-totp-code": phoneCode },
        body: JSON.stringify({ execution_mode: executionMode }),
      },
    ),
  refreshBrokerFunds: (brokerId: string) =>
    requestJson<{
      broker_account_id: string;
      provider_slug: string;
      available_cash_paise: number;
      collateral_margin_paise: number;
      refreshed_at: string;
    }>(`/api/v1/brokers/${encodeURIComponent(brokerId)}/refresh-funds`, { method: "POST" }),
  syncBrokerSymbols: (brokerId: string) =>
    requestJson<{
      broker_account_id: string;
      provider_slug: string;
      symbols_synced: number;
      synced_at: string;
    }>(`/api/v1/brokers/${encodeURIComponent(brokerId)}/sync-symbols`, { method: "POST" }),
  toggleBrokerBackfillPause: (brokerId: string, paused: boolean) =>
    requestJson<{ broker_account_id: string; provider_slug: string; backfill_paused: boolean }>(
      `/api/v1/brokers/${encodeURIComponent(brokerId)}/backfill-pause`,
      {
        method: "POST",
        body: JSON.stringify({ paused }),
      },
    ),

  // Phase 5 Control Plane: Logs & Monitor
  monitorHealth: () => requestJson<MonitorHealthResponseDto>("/api/v1/monitor/health"),
  monitorLogs: (
    params: {
      service?: string;
      level?: string;
      trace_id?: string;
      q?: string;
      since?: string;
      limit?: number;
    } = {},
  ) => {
    const q = new URLSearchParams();
    if (params.service) q.set("service", params.service);
    if (params.level) q.set("level", params.level);
    if (params.trace_id) q.set("trace_id", params.trace_id);
    if (params.q) q.set("q", params.q);
    if (params.since) q.set("since", params.since);
    if (params.limit !== undefined) q.set("limit", String(params.limit));
    const qs = q.toString();
    return requestJson<MonitorLogsResponseDto>(
      qs ? `/api/v1/monitor/logs?${qs}` : "/api/v1/monitor/logs",
    );
  },
  monitorMetricsRange: (queryId: string, window = "1h") =>
    requestJson<MonitorMetricRangeResponseDto>(
      `/api/v1/monitor/metrics/query_range?query_id=${encodeURIComponent(queryId)}&window=${encodeURIComponent(window)}`,
    ),
  monitorTraces: (params: { service?: string; min_duration_ms?: number; limit?: number } = {}) => {
    const q = new URLSearchParams();
    if (params.service) q.set("service", params.service);
    if (params.min_duration_ms !== undefined)
      q.set("min_duration_ms", String(params.min_duration_ms));
    q.set("limit", String(params.limit ?? 25));
    return requestJson<MonitorTraceSearchResponseDto>(`/api/v1/monitor/traces?${q.toString()}`);
  },
  monitorTraceWaterfall: (traceId: string) =>
    requestJson<MonitorTraceWaterfallResponseDto>(
      `/api/v1/monitor/traces/${encodeURIComponent(traceId)}`,
    ),
  monitorAlerts: () => requestJson<MonitorAlertsResponseDto>("/api/v1/monitor/alerts"),
  silenceMonitorAlert: (alertId: string, severity: string, durationMins: number, comment: string) =>
    requestJson<MonitorSilenceCreatedDto>(
      `/api/v1/monitor/alerts/${encodeURIComponent(alertId)}/silence`,
      {
        method: "POST",
        body: JSON.stringify({ severity, duration_mins: durationMins, comment }),
      },
    ),
  monitorStorage: () => requestJson<MonitorStorageBudgetDto>("/api/v1/monitor/storage"),
  trimMonitorStorage: () =>
    requestJson<MonitorStorageTrimResponseDto>("/api/v1/monitor/storage/trim", { method: "POST" }),
  monitorGrafanaStatus: () =>
    requestJson<MonitorGrafanaStatusDto>("/api/v1/monitor/grafana-status"),
  monitorSavedViews: () =>
    requestJson<{ views: MonitorSavedViewDto[] }>("/api/v1/monitor/saved-views").then(
      (r) => r.views ?? [],
    ),
  createMonitorSavedView: (title: string, filterJson: Record<string, unknown>) =>
    requestJson<MonitorSavedViewDto>("/api/v1/monitor/saved-views", {
      method: "POST",
      body: JSON.stringify({ title, filter_json: filterJson }),
    }),
  deleteMonitorSavedView: (viewId: string) =>
    requestJson<{ deleted: boolean; view_id: string }>(
      `/api/v1/monitor/saved-views/${encodeURIComponent(viewId)}`,
      { method: "DELETE" },
    ),
  monitorBookmarks: () =>
    requestJson<{ bookmarks: MonitorBookmarkDto[] }>("/api/v1/monitor/bookmarks").then(
      (r) => r.bookmarks ?? [],
    ),
  createMonitorBookmark: (req: {
    kind: "log_filter" | "trace_id" | "metric_window";
    title: string;
    query_json: Record<string, unknown>;
    note?: string;
  }) =>
    requestJson<MonitorBookmarkDto>("/api/v1/monitor/bookmarks", {
      method: "POST",
      body: JSON.stringify(req),
    }),
  deleteMonitorBookmark: (bookmarkId: string) =>
    requestJson<{ deleted: boolean; bookmark_id: string }>(
      `/api/v1/monitor/bookmarks/${encodeURIComponent(bookmarkId)}`,
      { method: "DELETE" },
    ),
  exportMonitorBundle: async (
    req: { window_mins?: number; services?: string[] } = {},
  ): Promise<MonitorExportBundleResult> => {
    const headers = new Headers({
      "Content-Type": "application/json",
      [IDEMPOTENCY_KEY_HEADER]: generateIdempotencyKey(),
    });
    const csrf = resolveCsrfToken();
    if (csrf) headers.set(CSRF_HEADER, csrf);
    const resp = await fetch("/api/v1/monitor/export-bundle", {
      method: "POST",
      credentials: "same-origin",
      headers,
      body: JSON.stringify({
        window_mins: req.window_mins ?? 30,
        services: req.services ?? [],
      }),
    });
    if (!resp.ok) {
      let body: Partial<ErrorBody> = {};
      try {
        body = (await resp.json()) as Partial<ErrorBody>;
      } catch {
        // non-json error body
      }
      throw new ApiProblemError(body, resp.status);
    }
    const blob = await resp.blob();
    const blake3 = resp.headers.get("x-bundle-blake3") ?? "";
    const disposition = resp.headers.get("content-disposition") ?? "";
    const match = /filename="([^"]+)"/.exec(disposition);
    const filename = match?.[1] ?? "truefill-support-bundle.json";
    return {
      blob,
      filename,
      blake3,
      sizeBytes: blob.size,
    };
  },

  // Phase 5 Search & Inbound Webhook Delivery Audit
  globalSearch: (q: string, limit = 20) =>
    requestJson<{ hits?: GlobalSearchHitDto[] } | GlobalSearchHitDto[]>(
      `/api/v1/search?q=${encodeURIComponent(q)}&limit=${limit}`,
    ).then((r) => (Array.isArray(r) ? r : (r.hits ?? []))),
  inboundWebhookLog: (limit = 25) =>
    requestJson<{ receipts?: InboundWebhookReceiptDto[] } | InboundWebhookReceiptDto[]>(
      `/api/v1/webhooks/inbound-log?limit=${limit}`,
    ).then((r) => (Array.isArray(r) ? r : (r.receipts ?? []))),

  // 02 · Home
  headerSnapshot: () => requestJson<HeaderSnapshotDto>("/api/v1/system/header-snapshot"),
  homeSystemStatus: () => requestJson<HomeSystemStatusDto>("/api/v1/system/status"),
  switchTradingMode: (target_mode: "PAPER" | "LIVE", totp_code?: string, reason?: string) =>
    requestJson<SwitchTradingModeAckDto>("/api/v1/system/mode", {
      method: "POST",
      body: JSON.stringify({ target_mode, totp_code, reason }),
    }),
  portfolioPnl: () => requestJson<PortfolioPnlDto>("/api/v1/portfolio/pnl"),
  portfolioPositions: (limit = 50) =>
    requestJson<PortfolioPositionsPageDto>(`/api/v1/portfolio/positions?limit=${limit}`),
  closePosition: (positionId: string, totp_code?: string, reason?: string) =>
    requestJson<ClosePositionAckDto>(
      `/api/v1/portfolio/positions/${encodeURIComponent(positionId)}/close`,
      { method: "POST", body: JSON.stringify({ totp_code, reason }) },
    ),
  tightenStop: (positionId: string, new_stop_1e4: number, reason?: string) =>
    requestJson<TightenStopAckDto>(
      `/api/v1/portfolio/positions/${encodeURIComponent(positionId)}/tighten-stop`,
      { method: "POST", body: JSON.stringify({ new_stop_1e4, reason }) },
    ),
  tightenRiskLimits: (daily_loss_cap_paise?: number, max_slippage_bps?: number) =>
    requestJson<TightenRiskLimitsAckDto>("/api/v1/home/risk-limits/tighten", {
      method: "POST",
      body: JSON.stringify({ daily_loss_cap_paise, max_slippage_bps }),
    }),
  homeOrders: (mode: "paper" | "live" | "PAPER" | "LIVE", limit = 50) =>
    requestJson<OmsOrdersPageDto>(`/api/v1/oms/${mode.toUpperCase()}/orders?limit=${limit}`),
  cancelOrder: (mode: "PAPER" | "LIVE", orderId: string) =>
    requestJson<CancelOrderAckDto>(
      `/api/v1/oms/${mode}/orders/${encodeURIComponent(orderId)}/cancel`,
      { method: "POST", body: JSON.stringify({}) },
    ),
  brokerBalanceHistory: (days = 7) =>
    requestJson<BrokerBalanceHistoryDto>(`/api/v1/brokers/balance-history?days=${days}`),
  kernelShardStatus: (mode: "PAPER" | "LIVE", shardId = "0") =>
    requestJson<KernelShardStatusDto>(`/api/v1/kernel/${mode}/shards/${shardId}/status`),
  killStatus: () => requestJson<KillLatchStatusDto>("/api/v1/kill/status"),
  rearmPreflight: (scope?: string) =>
    requestJson<RearmPreflightResponseDto>("/api/v1/kill/rearm/preflight", {
      method: "POST",
      body: JSON.stringify({ scope_key: scope ?? "global:all" }),
    }),
  rearmConfirm: (body: {
    rearm_challenge_id: string;
    recon_snapshot_hash_hex: string;
    reason: string;
    resume_mode?: string;
    totp_code?: string;
  }) =>
    requestJson<RearmConfirmResponseDto>("/api/v1/kill/rearm/confirm", {
      method: "POST",
      body: JSON.stringify(body),
    }),
  top20Queue: () => requestJson<Top20QueueRespDto>("/api/v1/allocation/top20-queue"),
  premarketPlan: () => requestJson<PremarketPlanRespDto>("/api/v1/risk/premarket-plan"),
  savedViews: () => requestJson<UiSavedViewDto[]>("/api/v1/ui/saved-views"),

  // Daily Tasks & Storage Command Center (06.1–06.9)
  jobsChecklist: () => requestJson<DailyChecklistResponseDto>("/api/v1/jobs/checklist"),
  jobsHistory: (limit = 30) =>
    requestJson<JobRunHistoryResponseDto>(
      `/api/v1/jobs/history?limit=${encodeURIComponent(String(limit))}`,
    ),
  jobLogs: (jobId: string, tail = 100, level?: string) => {
    const qs = new URLSearchParams({ tail: String(tail) });
    if (level && level !== "ALL") qs.set("level", level);
    return requestJson<JobLogsTailDto>(
      `/api/v1/jobs/${encodeURIComponent(jobId)}/logs?${qs.toString()}`,
    );
  },
  pauseJob: (jobId: string) =>
    requestJson<JobControlAckDto>(`/api/v1/jobs/${encodeURIComponent(jobId)}/pause`, {
      method: "POST",
    }),
  resumeJob: (jobId: string) =>
    requestJson<JobControlAckDto>(`/api/v1/jobs/${encodeURIComponent(jobId)}/resume`, {
      method: "POST",
    }),
  triggerJob: (jobId: string) =>
    requestJson<JobControlAckDto>(`/api/v1/jobs/${encodeURIComponent(jobId)}/trigger`, {
      method: "POST",
    }),
  latestDagRun: () => requestJson<DagRunGraphDto>("/api/v1/jobs/dags/latest"),
  dagRunById: (dagRunId: string) =>
    requestJson<DagRunGraphDto>(`/api/v1/jobs/dags/${encodeURIComponent(dagRunId)}`),
  cancelDagRun: (dagRunId: string, reason = "Operator requested cancel") =>
    requestJson<DagCancelAckDto>(`/api/v1/jobs/dags/${encodeURIComponent(dagRunId)}/cancel`, {
      method: "POST",
      body: JSON.stringify({ reason }),
    }),
  reconnectJobRunner: () =>
    requestJson<RunnerReconnectAckDto>("/api/v1/jobs/runner/reconnect", {
      method: "POST",
    }),
  listDailyTasksDlq: () => requestJson<DailyTasksDlqItemDto[]>("/api/v1/jobs/dlq"),
  replayDailyTasksDlq: (dlqId: string, preserveCheckpoint = true) =>
    requestJson<DailyTasksDlqReplayAckDto>(
      `/api/v1/jobs/dlq/${encodeURIComponent(dlqId)}/replay`,
      {
        method: "POST",
        body: JSON.stringify({ preserve_checkpoint: preserveCheckpoint }),
      },
    ),
  dailyHostStorage: () =>
    requestJson<DailyHostStorageStatusDto>("/api/v1/system/host-storage"),
  dailyStorageTiering: () =>
    requestJson<DailyStorageTieringDto>("/api/v1/storage/tiering-breakdown"),
  storageCleanupPreview: () =>
    requestJson<StorageCleanupPreviewDto>("/api/v1/storage/cleanup/preview"),
  storageCleanupExecute: (payload: {
    clear_raw_buffer: boolean;
    clear_losing_trials: boolean;
    age_tier_b_unpinned: boolean;
  }) =>
    requestJson<StorageCleanupExecuteAckDto>("/api/v1/storage/cleanup/execute", {
      method: "POST",
      body: JSON.stringify(payload),
    }),
  updateStorageRetention: (bronzeRetentionDays: 7 | 14 | 30, searchCacheCapGib: number) =>
    requestJson<StorageRetentionAckDto>("/api/v1/storage/retention", {
      method: "PUT",
      body: JSON.stringify({
        bronze_retention_days: bronzeRetentionDays,
        search_cache_cap_gib: searchCacheCapGib,
      }),
    }),
  listStoragePins: () => requestJson<SnapshotPinDto[]>("/api/v1/storage/pins"),
  createStoragePin: (label: string, scope: string, protectedBytes = 250_000_000) =>
    requestJson<SnapshotPinDto>("/api/v1/storage/pins", {
      method: "POST",
      body: JSON.stringify({ label, scope, protected_bytes: protectedBytes }),
    }),
  deleteStoragePin: (pinId: string) =>
    requestJson<{ deleted: boolean; pin_id: string }>(
      `/api/v1/storage/pins/${encodeURIComponent(pinId)}`,
      { method: "DELETE" },
    ),
  autonomousRulesLedger: () =>
    requestJson<AutonomousRulesLedgerRespDto>("/api/v1/rules/autonomous-ledger"),
  approveAutonomousRule: (entryId: string, totpCode: string) =>
    requestJson<RuleReviewAckDto>(
      `/api/v1/rules/autonomous-ledger/${encodeURIComponent(entryId)}/approve`,
      {
        method: "POST",
        headers: { "X-TrueFill-TOTP": totpCode },
      },
    ),
  rejectAutonomousRule: (entryId: string, reason: string) =>
    requestJson<RuleReviewAckDto>(
      `/api/v1/rules/autonomous-ledger/${encodeURIComponent(entryId)}/reject`,
      {
        method: "POST",
        body: JSON.stringify({ reason }),
      },
    ),
  rulesUpdaterRuns: () => requestJson<RuleUpdaterRunDto[]>("/api/v1/rules/updater-runs"),
  triggerRulesSync: () =>
    requestJson<{ synced_at: string; status: string }>("/api/v1/rules/sync", {
      method: "POST",
    }),
  computeSelfTest: () =>
    requestJson<ComputeSelfTestRunDto>("/api/v1/compute/self-test", {
      method: "POST",
    }),

  // View 8 · AI & Market Mood (`/ml-autofactory`, Paper 09.1–09.9)
  listAllMlModels: () => requestJson<AllMlModelsResp>("/api/v1/ml/models"),
  getStrategyMlModels: (strategyId: string) =>
    requestJson<{ strategy_id: string; models: MlModelScorecard[] }>(
      `/api/v1/ml/models/${encodeURIComponent(strategyId)}`,
    ),
  getMlDrift: (modelHash: string) =>
    requestJson<MlDriftResp>(`/api/v1/ml/drift/${encodeURIComponent(modelHash)}`),
  clearMlFallback: (modelHash: string, totpCode: string, reason: string) =>
    requestJson<ClearFallbackAck>(
      `/api/v1/ml/models/${encodeURIComponent(modelHash)}/clear-fallback`,
      {
        method: "POST",
        headers: { "x-totp-code": totpCode },
        body: JSON.stringify({ reason }),
      },
    ),
  retryMlHealthCheck: (modelHash: string) =>
    requestJson<MlHealthCheckResp>(
      `/api/v1/ml/models/${encodeURIComponent(modelHash)}/health-check`,
      { method: "POST" },
    ),
  rollbackMlModel: (modelHash: string, targetVersion: string, reason: string) =>
    requestJson<ModelRollbackResp>(
      `/api/v1/ml/models/${encodeURIComponent(modelHash)}/rollback`,
      {
        method: "POST",
        body: JSON.stringify({ target_version: targetVersion, reason }),
      },
    ),
  getRegimeCurrent: () => requestJson<CurrentRegimeResp>("/api/v1/regime/current"),
  getRegimeAffinityMatrix: () =>
    requestJson<RegimeAffinityMatrixResp>("/api/v1/regime/affinity-matrix"),
  getRegimeAllocations: () =>
    requestJson<RegimeAllocationsResp>("/api/v1/regime/allocations"),
  getAutoFactoryStatus: () =>
    requestJson<AutoFactoryStatusResp>("/api/v1/autofactory/status"),
  getAutoFactoryShadowSlots: (status?: string) =>
    requestJson<ShadowSlotItem[]>(
      status
        ? `/api/v1/autofactory/shadow-slots?status=${encodeURIComponent(status)}`
        : "/api/v1/autofactory/shadow-slots",
    ),
  getAutoFactoryFunnel: (campaignId: string) =>
    requestJson<AutoFactoryFunnelResp>(
      `/api/v1/autofactory/campaigns/${encodeURIComponent(campaignId)}/funnel`,
    ),
  toggleAutoFactory: (autonomyEnabled: boolean, reason?: string) =>
    requestJson<AutoFactoryToggleResp>("/api/v1/autofactory/toggle", {
      method: "POST",
      body: JSON.stringify({ autonomy_enabled: autonomyEnabled, reason }),
    }),
  patchAutoFactoryConfig: (patch: Partial<AutoFactoryConfig>) =>
    requestJson<AutoFactoryConfig>("/api/v1/autofactory/config", {
      method: "PATCH",
      body: JSON.stringify(patch),
    }),
  getRlClosedLoopStatus: () =>
    requestJson<RlClosedLoopStatusResp>("/api/v1/rl/closed-loop/status"),
  getRlOpeEvaluations: (params?: {
    algorithm?: string;
    passed_only?: boolean;
    limit?: number;
    offset?: number;
  }) => {
    const q = new URLSearchParams();
    if (params?.algorithm) q.set("algorithm", params.algorithm);
    if (params?.passed_only !== undefined) q.set("passed_only", String(params.passed_only));
    if (params?.limit !== undefined) q.set("limit", String(params.limit));
    if (params?.offset !== undefined) q.set("offset", String(params.offset));
    const qs = q.toString();
    return requestJson<RlOpeEvaluationsResp>(
      qs ? `/api/v1/rl/ope-evaluations?${qs}` : "/api/v1/rl/ope-evaluations",
    );
  },
  getRlFeedbackDirectives: (params?: {
    target_component?: string;
    limit?: number;
    offset?: number;
  }) => {
    const q = new URLSearchParams();
    if (params?.target_component) q.set("target_component", params.target_component);
    if (params?.limit !== undefined) q.set("limit", String(params.limit));
    if (params?.offset !== undefined) q.set("offset", String(params.offset));
    const qs = q.toString();
    return requestJson<RlFeedbackDirectivesResp>(
      qs ? `/api/v1/rl/feedback-directives?${qs}` : "/api/v1/rl/feedback-directives",
    );
  },
  rollbackRlPolicy: (policyId: string, reason: string) =>
    requestJson<RlRollbackResp>(
      `/api/v1/rl/rollback/${encodeURIComponent(policyId)}`,
      {
        method: "POST",
        body: JSON.stringify({ reason }),
      },
    ),
  getComputeStatus: () => requestJson<ComputeStatusResp>("/api/v1/system/compute/status"),
  runComputeSelfTest: (reAutotune = false) =>
    requestJson<ComputeParityRunDto>("/api/v1/system/compute/self-test", {
      method: "POST",
      body: JSON.stringify({ re_autotune: reAutotune }),
    }),
  getChaosScorecards: () =>
    requestJson<ChaosScorecardsListDto>("/api/v1/chaos/scorecards"),
  getAiEngineConfig: () =>
    requestJson<LocalAiEngineConfigDto>("/api/v1/system/ai-engine"),
  probeAiEngine: (preset?: string, baseUrl?: string) =>
    requestJson<ProbeAiEngineRespDto>("/api/v1/system/ai-engine/probe", {
      method: "POST",
      body: JSON.stringify({ preset, base_url: baseUrl }),
    }),
  updateAiEngineConfig: (req: UpdateAiEngineReqDto) =>
    requestJson<LocalAiEngineConfigDto>("/api/v1/system/ai-engine", {
      method: "PUT",
      body: JSON.stringify(req),
    }),

  // View 14 · This Machine & Backup (`/machine`, Paper 14.1–14.10)
  getHostProfile: () => requestJson<HostRuntimeProfileDto>("/api/v1/host/profile"),
  detectHostProfile: (req: {
    simulate_cloud_linux?: boolean;
    simulate_low_ram_gb?: number;
    simulate_empty_first_run?: boolean;
  } = {}) =>
    requestJson<HostRuntimeProfileDto>("/api/v1/host/detect", {
      method: "POST",
      body: JSON.stringify(req),
    }),
  getHostStorageProfiles: () =>
    requestJson<HostStorageProfilesRespDto>("/api/v1/host/storage-profiles"),
  exportPortableBackup: (
    req: {
      passphrase: string;
      include_lakehouse?: boolean;
      include_audit_logs?: boolean;
      include_vault_snapshot?: boolean;
      label?: string;
    },
    totpCode: string,
  ) =>
    requestJson<PortableExportRespDto>("/api/v1/host/portable/export", {
      method: "POST",
      headers: { "X-TOTP-Code": totpCode },
      body: JSON.stringify(req),
    }),
  importPortableBackup: (
    req: {
      bundle_relative_path: string;
      passphrase: string;
      confirm_takeover?: boolean;
    },
    totpCode: string,
  ) =>
    requestJson<PortableImportRespDto>("/api/v1/host/portable/import", {
      method: "POST",
      headers: { "X-TOTP-Code": totpCode },
      body: JSON.stringify(req),
    }),
  takeoverHostSessionLock: (
    req: { reason: string; confirm_previous_machine_off: boolean },
    totpCode: string,
  ) =>
    requestJson<HostSessionLockDto>("/api/v1/host/session-lock/takeover", {
      method: "POST",
      headers: { "X-TOTP-Code": totpCode },
      body: JSON.stringify(req),
    }),
  migrateOffCloudRemote: (
    remoteId: string,
    req: { destination_label: string; disconnect_after_verify: boolean },
    totpCode: string,
  ) =>
    requestJson<MigrateOffRemoteRespDto>(
      `/api/v1/storage/remotes/${encodeURIComponent(remoteId)}/migrate-off`,
      {
        method: "POST",
        headers: { "X-TOTP-Code": totpCode },
        body: JSON.stringify(req),
      },
    ),
  verifyVaultBackup: (bundleRelativePath?: string) =>
    requestJson<VaultVerifyRespDto>("/api/v1/storage/vault/verify", {
      method: "POST",
      body: JSON.stringify({ bundle_relative_path: bundleRelativePath }),
    }),
  listRestoreDrills: (limit = 20) =>
    requestJson<RestoreDrillsListDto>(`/api/v1/storage/restore-drills?limit=${limit}`),
  runRestoreDrill: (simulateTamper = false) =>
    requestJson<RestoreDrillRecordDto>("/api/v1/storage/restore-drills/run", {
      method: "POST",
      body: JSON.stringify({ simulate_tamper: simulateTamper }),
    }),

  // Risk & Rules (05.1–05.9, 19.7)
  rmsOverview: () => requestJson<RiskRulesOverviewDto>("/api/v1/rms/overview"),
  rmsAccountMargin: (brokerId: string) =>
    requestJson<MarginSnapshotDto>(
      `/api/v1/rms/accounts/${encodeURIComponent(brokerId)}/margin`,
    ),
  rmsAccountStress: (brokerId: string) =>
    requestJson<StressMatrixDto>(
      `/api/v1/rms/accounts/${encodeURIComponent(brokerId)}/stress`,
    ),
  rmsWhatIfMargin: (body: WhatIfMarginReqDto) =>
    requestJson<WhatIfMarginDto>("/api/v1/rms/what-if/margin", {
      method: "POST",
      body: JSON.stringify(body),
    }),
  rmsUpdateProfile: (
    level: string,
    targetKey: string,
    body: RmsLimitProfileUpdateReqDto,
    totpCode?: string,
  ) =>
    requestJson<RmsLimitProfileDto>(
      `/api/v1/rms/profiles/${encodeURIComponent(level)}/${encodeURIComponent(targetKey)}`,
      {
        method: "PUT",
        headers: totpCode ? { "X-TOTP-Code": totpCode } : undefined,
        body: JSON.stringify(body),
      },
    ),
  policyActive: () => requestJson<PolicySnapshotDto>("/api/v1/policies/active"),
  policyRuntimeState: () =>
    requestJson<PolicyRuntimeStateDto>("/api/v1/policies/runtime-state"),
  policyDryRun: (body: PolicyDryRunReqDto) =>
    requestJson<PolicyDryRunRespDto>("/api/v1/policies/dry-run", {
      method: "POST",
      body: JSON.stringify(body),
    }),
  policyActivate: (body: PolicyActivateReqDto, totpCode?: string) =>
    requestJson<PolicyActivateRespDto>("/api/v1/policies/activate", {
      method: "POST",
      headers: totpCode ? { "X-TOTP-Code": totpCode } : undefined,
      body: JSON.stringify(body),
    }),
  policyHistory: () =>
    requestJson<PolicyHistoryRespDto>("/api/v1/policies/history"),
  rulesAsOf: (params: {
    exchange: string;
    segment: string;
    symbol?: string;
    eff_ts?: string;
    know_ts?: string;
  }) => {
    const qs = new URLSearchParams({
      exchange: params.exchange,
      segment: params.segment,
    });
    if (params.symbol) qs.set("symbol", params.symbol);
    if (params.eff_ts) qs.set("eff_ts", params.eff_ts);
    if (params.know_ts) qs.set("know_ts", params.know_ts);
    return requestJson<RulesAsOfRespDto>(`/api/v1/rules/as-of?${qs.toString()}`);
  },
  rulesSession: (exchange = "NSE", segment = "FNO") =>
    requestJson<RulesSessionRespDto>(
      `/api/v1/rules/session?exchange=${encodeURIComponent(exchange)}&segment=${encodeURIComponent(segment)}`,
    ),
  rulesHistory: () => requestJson<RulesHistoryEntryDto[]>("/api/v1/rules/history"),
  rulesCreateOverride: (body: RuleOverrideReqDto, totpCode: string) =>
    requestJson<RuleOverrideAckDto>("/api/v1/rules/overrides", {
      method: "POST",
      headers: { "X-TOTP-Code": totpCode },
      body: JSON.stringify(body),
    }),
  rulesApproveStaged: (eventId: string, reason: string, totpCode: string) =>
    requestJson<RuleStageReviewAckDto>(
      `/api/v1/rules/staged/${encodeURIComponent(eventId)}/approve`,
      {
        method: "POST",
        headers: { "X-TOTP-Code": totpCode },
        body: JSON.stringify({ reason }),
      },
    ),
  rulesRejectStaged: (eventId: string, reason: string) =>
    requestJson<RuleStageReviewAckDto>(
      `/api/v1/rules/staged/${encodeURIComponent(eventId)}/reject`,
      {
        method: "POST",
        body: JSON.stringify({ reason }),
      },
    ),
  rulesContiguousWindows: () =>
    requestJson<ContiguousWindowsRespDto>("/api/v1/rules/contiguous-windows"),
  riskRefreshPremarketPlan: () =>
    requestJson<PremarketPlanRespDto>("/api/v1/risk/premarket-plan/refresh", {
      method: "POST",
    }),
  riskShortMargins: () =>
    requestJson<ShortMarginAuditsRespDto>("/api/v1/risk/short-margins"),
  riskRateLimits: () =>
    requestJson<GovernorAuditRespDto>("/api/v1/risk/rate-limits"),
  allocationTop20Queue: () =>
    requestJson<Top20QueueRespDto>("/api/v1/allocation/top20-queue"),
  omsExecutionProtection: () =>
    requestJson<ExecutionProtectionSummaryDto>("/api/v1/oms/execution-protection"),
  omsIncidents: () =>
    requestJson<OmsIncidentDto[]>("/api/v1/oms/incidents"),
  // Approvals & Alerts (Paper 04.1-04.9 + 19.2)
  actionCenterOverview: () =>
    requestJson<Record<string, unknown>>("/api/v1/action-center/overview"),
  listOmsApprovals: (mode: "LIVE" | "PAPER") =>
    requestJson<Array<Record<string, unknown>>>(`/api/v1/oms/${mode}/approvals`),
  decideOmsApproval: (
    mode: "LIVE" | "PAPER",
    orderId: string,
    payload: {
      approve?: boolean;
      decision?: "APPROVE" | "REJECT";
      override_qty?: number;
      reason?: string;
      totp_code?: string;
    },
    phoneCode?: string,
    idempotencyKey?: string,
  ) =>
    requestJson<{
      order_id: string;
      mode: string;
      status: string;
      reduced: boolean;
      approved_qty: number;
      freshness_verified: boolean;
    }>(`/api/v1/oms/${mode}/approvals/${encodeURIComponent(orderId)}/decide`, {
      method: "POST",
      headers: {
        "x-idempotency-key":
          idempotencyKey ??
          (typeof crypto !== "undefined" && crypto.randomUUID
            ? crypto.randomUUID()
            : `ac-${orderId}-${Date.now()}`),
        ...(phoneCode ? { "x-totp-code": phoneCode } : {}),
      },
      body: JSON.stringify(payload),
    }),
  recheckOmsApproval: (mode: "LIVE" | "PAPER", orderId: string) =>
    requestJson<Record<string, unknown>>(
      `/api/v1/oms/${mode}/approvals/${encodeURIComponent(orderId)}/recheck`,
      {
        method: "POST",
        headers: {
          "x-idempotency-key":
            typeof crypto !== "undefined" && crypto.randomUUID
              ? crypto.randomUUID()
              : `recheck-${orderId}-${Date.now()}`,
        },
      },
    ),
  dismissOmsApproval: (mode: "LIVE" | "PAPER", orderId: string) =>
    requestJson<Record<string, unknown>>(
      `/api/v1/oms/${mode}/approvals/${encodeURIComponent(orderId)}/dismiss`,
      {
        method: "POST",
        headers: {
          "x-idempotency-key":
            typeof crypto !== "undefined" && crypto.randomUUID
              ? crypto.randomUUID()
              : `dismiss-${orderId}-${Date.now()}`,
        },
      },
    ),
  refreshBrokerBalance: () =>
    requestJson<{ refreshed: boolean; broker_capital_age_secs: number; refreshed_at: string }>(
      "/api/v1/oms/approvals/refresh-broker-balance",
      { method: "POST" },
    ),
  actionCenterAuditHistory: (params: { outcome?: string; limit?: number; offset?: number } = {}) => {
    const q = new URLSearchParams();
    if (params.outcome && params.outcome !== "ALL") q.set("outcome", params.outcome);
    if (params.limit) q.set("limit", String(params.limit));
    if (params.offset) q.set("offset", String(params.offset));
    const qs = q.toString();
    return requestJson<Record<string, unknown>>(
      qs ? `/api/v1/action-center/audit-history?${qs}` : "/api/v1/action-center/audit-history",
    );
  },
  listNotifications: (params: { category?: string; unackedOnly?: boolean; limit?: number } = {}) => {
    const q = new URLSearchParams();
    if (params.category && params.category !== "ALL") q.set("category", params.category);
    if (params.unackedOnly) q.set("unacked_only", "true");
    if (params.limit) q.set("limit", String(params.limit));
    const qs = q.toString();
    return requestJson<Record<string, unknown>>(
      qs ? `/api/v1/notifications?${qs}` : "/api/v1/notifications",
    );
  },
  ackNotification: (notifId: string) =>
    requestJson<{ notif_id: string; acked: boolean }>(
      `/api/v1/notifications/${encodeURIComponent(notifId)}/ack`,
      { method: "POST" },
    ),
  ackAllNotifications: () =>
    requestJson<{ acked_count: number }>("/api/v1/notifications/ack-all", { method: "POST" }),
  muteNotification: (notifId: string, muted: boolean) =>
    requestJson<Record<string, unknown>>(
      `/api/v1/notifications/${encodeURIComponent(notifId)}/mute`,
      { method: "PATCH", body: JSON.stringify({ muted }) },
    ),
  notificationChannels: () =>
    requestJson<Record<string, unknown>>("/api/v1/notifications/channels"),
  updateNotificationRoutes: (rules: Array<Record<string, unknown>>) =>
    requestJson<Record<string, unknown>>("/api/v1/notifications/routes", {
      method: "PUT",
      body: JSON.stringify({ rules }),
    }),
  registerPushSubscription: (payload: {
    device_label: string;
    endpoint_url: string;
    p256dh_key: string;
    auth_secret: string;
  }) =>
    requestJson<{ subscription_id: string; device_label: string; active: boolean }>(
      "/api/v1/notifications/push-subscriptions",
      { method: "POST", body: JSON.stringify(payload) },
    ),
  testNotificationFailover: () =>
    requestJson<{
      notif_id: string;
      winning_channel?: string | null;
      channels_tested: string[];
      total_latency_ms: number;
      summary: string;
    }>("/api/v1/notifications/test-failover", { method: "POST" }),
  resolveReconciliationDiff: (
    diffId: string,
    payload: { action: "ACCEPT_BROKER" | "KEEP_LOCAL" | "MARK_RESOLVED"; resolution_note: string },
  ) =>
    requestJson<{ diff_id: string; status: string; action: string }>(
      `/api/v1/brokers/reconciliation/diffs/${encodeURIComponent(diffId)}/resolve`,
      {
        method: "POST",
        headers: {
          "x-idempotency-key":
            typeof crypto !== "undefined" && crypto.randomUUID
              ? crypto.randomUUID()
              : `recon-${diffId}-${Date.now()}`,
        },
        body: JSON.stringify(payload),
      },
    ),
  // Phase 5 Control Plane: Secret Vault
  vaultHealth: () => requestJson<VaultHealthDto>("/api/v1/vault/health"),
  vaultInitialize: (phoneCode: string) =>
    requestJson<VaultInitializeResultDto>("/api/v1/vault/initialize", {
      method: "POST",
      headers: { "x-totp-code": phoneCode },
    }),
  vaultUnseal: (share: string) =>
    requestJson<VaultHealthDto>("/api/v1/vault/unseal", {
      method: "POST",
      body: JSON.stringify({ share }),
    }),
  vaultResetUnseal: () =>
    requestJson<VaultHealthDto>("/api/v1/vault/unseal/reset", { method: "POST" }),
  vaultUnsealUsb: (keyfileB64: string, passphrase: string) =>
    requestJson<VaultHealthDto>("/api/v1/vault/unseal-usb", {
      method: "POST",
      body: JSON.stringify({ keyfile_b64: keyfileB64, passphrase }),
    }),
  vaultSeal: (forceAfterEmergencyStop: boolean, phoneCode: string) =>
    requestJson<VaultHealthDto>("/api/v1/vault/seal", {
      method: "POST",
      headers: { "x-totp-code": phoneCode },
      body: JSON.stringify({ force_after_emergency_stop: forceAfterEmergencyStop }),
    }),
  vaultListSecrets: () =>
    requestJson<{ secrets: VaultCatalogItemDto[] }>("/api/v1/vault/secrets").then(
      (r) => r.secrets ?? [],
    ),
  vaultPutSecret: (
    secretId: string,
    fields: Record<string, string>,
    phoneCode: string,
    nonSecretMeta: Record<string, string> = {},
  ) =>
    requestJson<VaultCatalogItemDto>(`/api/v1/vault/secrets/${encodeURIComponent(secretId)}`, {
      method: "PUT",
      headers: { "x-totp-code": phoneCode },
      body: JSON.stringify({ fields, non_secret_meta: nonSecretMeta }),
    }),
  vaultSecretVersions: (secretId: string) =>
    requestJson<{ secret_id: string; versions: VaultVersionInfoDto[] }>(
      `/api/v1/vault/secrets/${encodeURIComponent(secretId)}/versions`,
    ).then((r) => r.versions ?? []),
  vaultRollbackSecret: (secretId: string, targetVersion: number, phoneCode: string) =>
    requestJson<VaultCatalogItemDto>(
      `/api/v1/vault/secrets/${encodeURIComponent(secretId)}/rollback`,
      {
        method: "POST",
        headers: { "x-totp-code": phoneCode },
        body: JSON.stringify({ target_version: targetVersion }),
      },
    ),
  vaultTestSecret: (secretId: string) =>
    requestJson<VaultSecretTestResultDto>(
      `/api/v1/vault/secrets/${encodeURIComponent(secretId)}/test`,
      { method: "POST" },
    ),
  vaultTestAllSecrets: () =>
    requestJson<{ results: VaultSecretTestResultDto[] }>("/api/v1/vault/secrets/test-all", {
      method: "POST",
    }).then((r) => r.results ?? []),
  vaultListPolicies: () => requestJson<VaultPolicyAuditReportDto>("/api/v1/vault/policies"),
  vaultRepairPolicies: (phoneCode: string) =>
    requestJson<VaultPolicyAuditReportDto>("/api/v1/vault/policies/repair", {
      method: "POST",
      headers: { "x-totp-code": phoneCode },
    }),
  vaultListSnapshots: () =>
    requestJson<{ snapshots: VaultSnapshotRunDto[] }>("/api/v1/vault/snapshots").then(
      (r) => r.snapshots ?? [],
    ),
  vaultCreateSnapshot: (
    passphrase: string,
    storageTarget: "usb_vault" | "local_staging",
    phoneCode: string,
  ) =>
    requestJson<VaultSnapshotRunDto>("/api/v1/vault/snapshots", {
      method: "POST",
      headers: { "x-totp-code": phoneCode },
      body: JSON.stringify({ passphrase, storage_target: storageTarget }),
    }),
  vaultVerifySnapshot: (snapshotId: string, passphrase: string) =>
    requestJson<VaultVerifySnapshotResultDto>(
      `/api/v1/vault/snapshots/${encodeURIComponent(snapshotId)}/verify`,
      {
        method: "POST",
        body: JSON.stringify({ passphrase }),
      },
    ),
  vaultUsbStatus: () => requestJson<VaultUsbStatusDto>("/api/v1/vault/usb-status"),
  vaultExportRecoveryKitUsb: (
    payload: {
      shares: string[];
      root_token?: string;
      passphrase: string;
      write_to_usb: boolean;
    },
    phoneCode: string,
  ) =>
    requestJson<VaultExportRecoveryKitResultDto>("/api/v1/vault/recovery-kit/usb", {
      method: "POST",
      headers: { "x-totp-code": phoneCode },
      body: JSON.stringify(payload),
    }),
  vaultAuditEvents: (params: { action?: string; limit?: number } = {}) => {
    const q = new URLSearchParams();
    if (params.action && params.action !== "all") q.set("action", params.action);
    if (params.limit !== undefined) q.set("limit", String(params.limit));
    const qs = q.toString();
    return requestJson<{ events: VaultAuditEventDto[] }>(
      qs ? `/api/v1/vault/audit-events?${qs}` : "/api/v1/vault/audit-events",
    ).then((r) => r.events ?? []);
  },
  // FACTORY_ANCHOR:api_methods
};

// ---------------------------------------------------------------------------
// Daily Tasks & Storage Command Center DTOs (06.1–06.9)
// ---------------------------------------------------------------------------

export interface DailyTaskItemDto {
  task_id: string;
  task_number: string;
  job_kind: string;
  name: string;
  lane: number;
  schedule_ist: string;
  status: string;
  progress_pct: number;
  duration_ms: number;
  last_run_ist: string;
  space_saved_label: string;
  retry_count: number;
  max_retries: number;
  risk_to_open_trades: string;
  plain_explainer: string;
  checkpoint_label: string;
  lease_token: number;
  pause_requested: boolean;
}

export interface GanttBandDto {
  band_id: string;
  label: string;
  start_minute_ist: number;
  end_minute_ist: number;
  window_label: string;
  status: string;
}

export interface CompletionStreakDayDto {
  day_label: string;
  done_count: number;
  total_count: number;
}

export interface RunnerHealthDto {
  connected: boolean;
  last_heartbeat_age_secs: number;
  overnight_cutoff_ist: string;
  active_workers: number;
}

export interface DailyChecklistResponseDto {
  trading_date_ist: string;
  done_count: number;
  total_count: number;
  scheduled_count: number;
  failed_count: number;
  stuck_count: number;
  compression_ratio_x: number;
  runner: RunnerHealthDto;
  gantt_bands: GanttBandDto[];
  streak_7d: CompletionStreakDayDto[];
  tasks: DailyTaskItemDto[];
}

export interface JobRunHistoryItemDto {
  run_id: string;
  task_id: string | null;
  run_time_ist: string;
  job_name: string;
  job_kind: string;
  duration_label: string;
  checkpoint_label: string;
  checkpoint_json: Record<string, unknown>;
  status: string;
}

export interface JobRunHistoryResponseDto {
  stuck_count: number;
  failed_count: number;
  overnight_cutoff_ist: string;
  runs: JobRunHistoryItemDto[];
}

export interface JobLogLineDto {
  ts_ist: string;
  level: string;
  message: string;
}

export interface JobLogsTailDto {
  job_id: string;
  job_name: string;
  status: string;
  checkpoint_summary: string;
  egress_note: string;
  lines: JobLogLineDto[];
}

export interface JobControlAckDto {
  job_id: string;
  job_name: string;
  action: string;
  status: string;
  pause_requested: boolean;
  event_subject: string;
}

export interface DagNodeDto {
  node_key: string;
  label: string;
  job_kind: string;
  lane: number;
  status: string;
  progress_pct: number;
  duration_ms: number;
  checkpoint_label: string;
}

export interface DagEdgeDto {
  parent: string;
  child: string;
  failure_policy: string;
}

export interface DagRunGraphDto {
  dag_run_id: string;
  dag_name: string;
  state: string;
  trigger_ist: string;
  warnings: string[];
  nodes: DagNodeDto[];
  edges: DagEdgeDto[];
}

export interface DagCancelAckDto {
  dag_run_id: string;
  state: string;
  cancelled_nodes: number;
}

export interface RunnerReconnectAckDto {
  connected: boolean;
  last_heartbeat_age_secs: number;
  message: string;
}

export interface DailyTasksDlqItemDto {
  dlq_id: string;
  job_name: string;
  lane: number;
  edge_policy: string;
  error_summary: string;
  progress_pct: number;
  failed_at: string;
  replayed: boolean;
  retries_today: number;
  max_retries: number;
  risk_to_open_trades: string;
  plain_explainer: string;
  last_attempt_ist: string;
  last_checkpoint_summary: string;
}

export interface DailyTasksDlqReplayAckDto {
  dlq_id: string;
  new_run_id: string;
  preserve_checkpoint: boolean;
  status: string;
}

export interface DailyHostStorageStatusDto {
  host_profile: string;
  nvme_total_bytes: number;
  nvme_free_bytes: number;
  nvme_free_pct_bps: number;
  amber_threshold_pct_bps: number;
  crimson_threshold_pct_bps: number;
  status: string;
  ram_gb: number;
  cpu_cores: number;
  compute_backend: string;
  on_battery: boolean;
  is_fanless: boolean;
  lane3_paused_on_battery: boolean;
  bronze_retention_days: number;
  search_cache_cap_gib: number;
  active_disk_cap_gb: number;
  used_lakehouse_bytes: number;
  monitoring_used_bytes: number;
  monitoring_cap_bytes: number;
  usb_backup_connected: boolean;
  usb_backup_last_copy_days_ago: number;
  pinned_snapshot_count: number;
}

export interface PerSymbolStorageGroupDto {
  symbol_group: string;
  broker_label: string;
  price_history_bytes: number;
  summaries_bytes: number;
  annual_total_bytes: number;
  aging_policy: string;
}

export interface DailyStorageTierBucketDto {
  tier_name: string;
  compression: string;
  retention_policy: string;
  bytes_used: number;
  tax_protected: boolean;
}

export interface DailyStorageTieringDto {
  outer_wing_aging_days: number;
  retained_l5_atm_offset: number;
  deep_cold_zstd19_days: number;
  total_annual_projected_bytes: number;
  target_annual_bytes: number;
  pg_metadata_bytes: number;
  pg_metadata_target_bytes: number;
  uncompressed_raw_annual_bytes: number;
  compression_ratio_x: number;
  five_year_bootstrap_bytes: number;
  active_cap_bytes: number;
  rules_corpus_bytes: number;
  tax_records_bytes: number;
  bronze_retention_days: number;
  search_cache_cap_gib: number;
  ssd_256gb_years: number;
  ssd_512gb_years: number;
  monitoring_used_bytes: number;
  monitoring_cap_bytes: number;
  per_symbol_groups: PerSymbolStorageGroupDto[];
  buckets: DailyStorageTierBucketDto[];
}

export interface CleanupPreviewItemDto {
  item_key: string;
  label: string;
  bytes: number;
  disposition: string;
  protected: boolean;
  note: string;
}

export interface StorageCleanupPreviewDto {
  total_reclaimable_bytes: number;
  tax_protected_bytes_removed: number;
  active_universe_bytes_removed: number;
  pinned_snapshot_count: number;
  items: CleanupPreviewItemDto[];
}

export interface StorageCleanupExecuteAckDto {
  freed_bytes: number;
  remaining_raw_buffer_bytes: number;
  remaining_losing_trials_bytes: number;
  tax_records_touched: boolean;
  active_universe_touched: boolean;
  pinned_snapshots_touched: boolean;
}

export interface StorageRetentionAckDto {
  bronze_retention_days: number;
  search_cache_cap_gib: number;
}

export interface SnapshotPinDto {
  pin_id: string;
  label: string;
  scope: string;
  protected_bytes: number;
  created_at_ist: string;
}

export interface AutonomousRuleLedgerEntryDto {
  entry_id: string;
  effective_date_ist: string;
  exchange: string;
  source_watcher: string;
  category: string;
  title: string;
  detail: string;
  diff_sha256_hex: string;
  review_state: string;
}

export interface AutonomousRulesLedgerRespDto {
  total_watchers: number;
  extra_feeds_count: number;
  poll_cadence_ist: string;
  rules_corpus_bytes: number;
  historical_span_label: string;
  staged_review_count: number;
  entries: AutonomousRuleLedgerEntryDto[];
}

export interface RuleReviewAckDto {
  entry_id: string;
  review_state: string;
  updated_at: string;
  event_subject: string;
}

export interface RuleUpdaterRunDto {
  watcher_name?: string;
  source?: string;
  cadence?: string;
  last_run_at?: string;
  status?: string;
  staged_count?: number;
}

export interface ComputeSelfTestRunDto {
  run_id: string;
  recorded_at: string;
  service_name: string;
  chip_id: string;
  backend_active: string;
  black76_max_rel_err: number;
  indicator_max_rel_err: number;
  bootstrap_ks_pvalue: number;
  amx_cov_max_abs_err: number;
  infer_max_abs_err: number;
  unaligned_copy_total: number;
  passed: boolean;
  p1_alert_code: string | null;
  black76_opts_per_sec: number;
  parquet_scan_ms: number;
  kernel_tick_p99_us: number;
  ssd_write_mb_per_sec: number;
  memory_free_gb: number;
  total_memory_gb: number;
  pack_speed_ticks_per_sec: number;
  backup_drive_status: string;
  backup_last_verified_days_ago: number;
  duration_ms: number;
}

// ---------------------------------------------------------------------------
// Risk & Rules DTOs (05.1–05.9, 19.7)
// ---------------------------------------------------------------------------

export interface MarginSnapshotDto {
  broker_account_id: string;
  broker_slug: string;
  display_name: string;
  segment_label: string;
  span_paise: number;
  exposure_paise: number;
  delivery_paise: number;
  total_margin_paise: number;
  broker_used_paise: number;
  effective_used_paise: number;
  cash_available_paise: number;
  pledged_collateral_paise: number;
  haircut_paise: number;
  haircut_bps: number;
  effective_collateral_paise: number;
  free_margin_paise: number;
  cash_shortfall_paise: number;
  daily_interest_paise: number;
  cash_ratio_bps: number;
  utilization_bps: number;
  peak_margin_paise: number;
  peak_margin_cap_bps: number;
  drift_bps: number;
  anomaly_discarded: boolean;
  fetched_age_secs: number;
  capital_stale: boolean;
  static_ip_verified: boolean;
  active_symbols: string[];
  max_candidate_ideas_per_broker: number;
  escalation_state: string;
}

export interface StressMatrixCellDto {
  spot_bps: number;
  vol_bps: number;
  pnl_paise: number;
  cash_left_paise: number;
  inside_buffer: boolean;
}

export interface StressCalloutDto {
  label: string;
  est_loss_paise: number;
  cash_left_paise: number;
  note: string;
}

export interface StressMatrixDto {
  spot_shocks_bps: number[];
  vol_shocks_bps: number[];
  cells: StressMatrixCellDto[];
  grid_7x3_paise: number[][];
  worst_tail_loss_paise: number;
  buffer_multiple_x100: number;
  buffer_holds: boolean;
  net_delta_paise: number;
  net_gamma_paise: number;
  net_vega_paise: number;
  net_theta_paise: number;
  stale_iv_flag: boolean;
  highlight_callout: StressCalloutDto;
  computed_at_ms: number;
}

export interface WhatIfMarginReqDto {
  broker_account_id: string;
  symbol: string;
  instrument_label?: string;
  exchange?: string;
  segment?: string;
  lots: number;
  lot_size?: number;
  side?: string;
  price_1e4?: number;
  is_expiry_day?: boolean;
}

export interface WhatIfMarginDto {
  zero_order_sent: boolean;
  broker_slug: string;
  broker_display_name: string;
  symbol: string;
  instrument_label: string;
  lots: number;
  lot_size: number;
  total_qty: number;
  additional_margin_paise: number;
  free_margin_after_paise: number;
  cash_ratio_after_bps: number;
  cash_ratio_status: string;
  vol_spike_15pct_margin_paise: number;
  stress_5pct_gap_pnl_paise: number;
  extra_expiry_elm_paise: number;
  estimated_charges_paise: number;
  estimated_stt_ctt_paise: number;
  safety_buffer_holds: boolean;
  mwpl_banned: boolean;
  warnings: string[];
  sebi_checks_passed: number;
  sebi_checks_total: number;
}

export interface RmsLimitProfileDto {
  level: string;
  target_key: string;
  direction_policy: string;
  max_margin_paise: number;
  max_daily_loss_paise: number;
  max_tail_loss_paise: number;
  max_abs_delta_paise: number;
  max_abs_vega_paise: number;
  max_order_notional_paise: number;
  updated_at: string;
}

export interface RmsLimitProfileUpdateReqDto {
  direction_policy: string;
  max_margin_paise: number;
  max_daily_loss_paise: number;
  max_tail_loss_paise: number;
  max_abs_delta_paise: number;
  max_abs_vega_paise: number;
  max_order_notional_paise: number;
  reason: string;
}

export interface SebiChecklistItemDto {
  index: number;
  rule_name: string;
  current_value: string;
  limit_label: string;
  what_this_means: string;
  status: string;
}

export interface BanWatchEntryDto {
  symbol: string;
  flag: string;
  mwpl_bps: number;
  status: string;
}

export interface RiskWarningsDto {
  cash_5050_breach_brokers: string[];
  vol_spike_alert: boolean;
  vol_spike_message: string | null;
  cooldown_remaining_secs: number;
  rules_sync_age_hours: number;
  rules_sync_stale: boolean;
}

export interface ExecutionGuardTileDto {
  key: string;
  label: string;
  value: string;
  detail: string;
  status: string;
}

export interface RiskRulesOverviewDto {
  combined_free_margin_paise: number;
  total_capital_paise: number;
  combined_cash_ratio_bps: number;
  combined_collateral_ratio_bps: number;
  daily_loss_used_paise: number;
  daily_loss_cap_paise: number;
  daily_loss_headroom_paise: number;
  daily_loss_used_bps: number;
  monthly_drawdown_brake_bps: number;
  monthly_drawdown_cap_paise: number;
  active_symbols_count: number;
  active_symbols_preview: string[];
  max_active_symbols_cap: number;
  funds_fetched_age_secs: number;
  is_flat_account: boolean;
  checks_passed_count: number;
  checks_total_count: number;
  brokers: MarginSnapshotDto[];
  stress: StressMatrixDto;
  checklist: SebiChecklistItemDto[];
  ban_watch: BanWatchEntryDto[];
  warnings: RiskWarningsDto;
  execution_guards: ExecutionGuardTileDto[];
  limit_profiles: RmsLimitProfileDto[];
  generated_at: string;
}

export interface PolicySnapshotDto {
  version: number;
  status?: string;
  max_daily_loss_paise: number;
  max_order_risk_paise?: number;
  max_entries_per_day?: number;
  max_open_positions?: number;
  per_trade_risk_bps?: number;
  max_leverage_x100?: number;
  anti_tilt_enabled?: boolean;
  effective_from?: string;
  policy_hash_hex?: string;
  [key: string]: unknown;
}

export interface PolicyRuntimeStateDto {
  anti_tilt_active?: boolean;
  cooldown_remaining_secs?: number;
  daily_loss_used_paise?: number;
  entries_used_today?: number;
  [key: string]: unknown;
}

export interface PolicyDryRunReqDto {
  max_daily_loss_paise?: number;
  max_order_risk_paise?: number;
  max_entries_per_day?: number;
  [key: string]: unknown;
}

export interface PolicyDryRunRespDto {
  summary?: string;
  exits_impacted?: number;
  entries_clamped?: number;
  is_loosening?: boolean;
  [key: string]: unknown;
}

export interface PolicyActivateReqDto {
  max_daily_loss_paise: number;
  max_order_risk_paise?: number;
  max_entries_per_day?: number;
  reason: string;
  schedule_next_session?: boolean;
  totp_code?: string;
  [key: string]: unknown;
}

export interface PolicyActivateRespDto {
  version?: number;
  status?: string;
  scheduled_for_next_session?: boolean;
  message?: string;
  [key: string]: unknown;
}

export interface PolicyChangeLogDto {
  log_id?: string;
  from_version?: number | null;
  to_version?: number;
  actor?: string;
  reason?: string;
  outcome?: string;
  is_loosening?: boolean;
  created_at?: string;
  [key: string]: unknown;
}

export interface PolicyHistoryRespDto {
  entries: PolicyChangeLogDto[];
}

export interface RulesAsOfRespDto {
  exchange?: string;
  segment?: string;
  symbol?: string | null;
  lot_size?: number | null;
  stt_rate_bps?: number | null;
  expiry_day?: string | null;
  snapshot_hash_hex?: string;
  [key: string]: unknown;
}

export interface RulesSessionRespDto {
  exchange?: string;
  segment?: string;
  phase?: string;
  is_open?: boolean;
  is_cas_lockout?: boolean;
  next_transition_ist?: string;
  [key: string]: unknown;
}

export interface RulesHistoryEntryDto {
  event_id?: string;
  effective_date_ist?: string;
  exchange?: string;
  category?: string;
  summary?: string;
  source?: string;
  status?: string;
  [key: string]: unknown;
}

export interface RuleOverrideReqDto {
  exchange: string;
  segment: string;
  symbol: string;
  rule_type: string;
  value: string;
  effective_from: string;
  reason: string;
}

export interface RuleOverrideAckDto {
  override_id?: string;
  status?: string;
  recorded_at?: string;
  [key: string]: unknown;
}

export interface RuleStageReviewAckDto {
  event_id?: string;
  status?: string;
  reviewed_at?: string;
  [key: string]: unknown;
}

export interface BrokerSafeWindowDto {
  broker_name: string;
  segment: string;
  window_start_ist: string;
  window_end_ist: string;
  auto_exit_ist: string;
  cas_lockout_active?: boolean;
}

export interface ContiguousRuleWindowDto {
  window_id: string;
  start_date_ist: string;
  end_date_ist: string;
  summary: string;
}

export interface ContiguousWindowsRespDto {
  horizon_label: string;
  total_gap_days: number;
  windows: ContiguousRuleWindowDto[];
  broker_windows?: BrokerSafeWindowDto[];
  blocked_cas_windows?: string[];
  [key: string]: unknown;
}

export interface ShortMarginAuditItemDto {
  broker_name: string;
  symbol: string;
  rule_badge: string;
  extra_elm_bps?: number;
  calendar_benefit_paise?: number;
  status: string;
  detail?: string;
}

export interface ShortMarginAuditsRespDto {
  items: ShortMarginAuditItemDto[];
  [key: string]: unknown;
}

export interface GovernorBrokerRowDto {
  broker_name: string;
  limit_spec?: string;
  rps_current?: number;
  rps_limit?: number;
  peak_util_pct?: number;
  strikes_count?: number;
  strikes_limit?: number;
  otr_ratio?: string;
  backpressure_state?: string;
  [key: string]: unknown;
}

export interface GovernorAuditRespDto {
  rows?: GovernorBrokerRowDto[];
  brokers?: GovernorBrokerRowDto[];
  [key: string]: unknown;
}

export interface ExecutionProtectionSummaryDto {
  market_orders_blocked?: boolean;
  lpp_collar_active?: boolean;
  self_trade_prevention?: boolean;
  otr_cap?: number;
  static_ip_verified?: boolean;
  [key: string]: unknown;
}

export interface OmsIncidentDto {
  incident_id?: string;
  severity?: string;
  title?: string;
  created_at?: string;
  status?: string;
  [key: string]: unknown;
}

/* ─── Live Promotions & Governance (`C18`, Paper `10.1`–`10.9`) ─── */

export interface GovBrokerSlotSummaryDto {
  broker_id: number;
  broker_label: string;
  segment_label?: string;
  broker_account_id?: string;
  live_cash_paise?: number;
  available_cash_paise?: number;
  min_required_paise?: number;
  allocated_paise?: number;
  buffer_multiple_bps?: number;
  headroom_bps?: number;
  active_ideas_count?: number;
  active_ideas?: number;
  max_ideas_cap?: number;
  max_ideas?: number;
  can_fund?: boolean;
  active_symbol?: string | null;
  capital_age_secs?: number;
}

export interface GovPromotionRulesDto {
  min_practice_days: number;
  min_completed_trades: number;
  max_drawdown_bps: number;
  max_slippage_drift_bps: number;
  max_win_rate_drift_bps: number;
  max_portfolio_corr_bps: number;
  min_cash_headroom_bps: number;
  min_cash_buffer_multiple_bps: number;
  watchlist_auto_halve_dip_bps: number;
  retirement_cooldown_days: number;
}

export interface GovUpdateRulesAckDto {
  rules: GovPromotionRulesDto;
  required_totp: boolean;
  loosened: boolean;
}

export interface GovDossierCheckDto {
  check_id: string;
  title: string;
  passed: boolean;
  observed: string;
  required: string;
  reason?: string | null;
}

export interface GovMatrixCellDto {
  strategy_id: string;
  strategy_name: string;
  symbol: string;
  broker_id: number;
  broker_label: string;
  broker_account_id: string;
  stage: string;
  plain_stage_label: string;
  active_cert_id: string | null;
  cert_hash_short: string | null;
  cert_expires_in_days: number | null;
  capital_cap_paise: number;
  min_required_capital_paise: number;
  max_lots: number;
  pnl_30d_paise: number;
  live_trading_days: number;
  open_positions_count: number;
  cusum_s_t_milli: number;
  slippage_drift_bps: number;
  losing_streak: number;
  dip_from_peak_bps: number;
  wind_down_elapsed_secs: number | null;
  wind_down_deadline_secs: number;
  pending_resize_blocked: boolean;
  pending_resize_summary: string | null;
  equity_curve_30_paise: number[];
  cash_headroom_bps: number;
  cash_age_secs: number;
  open_dossier_id: string | null;
  machine_checks_passed: boolean;
  checks: GovDossierCheckDto[];
}

export interface GovMatrixDto {
  rev_epoch: number;
  capital_age_secs: number;
  active_broker_ideas: number;
  max_broker_ideas: number;
  broker_slots: GovBrokerSlotSummaryDto[];
  rules: GovPromotionRulesDto;
  cells: GovMatrixCellDto[];
}

export interface GovPromotionDossierDto {
  dossier_id: string;
  strategy_id: string;
  strategy_name: string;
  broker_id: number;
  broker_label: string;
  broker_account_id: string;
  from_stage: string;
  target_stage: string;
  capital_cap_paise: number;
  max_lots: number;
  machine_checks_passed: boolean;
  status: string;
  checks: GovDossierCheckDto[];
  expires_at: string;
  days_remaining: number;
}

export interface GovApproveDossierAckDto {
  dossier_id: string;
  cert_id: string;
  strategy_id: string;
  broker_account_id: string;
  stage: string;
  canonical_payload_bytes: number;
  signature_bytes: number;
  rev_epoch: number;
  published: boolean;
}

export interface GovRejectDossierAckDto {
  dossier_id: string;
  status: string;
  reason_code: string;
}

export interface GovTransitionAckDto {
  strategy_id: string;
  broker_account_id: string;
  from_stage: string;
  to_stage: string;
  rev_epoch: number;
  cert_revoked: boolean;
}

export interface GovMigrationDto {
  migration_id: string;
  strategy_id: string;
  strategy_name: string;
  old_broker_label: string;
  old_broker_account_id: string;
  new_broker_label: string;
  new_broker_account_id: string;
  old_used_paise: number;
  new_cap_paise: number;
  c_global_paise: number;
  status: string;
  created_at: string;
}

export interface GovRetiredStrategyDto {
  postmortem_id: string;
  strategy_id: string;
  strategy_name: string;
  broker_label: string;
  reason_code: string;
  plain_reason: string;
  badge_label: string;
  lifetime_pnl_paise: number;
  lifetime_trades: number;
  cooldown_days: number;
  days_elapsed: number;
  cooldown_until_date: string;
  can_restart_practice: boolean;
  rule_epoch_tag: string;
  notes: string;
}

export interface GovHistoryItemDto {
  event_id: string;
  timestamp_ist: string;
  kind: string;
  strategy_name: string;
  broker_label: string;
  summary: string;
  actor: string;
}

export interface GovCashRecheckAckDto {
  checked_at_ist: string;
  capital_age_secs: number;
  broker_slots: GovBrokerSlotSummaryDto[];
}

export function fetchGovernanceMatrix(): Promise<GovMatrixDto> {
  return requestJson<GovMatrixDto>("/api/v1/governance/matrix");
}

export function fetchGovernanceDossiers(): Promise<GovPromotionDossierDto[]> {
  return requestJson<GovPromotionDossierDto[]>("/api/v1/governance/dossiers");
}

export function fetchGovernanceDossier(dossierId: string): Promise<GovPromotionDossierDto> {
  return requestJson<GovPromotionDossierDto>(
    `/api/v1/governance/dossiers/${encodeURIComponent(dossierId)}`,
  );
}

export function approveGovernanceDossier(
  dossierId: string,
  totpCode: string,
  operatorNotes: string,
  validityDays = 30,
): Promise<GovApproveDossierAckDto> {
  return requestJson<GovApproveDossierAckDto>(
    `/api/v1/governance/dossiers/${encodeURIComponent(dossierId)}/approve`,
    {
      method: "POST",
      headers: {
        "X-TOTP-Code": totpCode,
        "X-Idempotency-Key": `gov-approve-${dossierId}-${Date.now()}`,
      },
      body: JSON.stringify({
        operator_notes: operatorNotes,
        validity_days: validityDays,
      }),
    },
  );
}

export function rejectGovernanceDossier(
  dossierId: string,
  reasonCode: string,
  operatorNotes: string,
): Promise<GovRejectDossierAckDto> {
  return requestJson<GovRejectDossierAckDto>(
    `/api/v1/governance/dossiers/${encodeURIComponent(dossierId)}/reject`,
    {
      method: "POST",
      body: JSON.stringify({
        reason_code: reasonCode,
        operator_notes: operatorNotes,
      }),
    },
  );
}

export function transitionGovernanceDeployment(payload: {
  strategy_id: string;
  broker_account_id: string;
  target_stage: string;
  reason: string;
  reason_code?: string;
}): Promise<GovTransitionAckDto> {
  return requestJson<GovTransitionAckDto>("/api/v1/governance/deployments/transition", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function fetchGovernanceMigrations(): Promise<GovMigrationDto[]> {
  return requestJson<GovMigrationDto[]>("/api/v1/governance/migrations");
}

export function startGovernanceMigration(
  payload: {
    strategy_id: string;
    old_broker_id: number;
    old_broker_account_id: string;
    new_broker_id: number;
    new_broker_account_id: string;
    strategy_ir_hash_hex: string;
    ml_model_hash_hex: string;
    position_mgmt_hash_hex: string;
    policy_hash_hex: string;
    c_global_paise: number;
    initial_old_used_paise: number;
  },
  totpCode: string,
): Promise<{
  migration_id: string;
  old_stage: string;
  new_cap_paise: number;
  c_global_paise: number;
  rev_epoch: number;
}> {
  return requestJson("/api/v1/governance/migrations", {
    method: "POST",
    headers: { "X-TOTP-Code": totpCode },
    body: JSON.stringify(payload),
  });
}

export function fetchGovernanceRules(): Promise<GovPromotionRulesDto> {
  return requestJson<GovPromotionRulesDto>("/api/v1/governance/rules");
}

export function updateGovernanceRules(
  rules: GovPromotionRulesDto,
  totpCode?: string,
): Promise<GovUpdateRulesAckDto> {
  const headers: Record<string, string> = {};
  if (totpCode && totpCode.trim().length > 0) {
    headers["X-TOTP-Code"] = totpCode.trim();
  }
  return requestJson<GovUpdateRulesAckDto>("/api/v1/governance/rules", {
    method: "PUT",
    headers,
    body: JSON.stringify(rules),
  });
}

export function fetchGovernanceRetired(): Promise<GovRetiredStrategyDto[]> {
  return requestJson<GovRetiredStrategyDto[]>("/api/v1/governance/retired");
}

export function fetchGovernanceHistory(): Promise<{ items: GovHistoryItemDto[] }> {
  return requestJson<{ items: GovHistoryItemDto[] }>("/api/v1/governance/history");
}

export function recheckGovernanceCash(): Promise<GovCashRecheckAckDto> {
  return requestJson<GovCashRecheckAckDto>("/api/v1/governance/cash-recheck", {
    method: "POST",
  });
}

// ── Strategy Discovery (`07.1`–`07.9`), Calibration, Registry & Top-20 APIs ──────────

import type {
  CalibrationReviewResponse,
  CreateDiscoveryCampaignRequest,
  DiscoveryCampaignAck,
  DiscoveryOverviewResponse,
  RegistryCounterItem,
  RegistryTrialDetail,
  SendToPaperResponse,
  StrategyGauntletResponse,
  StrategyIrDetailResponse,
  Top20QueueResponse,
} from "@/pages/strategy/types";

export function fetchDiscoveryOverview(): Promise<DiscoveryOverviewResponse> {
  return requestJson<DiscoveryOverviewResponse>("/api/v1/discovery/overview");
}

export function fetchDiscoveryCampaigns(): Promise<{ campaigns: DiscoveryCampaignAck[] }> {
  return requestJson<{ campaigns: DiscoveryCampaignAck[] }>("/api/v1/discovery/campaigns");
}

export function createDiscoveryCampaign(
  payload: CreateDiscoveryCampaignRequest,
): Promise<DiscoveryCampaignAck> {
  return requestJson<DiscoveryCampaignAck>("/api/v1/discovery/campaigns", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function retryDiscoveryCampaign(campaignId: string): Promise<DiscoveryCampaignAck> {
  return requestJson<DiscoveryCampaignAck>(
    `/api/v1/discovery/campaigns/${encodeURIComponent(campaignId)}/retry`,
    { method: "POST" },
  );
}

export function sendStrategyToPaper(
  strategyId: string,
  operatorNote?: string,
): Promise<SendToPaperResponse> {
  return requestJson<SendToPaperResponse>(
    `/api/v1/strategies/${encodeURIComponent(strategyId)}/send-to-paper`,
    {
      method: "POST",
      body: JSON.stringify({ operator_note: operatorNote ?? null }),
    },
  );
}

export function fetchStrategyIr(strategyId: string): Promise<StrategyIrDetailResponse> {
  return requestJson<StrategyIrDetailResponse>(
    `/api/v1/strategies/${encodeURIComponent(strategyId)}/ir`,
  );
}

export function fetchStrategyGauntlet(strategyId: string): Promise<StrategyGauntletResponse> {
  return requestJson<StrategyGauntletResponse>(
    `/api/v1/strategies/${encodeURIComponent(strategyId)}/gauntlet`,
  );
}

export function fetchOmsCalibration(): Promise<CalibrationReviewResponse> {
  return requestJson<CalibrationReviewResponse>("/api/v1/oms/calibration");
}

export function approveOmsCalibration(
  version: string,
  totpCode: string,
): Promise<{ version: string; status: string; updated_at: string }> {
  return requestJson(`/api/v1/oms/calibration/${encodeURIComponent(version)}/approve`, {
    method: "POST",
    headers: { "X-TOTP-Code": totpCode.trim() },
    body: JSON.stringify({ totp_code: totpCode.trim() }),
  });
}

export function rejectOmsCalibration(
  version: string,
  reason: string,
): Promise<{ version: string; status: string; updated_at: string }> {
  return requestJson(`/api/v1/oms/calibration/${encodeURIComponent(version)}/reject`, {
    method: "POST",
    body: JSON.stringify({ reason }),
  });
}

export function fetchRegistryCounters(): Promise<{ counters: RegistryCounterItem[] }> {
  return requestJson<{ counters: RegistryCounterItem[] }>("/api/v1/registry/counters");
}

export function fetchRegistryTrial(trialId: string): Promise<RegistryTrialDetail> {
  return requestJson<RegistryTrialDetail>(
    `/api/v1/registry/trials/${encodeURIComponent(trialId)}`,
  );
}

export function invalidateRegistryBucket(
  payload: {
    underlying?: string;
    dimension?: string;
    old_version?: string;
    reason: string;
  },
  totpCode: string,
): Promise<{ trials_invalidated: number; cache_keys_purged: number }> {
  return requestJson("/api/v1/registry/invalidate", {
    method: "POST",
    headers: { "X-TOTP-Code": totpCode.trim() },
    body: JSON.stringify({ ...payload, totp_code: totpCode.trim() }),
  });
}

export function fetchTop20Queue(): Promise<Top20QueueResponse> {
  return requestJson<{
    queue?: Array<{
      rank: number;
      broker_name: string;
      symbol: string;
      strategy_label?: string;
      market_mood?: string;
      conviction_bps: number;
      allocated_margin_paise: number;
      short_margin_badge?: string;
      status: string;
    }>;
    conviction_floor_bps?: number;
    above_floor_count?: number;
    universe_total?: number;
    correlation_cap_bps?: number;
    product_rule?: string;
  }>("/api/v1/allocation/top20-queue").then((res) => ({
    conviction_floor_bps: res.conviction_floor_bps,
    above_floor_count: res.above_floor_count,
    universe_total: res.universe_total,
    correlation_cap_bps: res.correlation_cap_bps,
    product_rule: res.product_rule,
    rows: (res.queue ?? []).map((item) => {
      const b = item.broker_name.toUpperCase();
      const segment = b === "DHAN" ? "F&O" : b === "FYERS" ? "MCX" : "EQ";
      return {
        rank: item.rank,
        broker: item.broker_name,
        segment,
        symbol: item.symbol,
        strategy_label: item.strategy_label || item.market_mood,
        conviction_bps: item.conviction_bps,
        est_margin_paise: item.allocated_margin_paise,
        status: item.status,
        reason: item.short_margin_badge,
        product_rule: res.product_rule,
      };
    }),
  }));
}

export function fetchPositionAttribution(positionId: string): Promise<{
  position_id: string;
  realized_pnl_paise: number;
  unrealized_pnl_paise: number;
  base_leg_pnl_paise: number;
  adjustment_legs_pnl_paise: number;
}> {
  return requestJson(`/api/v1/positions/${encodeURIComponent(positionId)}/attribution`);
}

// ---------------------------------------------------------------------------
// Indian ITR Tax Engine (C21, Paper 11.1–11.9) — strict integer paise only
// ---------------------------------------------------------------------------

/**
 * Parses a decimal INR string (e.g. `"1,234.56"` or `"25000"`) into exact integer
 * paise using `BigInt` only (zero floating-point arithmetic per `ARCH-09`).
 */
export function parseInrStringToPaise(raw: string): number {
  const cleaned = raw.replace(/[₹,\s_]/g, "").trim();
  if (!cleaned) return 0;
  const neg = cleaned.startsWith("-");
  const unsigned = neg ? cleaned.slice(1) : cleaned;
  if (!/^\d+(?:\.\d{0,2})?$/.test(unsigned)) {
    throw new Error("Enter a valid Rupee amount with at most 2 decimal places");
  }
  const [rupeesStr, paiseStr = ""] = unsigned.split(".");
  const rupees = BigInt(rupeesStr || "0");
  const paise = BigInt(paiseStr.padEnd(2, "0"));
  const total = rupees * 100n + paise;
  const signed = neg ? -total : total;
  return Number(signed);
}

export interface TaxEntityDto {
  pan_entity_id: string;
  entity_code: string;
  display_label: string;
  masked_pan: string;
  openbao_secret_ref: string;
  entity_type: "INDIVIDUAL" | "HUF" | string;
  default_tax_regime: "NEW_115BAC" | "OLD" | string;
  opted_out_44ad_prior_5y: boolean;
  taxpayer_surcharge_slab_bps: number;
  ca_profile_confirmed: boolean;
}

export interface TaxFySettingsDto {
  fy_label: string;
  entity_code: string;
  icai_legacy_opt_prem: boolean;
  tax_regime_override: string | null;
  other_slab_income_paise: number;
  filed_within_sec_139_1: boolean;
  digital_txn_pct_bps: number;
  contract_notes_months_json: Record<string, number>;
}

export interface AdvanceTaxQuarterDto {
  quarter: number;
  required_pct_bps: number;
  cumulative_required_paise: number;
  cumulative_paid_paise: number;
  shortfall_paise: number;
  sec_234c_interest_paise: number;
}

export interface BrokerBreakdownDto {
  broker_id: number;
  broker_name: string;
  trade_count: number;
  net_pnl_paise: number;
  icai_turnover_paise: number;
  charges_paise: number;
}

export interface TaxSnapshotSummaryDto {
  snapshot_id: string;
  version_num: number;
  state: string;
  export_manifest_sha256: string;
  pack_size_bytes: number;
  itr_ack_number: string | null;
  locked_at_utc: string;
}

export interface TaxFySummaryDto {
  fy_label: string;
  pan_masked: string;
  entity_code: string;
  stcg_pre_budget_paise: number;
  stcg_post_budget_paise: number;
  ltcg_pre_budget_paise: number;
  ltcg_post_budget_paise: number;
  total_cg_tax_paise: number;
  total_icai_turnover_paise: number;
  speculative_net_pnl_paise: number;
  speculative_icai_turnover_paise: number;
  non_speculative_net_pnl_paise: number;
  non_speculative_icai_turnover_paise: number;
  stt_deducted_36_1_xv_paise: number;
  tax_audit_required: boolean;
  sec_44ab_alert: string;
  sec_44ab_threshold_paise: number;
  total_expenses_paise: number;
  slab_tax_total_paise: number;
  total_tax_liability_paise: number;
  total_advance_tax_paid_paise: number;
  total_advance_tax_interest_paise: number;
  blocking_unresolved_diffs: number;
  locked_version: number;
  snapshot_state: string;
  last_manifest_sha256: string | null;
  active_tax_regime: string;
  advance_tax_quarters: AdvanceTaxQuarterDto[];
  broker_breakdowns: BrokerBreakdownDto[];
  snapshots: TaxSnapshotSummaryDto[];
  settings: TaxFySettingsDto;
  ais_tis_reconciled_clean: boolean | null;
}

export interface TaxReconDiffDto {
  diff_id: string;
  broker_id: number;
  diff_kind: string;
  delta_paise: number;
  details_json: Record<string, unknown>;
  resolved: boolean;
  resolution_action: string | null;
  resolved_by_note: string | null;
}

export interface TaxExpenseItemDto {
  expense_id: string;
  category: string;
  amount_paise: number;
  incurred_date_ist: string;
  receipt_sha256: string;
  vendor_name: string;
  invoice_ref: string;
  status: string;
  notes: string;
}

export interface TaxTlhOpportunityDto {
  isin: string;
  open_qty: number;
  gain_class: string;
  cost_basis_paise: number;
  market_value_paise: number;
  unrealized_loss_paise: number;
  estimated_tax_offset_paise: number;
}

export interface CsvPreviewRowDto {
  detected_format: string;
  total_rows: number;
  would_insert: number;
  duplicate_rows: number;
  brokerage_paise: number;
  stt_paise: number;
  invalid_rows: number;
  first_error: string | null;
}

export interface TaxImportCsvRespDto {
  fy_label: string;
  inserted: number;
  skipped_duplicates: number;
  new_diffs: number;
  preview?: CsvPreviewRowDto;
}

export interface SpeculativeBreakdownDto {
  fy_label: string;
  entities: string[];
  active_entity: string;
  speculative_intraday_net_paise: number;
  speculative_icai_turnover_paise: number;
  non_speculative_fno_mcx_net_paise: number;
  non_speculative_icai_turnover_paise: number;
  stt_deducted_36_1_xv_paise: number;
}

export interface AisTisVarianceRowDto {
  category: string;
  ais_reported_paise: number;
  truefill_booked_paise: number;
  delta_paise: number;
  exceeds_1_inr: boolean;
}

export interface AisTisReconciliationDto {
  fy_label: string;
  active_entity: string;
  reconciled_clean: boolean;
  rows: AisTisVarianceRowDto[];
}

export function taxListEntities(): Promise<{ total: number; entities: TaxEntityDto[] }> {
  return requestJson("/api/v1/tax/entities");
}

export function taxCreateEntity(payload: {
  entity_code: string;
  display_label: string;
  raw_pan?: string;
  masked_pan?: string;
  openbao_secret_ref: string;
  entity_type: "INDIVIDUAL" | "HUF";
  default_tax_regime: "NEW_115BAC" | "OLD";
}): Promise<TaxEntityDto> {
  return requestJson("/api/v1/tax/entities", {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function taxGetSummary(fyLabel: string, entity = "PRIMARY"): Promise<TaxFySummaryDto> {
  return requestJson(
    `/api/v1/tax/fy/${encodeURIComponent(fyLabel)}/summary?entity=${encodeURIComponent(entity)}`,
  );
}

export function taxListDiffs(
  fyLabel: string,
  entity = "PRIMARY",
  status: "ALL" | "OPEN" | "RESOLVED" = "ALL",
): Promise<{ fy_label: string; blocking_unresolved_diffs: number; diffs: TaxReconDiffDto[] }> {
  return requestJson(
    `/api/v1/tax/fy/${encodeURIComponent(fyLabel)}/diffs?entity=${encodeURIComponent(entity)}&status=${status}`,
  );
}

export function taxResolveDiff(
  fyLabel: string,
  diffId: string,
  payload: {
    action: "ACCEPT_BROKER" | "KEEP_TRUEFILL" | "MARK_REVIEWED" | "REIMPORTED" | "OPENING_LOT_ADDED";
    note: string;
    entity?: string;
  },
): Promise<{ diff_id: string; blocking_unresolved_diffs: number }> {
  return requestJson(
    `/api/v1/tax/fy/${encodeURIComponent(fyLabel)}/diffs/${encodeURIComponent(diffId)}/resolve`,
    {
      method: "POST",
      body: JSON.stringify(payload),
    },
  );
}

export function taxImportCsv(
  fyLabel: string,
  csvText: string,
  options: {
    format?: "DHAN" | "ZERODHA" | "FYERS" | "NORMALIZED";
    entity?: string;
    preview?: boolean;
    openingLots?: boolean;
  } = {},
): Promise<TaxImportCsvRespDto> {
  const qs = new URLSearchParams();
  if (options.format) qs.set("format", options.format);
  if (options.entity) qs.set("entity", options.entity);
  if (options.preview) qs.set("preview", "true");
  if (options.openingLots) qs.set("opening_lots", "true");
  return requestJson(`/api/v1/tax/fy/${encodeURIComponent(fyLabel)}/import-csv?${qs.toString()}`, {
    method: "POST",
    headers: { "Content-Type": "text/csv" },
    body: csvText,
  });
}

export function taxListExpenses(
  fyLabel: string,
  entity = "PRIMARY",
): Promise<{ fy_label: string; total_posted_paise: number; expenses: TaxExpenseItemDto[] }> {
  return requestJson(
    `/api/v1/tax/fy/${encodeURIComponent(fyLabel)}/expenses?entity=${encodeURIComponent(entity)}`,
  );
}

export function taxAddExpense(
  fyLabel: string,
  payload: {
    category: "DATA_FEED" | "VPS_INTERNET" | "HARDWARE_DEPR" | "ADVISORY_CA" | "SOFTWARE" | "OTHER";
    amount_paise: number;
    incurred_date_ist: string;
    receipt_sha256: string;
    notes: string;
    vendor_name?: string;
    invoice_ref?: string;
    status?: "POSTED" | "DRAFT";
    entity?: string;
  },
): Promise<{ expense_id: string; fy_label: string; amount_paise: number }> {
  return requestJson(`/api/v1/tax/fy/${encodeURIComponent(fyLabel)}/expenses`, {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function taxAddChallan(
  fyLabel: string,
  payload: {
    quarter: number;
    amount_paise: number;
    paid_date_ist: string;
    bsr_code: string;
    challan_serial_no: string;
    notes?: string;
    entity?: string;
  },
): Promise<{ challan_id: string; fy_label: string; quarter: number; amount_paise: number }> {
  return requestJson(`/api/v1/tax/fy/${encodeURIComponent(fyLabel)}/challans`, {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function taxAddCarryForwardLoss(
  fyLabel: string,
  payload: {
    origin_fy_start_year: number;
    head: "SPECULATIVE" | "NON_SPECULATIVE" | "STCL" | "LTCL";
    remaining_paise: number;
    filed_within_sec_139_1: boolean;
    entity?: string;
  },
): Promise<{ fy_label: string; eligible_for_setoff: boolean }> {
  return requestJson(`/api/v1/tax/fy/${encodeURIComponent(fyLabel)}/carry-forward-losses`, {
    method: "POST",
    body: JSON.stringify(payload),
  });
}

export function taxUpdateSettings(
  fyLabel: string,
  payload: Partial<Omit<TaxFySettingsDto, "fy_label" | "entity_code">> & { entity?: string },
): Promise<TaxFySettingsDto> {
  return requestJson(`/api/v1/tax/fy/${encodeURIComponent(fyLabel)}/settings`, {
    method: "PATCH",
    body: JSON.stringify(payload),
  });
}

export function taxUploadAisTisJson(
  fyLabel: string,
  jsonText: string,
  entity = "PRIMARY",
): Promise<{
  fy_label: string;
  entity_code: string;
  source_sha256_hex: string;
  reconciled_clean: boolean;
  report_json: Record<string, unknown>;
}> {
  return requestJson(
    `/api/v1/tax/fy/${encodeURIComponent(fyLabel)}/ais-tis-reconcile?entity=${encodeURIComponent(entity)}`,
    {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: jsonText,
    },
  );
}

export function taxGetTlhRadar(
  fyLabel: string,
  entity = "PRIMARY",
): Promise<{
  fy_label: string;
  entity_code: string;
  informational_only: boolean;
  opportunities: TaxTlhOpportunityDto[];
}> {
  return requestJson(
    `/api/v1/tax/fy/${encodeURIComponent(fyLabel)}/tlh-radar?entity=${encodeURIComponent(entity)}`,
  );
}

export function taxGetSpeculativeBreakdown(
  fyLabel: string,
  entity = "PRIMARY",
): Promise<SpeculativeBreakdownDto> {
  return requestJson(
    `/api/v1/tax/speculative-breakdown?fy=${encodeURIComponent(fyLabel)}&entity=${encodeURIComponent(entity)}`,
  );
}

export function taxGetAisTisReconciliation(
  fyLabel: string,
  entity = "PRIMARY",
): Promise<AisTisReconciliationDto> {
  return requestJson(
    `/api/v1/tax/ais-tis-reconciliation?fy=${encodeURIComponent(fyLabel)}&entity=${encodeURIComponent(entity)}`,
  );
}

export function taxLockFy(
  fyLabel: string,
  totpCode: string,
  payload: { reason: string; itr_ack_number?: string; entity?: string },
): Promise<{
  snapshot_id: string;
  fy_label: string;
  version_num: number;
  state: string;
  export_manifest_sha256: string;
  archive_filename: string;
}> {
  return requestJson(`/api/v1/tax/fy/${encodeURIComponent(fyLabel)}/lock`, {
    method: "POST",
    headers: { "X-TOTP-Code": totpCode.trim() },
    body: JSON.stringify(payload),
  });
}

export function taxAmendFy(
  fyLabel: string,
  totpCode: string,
  payload: { reason: string; entity?: string },
): Promise<{
  superseded_snapshot_id: string | null;
  fy_label: string;
  previous_version: number;
  state: string;
}> {
  return requestJson(`/api/v1/tax/fy/${encodeURIComponent(fyLabel)}/amend`, {
    method: "POST",
    headers: { "X-TOTP-Code": totpCode.trim() },
    body: JSON.stringify(payload),
  });
}

export function taxExportPackUrl(fyLabel: string, entity = "PRIMARY", file?: string): string {
  const qs = new URLSearchParams({ entity });
  if (file) qs.set("file", file);
  return `/api/v1/tax/fy/${encodeURIComponent(fyLabel)}/export-pack?${qs.toString()}`;
}

// ---------------------------------------------------------------------------
// Trade Journal & Decision Ledger (Paper 08.1–08.17, 19.6, 19.8)
// ---------------------------------------------------------------------------

export interface JournalRollupRowApi {
  calendar_mode: string;
  period_type: string;
  period_key: string;
  group_by_dim: string;
  group_by_val: string;
  trade_count: number;
  win_count: number;
  loss_count: number;
  win_rate_bps: number;
  gross_pnl_paise: number;
  total_fees_paise: number;
  total_slippage_paise: number;
  net_pnl_paise: number;
  profit_factor_bps: number;
  expectancy_paise: number;
  max_drawdown_paise: number;
  avg_entry_efficiency_bps: number;
  avg_exit_efficiency_bps: number;
}

export interface JournalRollupsRespApi {
  period: string;
  calendar: string;
  group_by: string;
  rows: JournalRollupRowApi[];
}

export interface JournalCalendarDayApi {
  date: string;
  trade_count: number;
  win_count: number;
  net_pnl_paise: number;
  total_fees_paise: number;
}

export interface JournalAnalyticsSummaryApi {
  period: string;
  calendar: string;
  mode: string;
  trade_count: number;
  win_count: number;
  loss_count: number;
  win_rate_bps: number;
  gross_pnl_paise: number;
  total_fees_paise: number;
  total_slippage_paise: number;
  net_pnl_paise: number;
  profit_factor_bps: number;
  max_drawdown_paise: number;
  avg_entry_efficiency_bps: number;
  avg_exit_efficiency_bps: number;
  avg_conviction_bps: number;
  cas_compliant_100pct: boolean;
  storage_footer: string;
  itemized_waterfall: Array<{ label: string; paise: number }>;
  broker_scorecards: Array<{
    broker: string;
    segment: string;
    live_funds_paise: number;
    trades: number;
    conviction_bps: number;
    fees_paise: number;
    slip_bps: number;
    rate_limit: string;
    tax_bucket: string;
  }>;
  symbol_breakdown: Array<{
    symbol: string;
    broker: string;
    long_paise: number;
    short_paise: number;
    slip_bps: number;
    short_margin: string;
    total_paise: number;
  }>;
  mood_breakdown: Array<{
    mood: string;
    trades: number;
    win_rate_bps: number;
    net_paise: number;
  }>;
  monthly_matrix: Array<{
    month: string;
    net_paise: number;
    win_rate_bps: number;
    note: string;
  }>;
}

export interface JournalLeaksAndReconciliationApi {
  timing_leaks_paise: number;
  timing_leaks_count: number;
  if_followed_plan_paise: number;
  slippage_spikes_count: number;
  max_statement_diff_paise: number;
  open_mcx_count: number;
  skipped_counterfactual: {
    losses_dodged_paise: number;
    dodged_spread_paise: number;
    winners_missed_paise: number;
    manual_skips_paise: number;
    net_filter_value_paise: number;
  };
  plan_bridge: Array<{ label: string; paise: number }>;
  statement_diffs: Array<{
    broker: string;
    symbol: string;
    trade_id: string;
    truefill_net_paise: number;
    broker_note_net_paise: number;
    diff_paise: number;
    likely_cause: string;
  }>;
  exceptions: Array<{
    kind: string;
    title: string;
    score: string;
    delta_paise: number;
    detail: string;
  }>;
}

export interface LedgerDecisionRowApi {
  decision_id: string;
  mode: string;
  taken: boolean;
  block_reason: string;
  skip_count: number;
  strategy_id: string;
  instrument_id: string;
  net_pnl_paise: number;
  operator_tags: string[];
  operator_notes: string;
}

export interface LedgerDecisionPageApi {
  items: LedgerDecisionRowApi[];
  next_cursor?: string | null;
}

export interface LedgerExportHandleApi {
  export_id: string;
  format: string;
  row_count: number;
  sha256_hex: string;
  download_url?: string | null;
}

export function ledgerListDecisions(params?: {
  limit?: number;
  mode?: string;
  taken?: boolean;
  cursor?: string;
}): Promise<LedgerDecisionPageApi> {
  const qs = new URLSearchParams();
  if (params?.limit !== undefined) qs.set("limit", String(params.limit));
  if (params?.mode) qs.set("mode", params.mode);
  if (params?.taken !== undefined) qs.set("taken", String(params.taken));
  if (params?.cursor) qs.set("cursor", params.cursor);
  const q = qs.toString();
  return requestJson(q ? `/api/v1/ledger/decisions?${q}` : "/api/v1/ledger/decisions");
}

export function ledgerGetDecisionReplay(
  decisionId: string,
  includeGhostTicks = true,
): Promise<Record<string, unknown>> {
  return requestJson(
    `/api/v1/ledger/decisions/${encodeURIComponent(decisionId)}/replay?include_ghost_ticks=${includeGhostTicks}`,
  );
}

export function ledgerGetSimilarDecisions(
  decisionId: string,
  k = 20,
): Promise<Record<string, unknown>> {
  return requestJson(
    `/api/v1/ledger/decisions/${encodeURIComponent(decisionId)}/similar?k=${k}`,
  );
}

export function ledgerPostSimilarDecisions(
  decisionId: string,
  body: { k: number; mode_filter?: string; min_coverage_pct?: number },
): Promise<Record<string, unknown>> {
  return requestJson(
    `/api/v1/ledger/decisions/${encodeURIComponent(decisionId)}/similar`,
    { method: "POST", body: JSON.stringify(body) },
  );
}

export function ledgerPatchDecisionTags(
  decisionId: string,
  body: { operator_tags: string[]; operator_notes: string },
): Promise<LedgerDecisionRowApi> {
  return requestJson(
    `/api/v1/ledger/decisions/${encodeURIComponent(decisionId)}/tags`,
    { method: "PATCH", body: JSON.stringify(body) },
  );
}

export function ledgerGetLatestPostmortem(): Promise<{
  cadence: string;
  window_label: string;
  markdown: string;
  hallucination_guard_passed: boolean;
}> {
  return requestJson("/api/v1/ledger/postmortems/latest");
}

export function ledgerCreateExport(body: {
  format: "CSV" | "NDJSON" | "PARQUET";
  mode_filter?: string;
}): Promise<LedgerExportHandleApi> {
  return requestJson("/api/v1/ledger/exports", {
    method: "POST",
    body: JSON.stringify(body),
  });
}

export function ledgerExportDownloadUrl(exportId: string): string {
  return `/api/v1/ledger/exports/${encodeURIComponent(exportId)}/download`;
}

export function journalGetRollups(params?: {
  period?: string;
  calendar?: string;
  group_by?: string;
  from?: string;
  to?: string;
}): Promise<JournalRollupsRespApi> {
  const qs = new URLSearchParams();
  if (params?.period) qs.set("period", params.period);
  if (params?.calendar) qs.set("calendar", params.calendar);
  if (params?.group_by) qs.set("group_by", params.group_by);
  if (params?.from) qs.set("from", params.from);
  if (params?.to) qs.set("to", params.to);
  const q = qs.toString();
  return requestJson(q ? `/api/v1/journal/rollups?${q}` : "/api/v1/journal/rollups");
}

export function journalGetCalendar(): Promise<{ days: JournalCalendarDayApi[] }> {
  return requestJson("/api/v1/journal/calendar");
}

export function journalGetAnalyticsSummary(params?: {
  period?: string;
  calendar?: string;
}): Promise<JournalAnalyticsSummaryApi> {
  const qs = new URLSearchParams();
  if (params?.period) qs.set("period", params.period);
  if (params?.calendar) qs.set("calendar", params.calendar);
  const q = qs.toString();
  return requestJson(
    q ? `/api/v1/journal/analytics/summary?${q}` : "/api/v1/journal/analytics/summary",
  );
}

export function journalGetLeaksAndReconciliation(): Promise<JournalLeaksAndReconciliationApi> {
  return requestJson("/api/v1/journal/leaks-and-reconciliation");
}

export function journalResyncReconciliation(): Promise<{
  synced: boolean;
  statements_checked: number;
  open_diffs_over_1_inr: number;
}> {
  return requestJson("/api/v1/journal/reconciliation/resync", { method: "POST" });
}

export function journalGetTimingCounterfactual(
  decisionId: string,
): Promise<Record<string, unknown>> {
  return requestJson(
    `/api/v1/journal/trades/${encodeURIComponent(decisionId)}/timing-counterfactual`,
  );
}

export function journalGetModelComparisons(): Promise<{
  rows: Array<{
    model_id: string;
    is_rule_only_baseline: boolean;
    trade_count: number;
    win_rate_bps: number;
    net_pnl_paise: number;
    ml_alpha_over_rule_only_paise: number;
    profit_factor_bps: number;
  }>;
}> {
  return requestJson("/api/v1/journal/comparisons/models");
}

export function journalGetStrategyComparisons(): Promise<{
  rows: Array<{
    strategy_id: string;
    trade_count: number;
    win_rate_bps: number;
    net_pnl_paise: number;
    total_slippage_paise: number;
    total_fees_paise: number;
    profit_factor_bps: number;
    expectancy_paise: number;
  }>;
}> {
  return requestJson("/api/v1/journal/comparisons/strategies");
}

export function journalGetRlEvolution(): Promise<{
  snapshots: Array<{
    snapshot_id: string;
    entity_kind: string;
    entity_id: string;
    generation_num: number;
    version_label: string;
    eval_window_end: string;
    win_rate_bps: number;
    profit_factor_bps: number;
    sharpe_100x: number;
    max_dd_bps: number;
    rl_episodes_trained: number;
    skipped_fraction_bps: number;
    net_pnl_paise: number;
    top_learned_adjustments: string[];
  }>;
}> {
  return requestJson("/api/v1/journal/rl-evolution");
}

export function journalPatchTradeTags(
  decisionId: string,
  body: { playbook_tags: string[]; mistake_tags: string[]; notes: string },
): Promise<{
  decision_id: string;
  playbook_tags: string[];
  mistake_tags: string[];
  notes: string;
  rollup_refresh_emitted: boolean;
}> {
  return requestJson(`/api/v1/journal/trades/${encodeURIComponent(decisionId)}/tags`, {
    method: "PATCH",
    body: JSON.stringify(body),
  });
}

export interface MonitorLogsSocketHandle {
  close: () => void;
}

/**
 * Open a live `150 ms` batched WebSocket stream to `/ws/v1/monitor/logs`.
 * Reconnects with capped exponential backoff unless closed by the caller or idle-locked.
 */
export function openMonitorLogsSocket(
  params: { service?: string; level?: string; trace_id?: string; q?: string },
  onBatch: (frame: MonitorLogBatchFrameDto) => void,
  onStateChange?: (state: MonitorWsStatus) => void,
): MonitorLogsSocketHandle {
  if (typeof window === "undefined" || typeof WebSocket === "undefined") {
    onStateChange?.("closed");
    return { close: () => {} };
  }

  let disposed = false;
  let attempt = 0;
  let socket: WebSocket | null = null;
  let retryTimer: ReturnType<typeof setTimeout> | null = null;

  const buildUrl = () => {
    const proto = window.location.protocol === "https:" ? "wss:" : "ws:";
    const q = new URLSearchParams();
    if (params.service && params.service !== "ALL") q.set("service", params.service);
    if (params.level && params.level !== "ALL") q.set("level", params.level);
    if (params.trace_id) q.set("trace_id", params.trace_id);
    if (params.q?.trim()) q.set("q", params.q.trim());
    const qs = q.toString();
    return `${proto}//${window.location.host}/ws/v1/monitor/logs${qs ? `?${qs}` : ""}`;
  };

  const connect = () => {
    if (disposed) return;
    onStateChange?.("connecting");
    try {
      socket = new WebSocket(buildUrl());
    } catch {
      onStateChange?.("error");
      scheduleRetry();
      return;
    }

    socket.onopen = () => {
      attempt = 0;
      onStateChange?.("open");
    };

    socket.onmessage = (event: MessageEvent) => {
      if (typeof event.data !== "string") return;
      try {
        const frame = JSON.parse(event.data) as MonitorLogBatchFrameDto;
        if (frame && Array.isArray(frame.lines)) {
          onBatch(frame);
        }
      } catch {
        // Ignore malformed frame
      }
    };

    socket.onerror = () => {
      onStateChange?.("error");
    };

    socket.onclose = (event: CloseEvent) => {
      if (disposed) {
        onStateChange?.("closed");
        return;
      }
      if (event.code === 4423 || event.code === 4001 || event.code === 4003) {
        onStateChange?.("locked");
        return;
      }
      onStateChange?.("closed");
      scheduleRetry();
    };
  };

  const scheduleRetry = () => {
    if (disposed) return;
    const delayMs = Math.min(10_000, 1_000 * 2 ** Math.min(attempt, 4));
    attempt += 1;
    retryTimer = setTimeout(connect, delayMs);
  };

  connect();

  return {
    close: () => {
      disposed = true;
      if (retryTimer !== null) {
        clearTimeout(retryTimer);
        retryTimer = null;
      }
      if (socket && (socket.readyState === WebSocket.OPEN || socket.readyState === WebSocket.CONNECTING)) {
        socket.close(1000, "operator navigated away");
      }
      socket = null;
    },
  };
}

// ============================================================================
// View 14 · This Machine & Backup (`/machine`, Paper 14.1–14.10)
// ============================================================================

export interface AutoScaleTierDto {
  tier_name: string;
  raw_buffer_label: string;
  cache_label: string;
  local_ai_note: string;
  is_active: boolean;
  bar_pct: number;
}

export interface HostWarningDto {
  id: string;
  tone: "warn" | "danger" | "info" | "neutral" | string;
  condition: string;
  status_label: string;
  safety_behavior: string;
  active: boolean;
  observed_at: string;
}

export interface HostSessionLockDto {
  lock_state: string;
  lock_epoch: number;
  holder_host_id: string;
  conflict_detected: boolean;
  conflict_holder?: string | null;
  last_seen_at: string;
}

export interface HostProbeHistoryRowDto {
  probe_id: string;
  recorded_at: string;
  hardware_label: string;
  ram_gb: number;
  free_disk_gb: number;
  compute_backend: string;
  tier_name: string;
}

export interface HostRuntimeProfileDto {
  host_fingerprint: string;
  hardware_label: string;
  os: string;
  arch: string;
  cpu_cores: number;
  cpu_usage_pct: number;
  total_ram_gb: number;
  used_ram_tenths_gb: number;
  ram_usage_pct: number;
  total_disk_gb: number;
  free_disk_gb: number;
  disk_used_pct: number;
  free_disk_pct: number;
  compute_backend: string;
  compute_mode_label: string;
  has_metal: boolean;
  on_battery: boolean;
  is_fanless: boolean;
  raw_buffer_days: number;
  search_cache_gib: number;
  active_disk_cap_gb: number;
  local_ai_eligible: boolean;
  local_ai_ram_gate_gb: number;
  local_ai_status_label: string;
  first_time_setup_needed: boolean;
  auto_scale_tiers: AutoScaleTierDto[];
  warnings: HostWarningDto[];
  session_lock: HostSessionLockDto;
  probe_history: HostProbeHistoryRowDto[];
  env_auto_path: string;
  last_probed_at: string;
}

export interface StorageProfileCardDto {
  profile_name: string;
  path_label: string;
  used_gb: number;
  cap_gb: number;
  status: string;
  note: string;
}

export interface UsbVaultStatusDto {
  mounted: boolean;
  label: string;
  vault_path: string;
  encryption_label: string;
  last_backup_at?: string | null;
  last_verified_at?: string | null;
  last_verified_ok: boolean;
  bundle_count: number;
  total_size_mb: number;
  checksum_sample?: string | null;
}

export interface CloudRemoteStatusDto {
  remote_id: string;
  display_name: string;
  enabled: boolean;
  encrypted: boolean;
  status: string;
  last_sync_at?: string | null;
  stored_files: number;
  stored_size_mb: number;
  safe_to_disconnect: boolean;
}

export interface HostStorageProfilesRespDto {
  profiles: StorageProfileCardDto[];
  usb_vault: UsbVaultStatusDto;
  cloud_remotes: CloudRemoteStatusDto[];
  nightly_sync_schedule_ist: string;
  sunday_drill_schedule_ist: string;
  bandwidth_cap_label: string;
}

export interface TransferStageDto {
  stage: string;
  status: string;
  progress_pct: number;
  throughput_mb_s: number;
  detail: string;
}

export interface PortableExportRespDto {
  bundle_id: string;
  bundle_relative_path: string;
  sha256_manifest: string;
  size_bytes: number;
  lock_epoch: number;
  exported_at: string;
  stages: TransferStageDto[];
}

export interface PortableImportRespDto {
  restored: boolean;
  bundle_relative_path: string;
  verified_files: number;
  previous_epoch: number;
  new_lock_epoch: number;
  imported_at: string;
  stages: TransferStageDto[];
}

export interface MigrateOffRemoteRespDto {
  remote_id: string;
  files_copied: number;
  verified_blake3_matches: number;
  disconnected: boolean;
  zero_loss_verified: boolean;
  completed_at: string;
  stages: TransferStageDto[];
}

export interface VaultVerifyRespDto {
  verified: boolean;
  files_checked: number;
  checksum_mismatches: number;
  detail: string;
  checked_at: string;
}

export interface RestoreDrillRecordDto {
  drill_id: string;
  executed_at: string;
  trigger: string;
  outcome: "PASSED" | "FAILED_TAMPER" | string;
  files_restored: number;
  duration_ms: number;
  blake3_verified: boolean;
  alert_severity?: string | null;
  summary: string;
}

export interface RestoreDrillsListDto {
  drills: RestoreDrillRecordDto[];
  last_passed_at?: string | null;
  total_passed: number;
  total_failed: number;
}

export interface ComputeParityRunDto {
  run_id: string;
  recorded_at: string;
  service_name: string;
  chip_id: string;
  backend_active: string;
  black76_max_rel_err: number;
  indicator_max_rel_err: number;
  bootstrap_ks_pvalue: number;
  amx_cov_max_abs_err: number;
  infer_max_abs_err: number;
  unaligned_copy_total: number;
  passed: boolean;
  p1_alert_code?: string | null;
  black76_opts_per_sec: number;
  parquet_scan_ms: number;
  kernel_tick_p99_us: number;
  ssd_write_mb_per_sec: number;
  memory_free_gb: number;
  total_memory_gb: number;
  pack_speed_ticks_per_sec: number;
  backup_drive_status: string;
  backup_last_verified_days_ago: number;
  duration_ms: number;
}

export interface ChaosScorecardRowDto {
  drill_id: string;
  title: string;
  category: string;
  severity: string;
  status: string;
  last_run_at: string;
  recovery_ms: number;
  invariant_verified: string;
}

export interface ChaosScorecardsListDto {
  read_only: boolean;
  total_drills: number;
  passed_drills: number;
  rows: ChaosScorecardRowDto[];
}

export interface RecommendedMlxTierDto {
  ram_tier: string;
  checkpoint_id: string;
  approx_ram: string;
  engine_note: string;
}

export interface GuardrailedAiJobDto {
  job_name: string;
  guardrail: string;
  pure_rust_fallback: string;
}

export interface LocalAiEngineConfigDto {
  preset: string;
  base_url: string;
  model: string;
  reachable?: boolean;
  strip_thinking: boolean;
  strict_json_schema: boolean;
  pure_rust_fallback_active: boolean;
  live_order_access: boolean;
  effective_container_url: string;
  recommended_model: string;
  rate_limit_rpm: number;
  timeout_secs: number;
  has_local_api_key: boolean;
  ac_only_guardrail: boolean;
  last_probe_at?: string | null;
  last_probe_reachable?: boolean | null;
  last_probe_latency_ms?: number | null;
  discovered_models: string[];
  recommended_tiers: RecommendedMlxTierDto[];
  guardrailed_jobs: GuardrailedAiJobDto[];
}

export interface ProbeAiEngineRespDto {
  reachable: boolean;
  probed_url: string;
  latency_ms: number;
  loaded_models: string[];
  detail: string;
  pure_rust_fallback_ready: boolean;
}

export interface UpdateAiEngineReqDto {
  preset: string;
  base_url: string;
  model: string;
  strip_thinking: boolean;
  strict_json_schema: boolean;
  optional_api_key?: string;
  rate_limit_rpm?: number;
  timeout_secs?: number;
  ac_only_guardrail?: boolean;
}
