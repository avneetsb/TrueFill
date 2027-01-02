import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { ScreenerUniverse } from "./ScreenerUniverse";
import type {
  ScreenerExcludedRespDto,
  ScreenerFnoHistoryRespDto,
  ScreenerScoresDto,
  ScreenerTierBudgetsDto,
  ScreenerUniverseDto,
} from "@/lib/api";

const INTERNAL_SPEC_CODE_RE = /\bC(?:0[1-9]|1[0-9]|2[0-3])\b/;
const MANUAL_TRADE_RE = /\b(place order|manual trade|buy now|sell now)\b/i;

function fixtureUniverse(): ScreenerUniverseDto {
  return {
    run_id: "01960000-0000-7000-8000-000000000301",
    universe_hash: "abcdef1234567890",
    updated_at: "2026-12-30T11:15:00Z",
    universe_status: "STEADY",
    next_review_ist: "Saturday 09:00 IST",
    tier_a_used: 12,
    tier_a_cap: 12,
    tier_b_used: 3,
    tier_b_cap: 30,
    tier_c_used: 0,
    tier_c_cap: 200,
    pinned_saturation_warn: false,
    funnel: {
      market_universe_count: 1420,
      active_top20_cap: 20,
      active_tier_a_count: 12,
      watchlist_backup_count: 30,
      excluded_count: 7,
    },
    storage_budget: {
      live_annual_mb: 15000,
      five_yr_bootstrap_mb: 29000,
      ssd_cap_mb: 45000,
      current_five_yr_used_mb: 28400,
      projected_annual_mb: 14800,
      trim_guard_active: false,
      raw_buffer_days: 7,
      losing_trials_ttl_days: 90,
      outer_wing_aged_days: 180,
      tier_b_aged_days: 180,
    },
    weights: {
      liquidity_bps: 3500,
      volatility_bps: 2500,
      tight_spreads_bps: 2000,
      clean_trend_bps: 2000,
      applies_at_label: "Next Weekly Swap",
      seven_factor_sum_bps: 10000,
    },
    broker_cards: [
      {
        broker_key: "dhan",
        display_name: "Dhan F&O",
        top_picks_count: 4,
        top20_queue_label: "Top 20 active",
        active_trade_symbol: "NIFTY",
        available_cash_paise: 120_000_000,
        can_fund: true,
        daily_data_bytes: 18_000_000,
        updated_ago_secs: 12,
        description: "Index and stock derivatives",
      },
    ],
    review_guards: [
      {
        guard_id: "dwell",
        guard_name: "14-Day Minimum Dwell",
        status_label: "CHECKED",
        severity: "ok",
        protection_summary: "Prevents rapid churn between Tier A and Tier B.",
        last_checked_ist: "Thu 14:22:04",
      },
    ],
    queued_swaps: [
      {
        swap_id: "swap-demo-1",
        broker_segment: "Zerodha EQ",
        out_canonical_id: "NSE:INFY:EQ:PERP:0:EQ",
        out_symbol_short: "INFY",
        out_score_bps: 7400,
        in_canonical_id: "NSE:TCS:EQ:PERP:0:EQ",
        in_symbol_short: "TCS",
        in_score_bps: 8100,
        score_gain_bps: 700,
        daily_bytes_delta: 200_000,
        out_has_open_position: false,
        out_reason: "Range-bound week",
        in_reason: "Tighter spreads and stronger range",
        decision_status: "QUEUED_FOR_SATURDAY",
      },
    ],
    members: [
      {
        canonical_id: "NFO:NIFTY:FUT:20261231:0:FUT",
        symbol_short: "NIFTY",
        instrument_key: 1001,
        rank: 1,
        broker_segment: "Dhan F&O",
        tier: "TIER_A_FULL_L5",
        composite_score_bps: 9_450,
        pin_reason: "LIVE_CERT",
        system_protected: true,
        dwell_days: 15,
      },
      {
        canonical_id: "NSE:SBIN:EQ:PERP:0:EQ",
        symbol_short: "SBIN",
        instrument_key: 2002,
        rank: 2,
        broker_segment: "Zerodha EQ",
        tier: "TIER_B_1S_L1",
        composite_score_bps: 8_010,
        pin_reason: "NONE",
        system_protected: false,
        dwell_days: 14,
      },
    ],
  };
}

function fixtureScores(): ScreenerScoresDto {
  return {
    run_id: "01960000-0000-7000-8000-000000000301",
    scores: [
      {
        canonical_id: "NFO:NIFTY:FUT:20261231:0:FUT",
        instrument_key: 1001,
        composite_score_bps: 9_450,
        tie_break_hash: 42,
        factors: {
          liquidity_turnover_bps: 9_800,
          spread_tightness_bps: 9_700,
          top5_depth_resilience_bps: 9_600,
          realized_vol_range_bps: 8_400,
          option_oi_density_bps: 9_900,
          margin_efficiency_bps: 9_100,
          edge_probe_bps: 8_800,
        },
        disqualifier_reason: null,
      },
    ],
  };
}

