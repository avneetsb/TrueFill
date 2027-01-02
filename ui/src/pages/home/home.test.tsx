import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { HeaderSnapshotDto, PortfolioPnlDto, PositionSummaryDto } from "@/lib/api";
import { formatPaiseCompactInr } from "@/lib/api";
import { HomeView, type HomeData } from "./HomePage";
import { parseRupeesTo1e4 } from "./HomeModalsAndDrawers";
import { CapitalDonut, PnlCurve, curveCoordinates } from "./HomeSvgCharts";
import { snapshotToMetrics } from "@/shell/SafetyHeader";

const FORBIDDEN = /Buy Call|Sell Call|Place Manual Order|Quick Trade|Place Order|NRML|CNC|\bC(?:0[1-9]|1[0-9]|2[0-7])\b|RACE-|ARCH-|BLAKE3|Valkey|NATS/i;

function header(over: Partial<HeaderSnapshotDto> = {}): HeaderSnapshotDto {
  return {
    brokers: [
      {
        active_symbols: [], broker_id: 1, capital_stale: false, compliance_badges: ["Static IP OK"],
        conviction_pct: 80, current_scale_step: "Step 2", display_label: "Dhan", free_margin_paise: 5_000_000,
        haircut_deducted_paise: 0, house_money_locked: false, last_tick_age_ms: 20, live_cash_paise: 9_000_000,
        margin_used_bps: 3_000, min_required_capital_paise: 1, open_pnl_paise: 12_300, pledged_collateral_paise: 0,
        plain_explainer: "Index options only.", required_capital_paise: 1, scaling_pct: 50,
        segment_label: "Futures & Options", short_code: "DHAN", status: "CONNECTED", used_margin_paise: 1,
        ws_rtt_ms: 14,
      },
    ],
    cas_lockout_active: false, cas_lockout_message: "Auto-flat armed", cash_collateral_ratio_bps: 6_000,
    feed_age_ms: 100, margin_used_bps: 3_000, market_mood_label: "Calm Trend", market_session_phase: "LIVE_TRADING",
    net_delta_1e4: 1_200, net_gamma_1e4: -400, net_mtm_paise: 123_456, net_vega_paise: 185_000, open_pnl_paise: 1,
    partial_sync_count: 0, pending_approvals_count: 1, premarket_remaining_loss_paise: 10_770_000,
    premarket_risk_status: "DERIVED", realized_pnl_paise: 0, regime_prob_bps: 7_000, return_bps: 10,
    safety_state: "PAPER", server_ts_ist: "", server_ts_ms: 0, unacked_p0_count: 0, unacked_p1_count: 0,
    ...over,
  } as HeaderSnapshotDto;
}

function data(over: Partial<HomeData> = {}): HomeData {
  return { header: header(), status: null, pnl: null, positions: null, orders: [], premarket: null, top20: null, ...over };
}

describe("Home screen", () => {
  it("renders practice mode with brokers, empty positions and zero manual-trade controls", () => {
    const html = renderToStaticMarkup(<HomeView data={data()} onNavigate={() => {}} onRefresh={() => {}} onToast={() => {}} />);
    expect(html).toContain("Practice mode");
    expect(html).toContain("Dhan");
    expect(html).toContain("positions-empty");
    expect(html).toContain("orders-empty");
    expect(html).not.toMatch(FORBIDDEN);
  });

  it("shows the halted panel when the emergency stop is active", () => {
    const html = renderToStaticMarkup(
      <HomeView
        data={data({ header: header({ safety_state: "KILLED", killed_reason: "Operator stop" }) })}
        onNavigate={() => {}} onRefresh={() => {}} onToast={() => {}}
      />,
    );
    expect(html).toContain("Trading is stopped");
    expect(html).not.toContain("Switch to live");
  });

  it("shows the closed-market panel on a holiday and the pre-market panel before open", () => {
    const closed = renderToStaticMarkup(
      <HomeView data={data({ header: header({ market_session_phase: "MARKET_CLOSED_HOLIDAY", holiday_label: "Diwali" }) })}
        onNavigate={() => {}} onRefresh={() => {}} onToast={() => {}} />,
    );
    expect(closed).toContain("Markets are closed");
    expect(closed).toContain("Diwali");
    const pre = renderToStaticMarkup(
      <HomeView data={data({ header: header({ market_session_phase: "PRE_MARKET_CAS", cas_lockout_active: true }) })}
        onNavigate={() => {}} onRefresh={() => {}} onToast={() => {}} />,
    );
    expect(pre).toContain("Closing-auction pause");
  });

  it("renders positions with only risk-reducing actions", () => {
    const p = {
      position_id: "p1", symbol: "NIFTY 24500 CE", broker_label: "Dhan", qty_label: "1 lot", direction: "SHORT",
      avg_entry_1e4: 1_000_000, live_1e4: 900_000, stop_1e4: 1_200_000, open_pnl_paise: -5_000,
      legs: [], mode: "PAPER", status: "OPEN",
    } as unknown as PositionSummaryDto;
    const html = renderToStaticMarkup(
      <HomeView data={data({ positions: { items: [p], has_more: false, mode: "PAPER", total_open_count: 1, total_open_pnl_paise: -5_000 } })}
        onNavigate={() => {}} onRefresh={() => {}} onToast={() => {}} />,
    );
    expect(html).toContain("Tighten stop");
    expect(html).toContain("Close");
    expect(html).toContain("−₹50.00");
    expect(html).not.toMatch(FORBIDDEN);
  });

  it("scales chart coordinates with integer math only", () => {
    const pts = curveCoordinates([0, 100, -100, 50], 300, 100);
    expect(pts).toHaveLength(4);
    for (const [x, y] of pts) {
      expect(Number.isInteger(x)).toBe(true);
      expect(Number.isInteger(y)).toBe(true);
      expect(y).toBeGreaterThanOrEqual(0);
      expect(y).toBeLessThanOrEqual(100);
    }
    expect(renderToStaticMarkup(<PnlCurve points={[]} />)).toContain("pnl-curve-empty");
    expect(
      renderToStaticMarkup(<CapitalDonut slices={[{ label: "Cash", color_token: "cash", amount_paise: 1, share_bps: 6_000 } as PortfolioPnlDto["capital_split"][number]]} />),
    ).toContain("6000 4000");
  });

  it("formats compact rupees and parses stop prices without floats", () => {
    expect(formatPaiseCompactInr(1_234_500_000)).toBe("₹1.23 Cr");
    expect(formatPaiseCompactInr(45_000_000)).toBe("₹4.50 L");
    expect(formatPaiseCompactInr(-12_345)).toBe("−₹123.45");
    expect(parseRupeesTo1e4("24,500.25")).toBe(245_002_500);
    expect(parseRupeesTo1e4("abc")).toBeNull();
    expect(parseRupeesTo1e4("0")).toBeNull();
  });

  it("maps a server snapshot onto the safety header", () => {
    const m = snapshotToMetrics(header({ safety_state: "LIVE" }));
    expect(m.mode).toBe("LIVE");
    expect(m.brokers[0]?.name).toBe("Dhan");
    expect(m.unackedAlerts).toBe(1);
    expect(m.netDelta).toBe("+0.12");
  });
});
