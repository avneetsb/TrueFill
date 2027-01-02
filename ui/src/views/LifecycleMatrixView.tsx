import { LivePromotionsPage } from "@/pages/promotions/LivePromotionsPage";
import type { GovMatrixCellDto } from "@/lib/api";

export interface DossierMachineCheck {
  name: string;
  passed: boolean;
  observed: string;
  required: string;
}

export interface StrategyBrokerCell {
  strategy_id: string;
  strategy_name: string;
  broker_label: "Dhan F&O" | "Zerodha EQ" | "Fyers MCX";
  stage: string;
  cert_hash_short: string | null;
  cert_expires_in_days: number | null;
  cash_headroom_pct: string;
  machine_checks_passed: boolean;
  checks: DossierMachineCheck[];
}

export interface LifecycleMatrixViewProps {
  initialCells?: StrategyBrokerCell[];
  initialSelectedIndex?: number | null;
  onNotify?: (msg: string) => void;
}

function parsePctToBps(raw: string): number {
  const num = Number.parseFloat(raw.replace("%", ""));
  return Number.isFinite(num) ? Math.round(num * 100) : 0;
}

function brokerIdFromLabel(label: StrategyBrokerCell["broker_label"]): number {
  if (label === "Zerodha EQ") return 2;
  if (label === "Fyers MCX") return 3;
  return 1;
}

function toGovMatrixCell(cell: StrategyBrokerCell): GovMatrixCellDto {
  const broker_id = brokerIdFromLabel(cell.broker_label);
  return {
    strategy_id: cell.strategy_id,
    strategy_name: cell.strategy_name,
    symbol: "NIFTY",
    broker_id,
    broker_label: cell.broker_label,
    broker_account_id:
      broker_id === 2
        ? "ZERODHA-EQ-01"
        : broker_id === 3
          ? "FYERS-MCX-01"
          : "DHAN-FNO-01",
    stage: cell.stage,
    plain_stage_label: cell.stage,
    active_cert_id: cell.cert_hash_short ? `cert-${cell.strategy_id}` : null,
    cert_hash_short: cell.cert_hash_short,
    cert_expires_in_days: cell.cert_expires_in_days,
    capital_cap_paise: 50_000_000,
    min_required_capital_paise: 125_000_000,
    max_lots: 4,
    pnl_30d_paise: 0,
    live_trading_days: 14,
    open_positions_count: 0,
    cusum_s_t_milli: 0,
    slippage_drift_bps: 2,
    losing_streak: 0,
    dip_from_peak_bps: 0,
    wind_down_elapsed_secs: null,
    wind_down_deadline_secs: 3600,
    pending_resize_blocked: false,
    pending_resize_summary: null,
    equity_curve_30_paise: [0, 120_000, 240_000, 180_000, 310_000],
    cash_headroom_bps: parsePctToBps(cell.cash_headroom_pct),
    cash_age_secs: 1,
    open_dossier_id: null,
    machine_checks_passed: cell.machine_checks_passed,
    checks: cell.checks.map((ck, idx) => ({
      check_id: `LEGACY_${idx + 1}`,
      title: ck.name,
      passed: ck.passed,
      observed: ck.observed,
      required: ck.required,
    })),
  };
}

/**
 * View 9: Plain-English **Live Promotions** (`/lifecycle`, shortcuts `g 9` / `g p`).
 * Thin wrapper delegating to Paper `10.1`–`10.9` [`LivePromotionsPage`].
 */
export function LifecycleMatrixView({
  initialCells,
  initialSelectedIndex = 0,
  onNotify,
}: LifecycleMatrixViewProps) {
  return (
    <LivePromotionsPage
      initialCells={initialCells ? initialCells.map(toGovMatrixCell) : undefined}
      initialSelectedIndex={initialSelectedIndex}
      onNotify={onNotify}
    />
  );
}