describe("ScreenerUniverse view (Paper 12.1–12.9)", () => {
  it("renders tier budgets, funnel, storage budget, mobile/tablet views, system locks, and 7-factor integer bps with zero jargon", () => {
    const html = renderToStaticMarkup(
      <ScreenerUniverse initialUniverse={fixtureUniverse()} initialScores={fixtureScores()} />,
    );
    expect(html).toContain("Symbol Picker");
    expect(html).toContain("12 / 12");
    expect(html).toContain("3 / 30");
    expect(html).toContain("Live Certified");
    expect(html).toContain("System Locked");
    expect(html).toContain("94.50%");
    expect(html).toContain("9800");
    expect(html).toContain("symbol-picker-funnel");
    expect(html).toContain("storage-budget-bar");
    expect(html).toContain("symbol-picker-mobile");
    expect(html).toContain("symbol-picker-tablet");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
    expect(html).not.toMatch(MANUAL_TRADE_RE);
  });

  it("renders Review Warnings, Excluded & Bans, 5-Yr F&O History, and Disk Budget tabs cleanly", () => {
    const excluded: ScreenerExcludedRespDto = {
      total: 1,
      hard_blocks: 1,
      temp_bans: 0,
      manual_excludes: 0,
      shortable_eq_callout: "Cash equities remain intraday MIS only.",
      items: [
        {
          symbol: "ZEEL",
          category: "F&O Ban",
          reason_code: "MWPL_BAN",
          segment: "Dhan F&O",
          block_severity: "HARD",
          effective_at_ist: "2026-12-30 08:30 IST",
          plain_english_reason: "MWPL exceeded 95% threshold.",
          operator_removable: false,
        },
      ],
    };
    const fno: ScreenerFnoHistoryRespDto = {
      pre_aug_2024: {
        era_label: "Pre Aug 2024",
        mqsos_paise: 100_000_000_000,
        mwpl_paise: 500_000_000_000,
        addv_paise: 10_000_000_000,
        psf_review_day: 25,
      },
      post_aug_2024: {
        era_label: "Post Aug 2024",
        mqsos_paise: 750_000_000_000,
        mwpl_paise: 1_500_000_000_000,
        addv_paise: 35_000_000_000,
        psf_review_day: 25,
      },
      lot_transitions: [
        {
          label: "NIFTY",
          exchange: "NSE",
          era_1: "50",
          era_2: "25",
          era_3: "75",
          expiry_cadence: "Weekly",
          rule_count: 3,
        },
      ],
      membership_events: [],
      multi_lot_callout: "Historical lot sizes are applied strictly point-in-time.",
    };
    const budgets: ScreenerTierBudgetsDto = {
      tier_a_used: 12,
      tier_a_cap: 12,
      tier_b_used: 30,
      tier_b_cap: 30,
      tier_c_used: 0,
      tier_c_cap: 200,
      storage_budget: fixtureUniverse().storage_budget!,
      per_symbol_disk: [
        {
          canonical_id: "NFO:NIFTY:FUT:20261231:0:FUT",
          symbol_short: "NIFTY",
          broker_segment: "Dhan F&O",
          tier: "TIER_A_FULL_L5",
          est_daily_bytes: 18_000_000,
          est_five_yr_bytes: 3_800_000_000,
          pin_reason: "LIVE_CERT",
          system_protected: true,
        },
      ],
    };

    const wHtml = renderToStaticMarkup(
      <ScreenerUniverse initialUniverse={fixtureUniverse()} initialTab="warnings" />,
    );
    expect(wHtml).toContain("14-Day Minimum Dwell");
    expect(wHtml).toContain("Zero-Gap Weekly Swap Handover");

    const eHtml = renderToStaticMarkup(
      <ScreenerUniverse
        initialUniverse={fixtureUniverse()}
        initialExcluded={excluded}
        initialTab="excluded"
      />,
    );
    expect(eHtml).toContain("ZEEL");
    expect(eHtml).toContain("Hard Blocks Cannot Be Overridden");

    const fHtml = renderToStaticMarkup(
      <ScreenerUniverse
        initialUniverse={fixtureUniverse()}
        initialFnoHistory={fno}
        initialTab="history"
      />,
    );
    expect(fHtml).toContain("Historical Lot-Size Transitions");
    expect(fHtml).toContain("Pre Aug 2024");

    const dHtml = renderToStaticMarkup(
      <ScreenerUniverse
        initialUniverse={fixtureUniverse()}
        initialTierBudgets={budgets}
        initialTab="disk"
      />,
    );
    expect(dHtml).toContain("Per-Symbol 5-Year Storage Footprint");
    expect(dHtml).toContain("3.8 GB");
    for (const html of [wHtml, eHtml, fHtml, dHtml]) {
      expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
      expect(html).not.toMatch(MANUAL_TRADE_RE);
    }
  });
});
