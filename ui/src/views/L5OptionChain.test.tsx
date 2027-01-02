import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { computeVirtualWindow, L5OptionChain } from "./L5OptionChain";
import type { OptionChainResponseDto, OptionChainRowDto } from "@/lib/api";

const INTERNAL_SPEC_CODE_RE = /\bC(?:0[1-9]|1[0-9]|2[0-7])\b/;
const FORBIDDEN_MANUAL_TRADE_LABELS = [
  "Buy Call",
  "Sell Call",
  "Place Manual Order",
  "Quick Trade",
  "Buy Now",
];
const FORBIDDEN_JARGON = [
  "TFWL",
  "BLAKE3",
  "pgvector",
  "HNSW",
  "BOCPD",
  "CompactL5",
  "Float16",
  "Valkey",
  "OpenBao",
  "PromQL",
];

function makeRow(
  strikeRupees: number,
  isAtm: boolean,
  provenance: string,
  crossed: boolean,
): OptionChainRowDto {
  const leg = {
    ltp_1e4: 1_250_000,
    bid_1e4: crossed ? 1_270_000 : 1_240_000,
    ask_1e4: crossed ? 1_230_000 : 1_260_000,
    oi: 220_000,
    volume: 330_000,
    iv_bps: 1_450,
    delta_1e4: 5_100,
    gamma_1e6: 1_200,
    theta_1e4: -14_500,
    vega_1e4: 82_000,
    gex_paise: 12_500_000,
    provenance,
    crossed_book: crossed,
    bids: Array.from({ length: 5 }, (_, i) => ({
      price_1e4: 1_240_000 - i * 500,
      qty: 150,
      orders: 4,
    })),
    asks: Array.from({ length: 5 }, (_, i) => ({
      price_1e4: 1_260_000 + i * 500,
      qty: 150,
      orders: 5,
    })),
  };
  return {
    strike_1e4: strikeRupees * 10_000,
    is_atm: isAtm,
    call: leg,
    put: { ...leg, delta_1e4: -4_900, crossed_book: false },
  };
}

