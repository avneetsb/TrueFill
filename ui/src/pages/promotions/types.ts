import type {
  GovDossierCheckDto,
  GovMatrixCellDto,
  GovPromotionRulesDto,
} from "@/lib/api";

export type PromotionsTab =
  | "matrix"
  | "live"
  | "watch"
  | "migrations"
  | "retired"
  | "history";

export const PLAIN_STAGE_LABELS: Record<string, string> = {
  CANDIDATE: "Practice Tracking",
  PAPER_SHADOW: "Practice Tracking",
  PENDING_GATE: "Ready for Review",
  MICRO_LIVE: "Small Live",
  LIMITED_LIVE: "Medium Live",
  FULL_LIVE: "Full Live",
  PROBATION: "Watchlist",
  DRAIN_ONLY: "Winding Down",
  DEMOTED_TO_SHADOW: "Back to Practice",
  RETIRED: "Retired",
};

export const STEP_LADDER_STAGES = [
  { key: "PAPER_SHADOW", label: "Practice Tracking" },
  { key: "PENDING_GATE", label: "Ready for Review" },
  { key: "MICRO_LIVE", label: "Small Live" },
  { key: "LIMITED_LIVE", label: "Medium Live" },
  { key: "FULL_LIVE", label: "Full Live" },
] as const;

export const DEFAULT_RULES: GovPromotionRulesDto = {
  min_practice_days: 10,
  min_completed_trades: 30,
  max_drawdown_bps: 1500,
  max_slippage_drift_bps: 15,
  max_win_rate_drift_bps: 500,
  max_portfolio_corr_bps: 6500,
  min_cash_headroom_bps: 2000,
  min_cash_buffer_multiple_bps: 25000,
  watchlist_auto_halve_dip_bps: 800,
  retirement_cooldown_days: 30,
};

export function plainStageLabel(stage: string): string {
  return PLAIN_STAGE_LABELS[stage] ?? stage;
}

export function stageBadgeTone(
  stage: string,
): "default" | "secondary" | "destructive" | "outline" {
  if (stage === "FULL_LIVE" || stage === "LIMITED_LIVE" || stage === "MICRO_LIVE") {
    return "default";
  }
  if (stage === "DRAIN_ONLY" || stage === "RETIRED") {
    return "destructive";
  }
  if (stage === "PROBATION" || stage === "PENDING_GATE") {
    return "secondary";
  }
  return "outline";
}

export function formatPaiseToInr(paise: number): string {
  const neg = paise < 0;
  const rupees = Math.round(Math.abs(paise) / 100);
  const formatted = rupees.toLocaleString("en-IN");
  return `${neg ? "-" : ""}₹${formatted}`;
}

export function formatBpsPct(bps: number): string {
  return `${(bps / 100).toFixed(2)}%`;
}

export function isLiveStage(stage: string): boolean {
  return stage === "MICRO_LIVE" || stage === "LIMITED_LIVE" || stage === "FULL_LIVE";
}

export function isWatchOrDrainStage(stage: string): boolean {
  return stage === "PROBATION" || stage === "DRAIN_ONLY";
}

export function checksPassCount(checks: GovDossierCheckDto[]): number {
  return checks.filter((c) => c.passed).length;
}

export function rulesLoosen(
  next: GovPromotionRulesDto,
  prev: GovPromotionRulesDto,
): boolean {
  return (
    next.min_practice_days < prev.min_practice_days ||
    next.min_completed_trades < prev.min_completed_trades ||
    next.max_drawdown_bps > prev.max_drawdown_bps ||
    next.max_slippage_drift_bps > prev.max_slippage_drift_bps ||
    next.max_win_rate_drift_bps > prev.max_win_rate_drift_bps ||
    next.max_portfolio_corr_bps > prev.max_portfolio_corr_bps ||
    next.min_cash_headroom_bps < prev.min_cash_headroom_bps ||
    next.min_cash_buffer_multiple_bps < prev.min_cash_buffer_multiple_bps ||
    next.watchlist_auto_halve_dip_bps > prev.watchlist_auto_halve_dip_bps ||
    next.retirement_cooldown_days < prev.retirement_cooldown_days
  );
}

export function mapLegacyStage(stage: string): string {
  return stage;
}

export function cellKey(cell: Pick<GovMatrixCellDto, "strategy_id" | "broker_account_id">): string {
  return `${cell.strategy_id}::${cell.broker_account_id}`;
}
