import { formatBpsPct, formatPaiseCompactInr, formatPaiseInr } from "@/lib/api";

export const PROFIT_COLOR = "var(--color-profit)";
export const LOSS_COLOR = "var(--color-loss)";
export const WARN_COLOR = "var(--color-warn, #e69f00)";
export const MUTED_COLOR = "var(--color-text-muted, #94a3b8)";

const REGIME_LABELS: Record<string, string> = {
  TRENDING_LOW_VOL: "Steady Trend",
  TRENDING_HIGH_VOL: "Fast Trend",
  RANGE_BOUND: "Calm Range",
  LOW_VOL_RANGE: "Calm Range",
  HIGH_VOL_TREND_UP: "Strong Rally",
  HIGH_VOL_CRASH: "Sharp Selloff",
  EVENT_IV_CRUSH: "Post-Event Cooling",
  EXPIRY_PIN_CHOP: "Expiry Day Range",
  VOL_SPIKE: "High Volatility Spike",
};

const SKIP_REASON_LABELS: Record<string, string> = {
  NONE: "Executed",
  SPREAD_TOO_WIDE: "Wide Quote Spread",
  DAILY_LOSS_CAP: "Daily Loss Limit",
  CAS_WINDOW: "Auction Lockout",
  RATE_LIMIT: "Exchange Rate Cap",
  LOW_CONVICTION: "Below Confidence Floor",
  MARGIN_CAP: "Margin Cushion Guard",
  MWPL_BAN: "Market Ban List",
};

const STRATEGY_LABELS: Record<string, string> = {
  "strat-orb-nifty": "NIFTY Opening Breakout",
  "strat-vwap-eq": "Stocks VWAP Reclaim",
  "gbdt-exit-v2": "Exit Timing Assistant v2",
  "cql-policy-v1": "Adaptive Learning Policy v1",
  RULE_ONLY_BASELINE: "Rules-Only Baseline",
  "NIFTY-ORB-CONDOR-V4": "NIFTY Opening Breakout",
  "BANKNIFTY-GAMMA-MEANREV": "BANKNIFTY Mean Reversion",
};

const BROKER_LABELS: Record<string, string> = {
  DHAN: "Dhan · F&O",
  ZERODHA: "Zerodha · Stocks",
  FYERS: "Fyers · Commodities",
  "1": "Dhan · F&O",
  "2": "Zerodha · Stocks",
  "3": "Fyers · Commodities",
};

const QUADRANT_LABELS: Record<string, string> = {
  OPTIMAL: "Sharp Entry & Exit",
  EARLY_PREMATURE: "Early Entry & Exit",
  GOOD_ENTRY_LEAKY_EXIT: "Good Entry, Left Profit Behind",
  CHASED_ENTRY_GREAT_RESCUE: "Late Entry, Strong Rescue",
};

const CADENCE_LABELS: Record<string, string> = {
  DAILY_NSE_BSE: "Daily Market Review",
  DAILY_MCX: "Daily Commodities Review",
  WEEKLY: "Weekly Summary",
  MONTHLY: "Monthly Summary",
  YEARLY_FY: "Financial Year Summary",
};

export function humanRegime(raw: string): string {
  return REGIME_LABELS[raw.toUpperCase()] ?? raw.replace(/_/g, " ").toLowerCase().replace(/\b\w/g, (c) => c.toUpperCase());
}

export function humanSkipReason(raw: string): string {
  return SKIP_REASON_LABELS[raw.toUpperCase()] ?? raw.replace(/_/g, " ").toLowerCase().replace(/\b\w/g, (c) => c.toUpperCase());
}

export function humanStrategy(raw: string): string {
  return STRATEGY_LABELS[raw] ?? raw;
}

export function humanBroker(raw: string): string {
  return BROKER_LABELS[raw.toUpperCase()] ?? raw;
}

export function humanQuadrant(raw: string): string {
  return QUADRANT_LABELS[raw.toUpperCase()] ?? raw.replace(/_/g, " ").toLowerCase().replace(/\b\w/g, (c) => c.toUpperCase());
}

export function humanCadence(raw: string): string {
  return CADENCE_LABELS[raw.toUpperCase()] ?? raw.replace(/_/g, " ").toLowerCase().replace(/\b\w/g, (c) => c.toUpperCase());
}

export function similarityMatchPct(distance: number): string {
  const clamped = Math.max(0, Math.min(1, 1 - distance));
  return `${Math.round(clamped * 100)}% match`;
}

export function pnlColor(paise: number): string {
  if (paise > 0) return PROFIT_COLOR;
  if (paise < 0) return LOSS_COLOR;
  return MUTED_COLOR;
}

export function formatSignedPaise(paise: number, compact = false): string {
  const formatted = compact ? formatPaiseCompactInr(Math.abs(paise)) : formatPaiseInr(Math.abs(paise));
  if (paise > 0) return `+${formatted}`;
  if (paise < 0) return `−${formatted}`;
  return formatted;
}

export function formatPfFromBps(bps: number): string {
  const whole = Math.floor(bps / 10_000);
  const frac = Math.floor((Math.abs(bps) % 10_000) / 100)
    .toString()
    .padStart(2, "0");
  return `${whole}.${frac}`;
}

export function formatEffPct(bps: number): string {
  return formatBpsPct(bps);
}

export function sanitizePlainText(raw: string): string {
  let out = raw.replace(/[<>]/g, "");
  // Loop until no dangerous URL scheme substring remains.
  let prev = "";
  while (out !== prev) {
    prev = out;
    out = out.replace(/(?:javascript|data|vbscript)\s*:/gi, "");
  }
  return out.trim();
}