function makeRichChain(): OptionChainResponseDto {
  return {
    exchange: "NSE",
    underlying: "NIFTY",
    expiry: "2026-12-31",
    spot_1e4: 245_000_000,
    atm_strike_1e4: 245_000_000,
    updated_at: "2026-12-30T09:15:00Z",
    rows: [
      makeRow(24_450, false, "LIVE_REAL", false),
      makeRow(24_500, true, "LIVE_REAL", false),
      makeRow(24_550, false, "HIST_REAL", false),
      makeRow(24_600, false, "BACKFILL_SYNTH", false),
      makeRow(24_650, false, "BACKFILL_SYNTH", true),
    ],
    snapshot_hash: "a".repeat(64),
    available_expiries: ["2026-12-31", "2027-01-07"],
    kpis: {
      spot_1e4: 245_000_000,
      prev_close_1e4: 244_500_000,
      spot_change_1e4: 500_000,
      spot_change_bps: 20,
      atm_iv_bps: 1_450,
      atm_iv_delta_bps: 42,
      iv_rank_pct: 38,
      pcr_oi_bps: 11_800,
      pcr_label: "Bullish Put Support",
      total_call_oi: 1_100_000,
      total_put_oi: 1_298_000,
      max_pain_1e4: 245_000_000,
      expected_move_1e4: 2_100_000,
      expected_low_1e4: 242_900_000,
      expected_high_1e4: 247_100_000,
      pin_risk_score_bps: 6_200,
      pin_risk_label: "Moderate Pin Risk",
    },
    svi: {
      calibrated: true,
      arbitrage_free: true,
      status_label: "Arbitrage-free smile fit",
      param_a: 0.002,
      param_b: 0.04,
      param_rho: -0.3,
      param_m: 0.0,
      param_sigma: 0.1,
      skew_25d_bps: 210,
      points: [
        {
          strike_1e4: 244_500_000,
          log_moneyness_bps: -20,
          market_iv_bps: 1_510,
          svi_iv_bps: 1_505,
          call_gex_paise: 10_000_000,
          put_gex_paise: -15_000_000,
          net_gex_paise: -5_000_000,
        },
        {
          strike_1e4: 245_000_000,
          log_moneyness_bps: 0,
          market_iv_bps: 1_450,
          svi_iv_bps: 1_450,
          call_gex_paise: 12_500_000,
          put_gex_paise: -12_000_000,
          net_gex_paise: 500_000,
        },
      ],
    },
    dealer_gex: {
      total_net_gex_paise: 12_500_000,
      call_wall_strike_1e4: 246_000_000,
      put_wall_strike_1e4: 244_000_000,
      zero_gamma_flip_1e4: 245_000_000,
      long_gamma_pct: 58,
      hedging_pressure_label: "Dealers Long Gamma — Volatility Dampening",
    },
    rule_meta: {
      as_of_date: "2026-12-30",
      broker_id: 1,
      broker_name: "Dhan",
      lot_size: 65,
      tick_size_1e4: 500,
      strike_step_1e4: 500_000,
      freeze_qty: 1_800,
      expiry_weekday: 2,
      expiry_weekday_label: "Tuesday",
      is_weekly_enabled: true,
      is_expiry_day: true,
      source_ref: "NSE_FAOP_70616",
      product_type: "MIS",
      session_phase: "CONTINUOUS",
      is_holiday: false,
      holiday_label: null,
      cas_lockout_window: "09:07–09:15 & 15:15–15:30 IST",
      auto_flatten_ist: "15:15 IST",
      mcx_close_ist: "23:30 IST",
      mcx_us_dst_active: true,
      stt_opt_sell_bps: 15,
      stt_fut_sell_bps: 5,
      fee_regime_label: "Budget 2026 STT (0.15% OPT / 0.05% FUT)",
      expiry_elm_active: true,
      expiry_elm_bps: 200,
      calendar_spread_benefit_paise: 0,
      base_span_margin_paise: 12_000_000,
      expiry_elm_addon_paise: 3_185_000,
      required_short_margin_paise: 15_185_000,
      live_broker_margin_paise: 15_310_000,
      enforced_margin_paise: 15_310_000,
      margin_source_label: "max(expiry ELM, live broker)",
    },
    theta_decay_curve: [
      { dte_days: 5, date_label: "T-5", theta_per_day_paise: -95_000, remaining_time_value_paise: 850_000 },
      { dte_days: 0, date_label: "Exp", theta_per_day_paise: -210_000, remaining_time_value_paise: 120_000 },
    ],
    active_strategy_payoff: {
      strategy_label: "Sample Defined-Risk Iron Condor",
      max_profit_paise: 420_000,
      max_loss_paise: -880_000,
      max_profit_unlimited: false,
      max_loss_unlimited: false,
      breakevens_1e4: [244_000_000, 246_000_000],
      pop_bps: 6_840,
      points: [
        { spot_1e4: 243_000_000, expiry_pnl_paise: -880_000, t0_pnl_paise: -300_000 },
        { spot_1e4: 245_000_000, expiry_pnl_paise: 420_000, t0_pnl_paise: 120_000 },
        { spot_1e4: 247_000_000, expiry_pnl_paise: -880_000, t0_pnl_paise: -300_000 },
      ],
    },
    mcx_contracts: [
      {
        symbol: "CRUDEOILM",
        display_name: "Crude Oil Mini",
        category: "Energy",
        lot_size: 10,
        status: "ALLOWED",
        reason: "Approved mini contract.",
        session_hours_ist: "09:00–23:30 IST",
        tender_ramp_label: "T-5: 25% · T-2: 100%",
        ctt_opt_sell_bps: 5,
        exchange_fee_per_lakh_paise: 4_180,
      },
      {
        symbol: "COTTON / KAPAS",
        display_name: "Cotton / Kapas (Agri)",
        category: "Agriculture",
        lot_size: 25,
        status: "BLOCKED",
        reason: "Excluded agriculture contract.",
        session_hours_ist: "09:00–17:00 IST",
        tender_ramp_label: null,
        ctt_opt_sell_bps: 0,
        exchange_fee_per_lakh_paise: 0,
      },
    ],
    upcoming_holidays: [
      { date: "2026-12-25", exchange: "NSE", session_type: "Full Holiday", label: "Christmas Day" },
    ],
    rule_history: [
      {
        effective_date: "2024-04-26",
        lot_size: 25,
        expiry_weekday_label: "Thursday",
        fee_regime_label: "STT 0.0625%",
        note: "Lot revised to 25.",
      },
      {
        effective_date: "2026-04-01",
        lot_size: 65,
        expiry_weekday_label: "Tuesday",
        fee_regime_label: "Budget 2026 STT 0.15%",
        note: "Current active schedule.",
      },
    ],
    completeness: {
      captured_pct_bps: 9_920,
      live_real_rows: 2,
      hist_real_rows: 1,
      backfill_synth_rows: 2,
      crossed_book_rows: 1,
      illiquid_legs: 1,
      open_gap_count: 1,
      snapshot_hash: "a".repeat(64),
      storage_live_annual_gb_x10: 150,
      storage_bootstrap_5yr_gb_x10: 290,
      storage_cap_gb: 45,
    },
  } as OptionChainResponseDto;
}

function assertCleanCopy(html: string) {
  expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
  for (const label of FORBIDDEN_MANUAL_TRADE_LABELS) {
    expect(html.toLowerCase()).not.toContain(label.toLowerCase());
  }
  for (const jargon of FORBIDDEN_JARGON) {
    expect(html).not.toContain(jargon);
  }
}

describe("L5OptionChain view", () => {
  it("windows 240+ option strikes without rendering the full list into DOM", () => {
    const win = computeVirtualWindow(241, 44, 520, 44 * 100, 6);
    expect(win.startIndex).toBe(94);
    expect(win.endIndex - win.startIndex).toBeLessThan(30);
    expect(win.topSpacerPx).toBe(94 * 44);
    expect(win.bottomSpacerPx).toBeGreaterThan(0);
  });

  it("renders backend-computed Greeks, provenance badges, crossed rows, KPIs, and zero jargon", () => {
    const html = renderToStaticMarkup(<L5OptionChain initialChain={makeRichChain()} />);
    expect(html).toContain("24,500.00");
    expect(html).toContain("Live Feed");
    expect(html).toContain("Historical");
    expect(html).toContain("Synthetic Fill");
    expect(html).toContain("Crossed Book");
    expect(html).toContain("14.50%");
    expect(html).toContain("0.5100");
    expect(html).toContain("₹1,25,000.00");
    expect(html).toContain("~15 GB/yr live");
    expect(html).toContain("45 GB cap on 256 GB SSD");
    assertCleanCopy(html);
  });

  it("renders all Option Chain modes cleanly without jargon or manual trade buttons", () => {
    const chain = makeRichChain();
    for (const mode of ["payoff", "warnings", "expiry", "mcx", "history"] as const) {
      const html = renderToStaticMarkup(<L5OptionChain initialChain={chain} initialMode={mode} />);
      assertCleanCopy(html);
    }
    const expiryHtml = renderToStaticMarkup(<L5OptionChain initialChain={chain} initialMode="expiry" />);
    expect(expiryHtml).toContain("Expiry +2% Extra Margin");
    const mcxHtml = renderToStaticMarkup(<L5OptionChain initialChain={chain} initialMode="mcx" />);
    expect(mcxHtml).toContain("CRUDEOILM");
    expect(mcxHtml).toContain("COTTON / KAPAS");
    expect(mcxHtml).toContain("Blocked");
    const emptyHtml = renderToStaticMarkup(<L5OptionChain initialEmptyState />);
    expect(emptyHtml).toContain("empty-holiday-state");
    const staleHtml = renderToStaticMarkup(
      <L5OptionChain initialChain={chain} initialStaleAgeMs={4_000} />,
    );
    expect(staleHtml).toContain("DATA PAUSED");
  });
});
