import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { StrategyDiscoveryPage } from "@/pages/strategy/StrategyDiscoveryPage";
import type { DiscoveryOverviewResponse, Top20QueueResponse } from "@/pages/strategy/types";

const FIXTURE_OVERVIEW: DiscoveryOverviewResponse = {
  total_tested: 1240,
  passed_all_6: 3,
  failed_count: 1237,
  avg_after_cost_sharpe_bps: 14500,
  active_shadow_slots: 1,
  max_shadow_slots: 10,
  worker_status: "Idle · Ready before market open",
  last_run_at: "2026-12-30T03:05:00+00:00",
  duplicate_checks_skipped: 318,
  compute_hours_saved: 42,
  global_unique_trials_n: 25000,
  funnel: [
    { label: "Tested", count: 1240, dropped: 0, drop_reason: "Generated overnight." },
    { label: "Paper-ready", count: 3, dropped: 1237, drop_reason: "Filtered safely." },
  ],
  scatter_points: [
    {
      strategy_id: "c0c0c0c0-c0c0-c0c0-c0c0-c0c0c0c0c0c0",
      label: "NIFTY Iron Condor",
      broker: "DHAN",
      return_bps: 1640,
      max_dd_bps: 640,
      status: "PASS",
    },
  ],
  coverage_cells: [
    {
      segment_label: "Dhan · Index F&O",
      family_label: "Iron Condor",
      status: "WINNER_FOUND",
      trials: 112,
      summary: "Weekly winner verified.",
    },
  ],
  winners: [
    {
      strategy_id: "c0c0c0c0-c0c0-c0c0-c0c0-c0c0c0c0c0c0",
      title: "NIFTY Iron Condor Weekly",
      broker: "DHAN",
      broker_label: "Dhan",
      segment: "Index & Stock F&O",
      product_rule: "Intraday MIS only",
      payoff_template: "IRON_CONDOR",
      fingerprint_12: "9a4f82e10b7d",
      after_cost_sharpe_bps: 14200,
      win_rate_bps: 6680,
      max_dd_bps: 640,
      oos_trades: 600,
      sparkline_bps: [0, 45, 92, 125, 190],
      rule_flow_steps: [
        { kind: "ENTRY", title: "Quiet trend check", detail: "Enters weekly spread safely." },
      ],
      fee_realism: {
        gross_profit_paise: 18450000,
        brokerage_paise: 960000,
        stt_paise: 1820000,
        exchange_stamp_gst_paise: 645000,
        slippage_paise: 1120000,
        net_profit_paise: 13905000,
        tax_note: "Budget 2026 rates included.",
      },
      unseen_months: [{ month: "Jul 26", return_bps: 185 }],
      six_stage_scorecard: [
        {
          stage: 1,
          name: "Minimum trade count",
          observed: "600 trades",
          threshold: ">= 100 trades",
          passed: true,
        },
      ],
      capital_spec: {
        broker: "DHAN",
        min_lot_margin_paise: 5500000,
        min_cash_component_paise: 2750000,
        recommended_drawdown_buffer_paise: 3000000,
        min_required_broker_capital_paise: 8500000,
        scaling_step_margin_paise: 5500000,
      },
      live_broker_cash_paise: 10000000,
      cash_shortfall_paise: 0,
      attribution: null,
      gauntlet_verdict: "PASS",
      in_paper_shadow: false,
      parameter_bounds: [
        {
          name: "Trend Strength Threshold",
          current_value: "20.0",
          min_bound: "16.0",
          max_bound: "25.0",
          note: "Stable across neighbors.",
        },
      ],
    },
  ],
  six_pillar_matrix: {
    reference_strategy_title: "NIFTY Iron Condor Weekly",
    all_passed: true,
    bootstrap_resamples: 1000,
    pillars: [
      {
        pillar: 1,
        name: "Zero Future-Peek Guard",
        plain_description: "No look-ahead leaks.",
        observed_label: "0 leaks",
        threshold_label: "0 leaks allowed",
        passed: true,
      },
    ],
    stress_tiers: [
      {
        multiplier_label: "2.0x",
        rtt_ms: 200,
        sharpe_bps: 11800,
        net_pnl_paise: 11200000,
        max_dd_bps: 640,
        fill_ratio_bps: 9200,
      },
    ],
    stress_passed: true,
  },
  edge_cases: {
    rejection_buckets: [
      {
        label: "Too few trades",
        count: 498,
        share_bps: 4025,
        explanation: "Below 100 completed trades.",
      },
    ],
    overfit_alert_title: "Strictness raised automatically",
    overfit_alert_detail: "Confidence bar adjusted for total trials.",
    strictness_pct: 92,
    total_cash_shortfall_paise: 0,
    shortfall_broker: null,
    calibration_drift_pending: true,
    calibration_version: "v2",
    calibration_summary: "Live slippage is slightly higher than simulated.",
  },
  system_states: {
    market_data_ready: true,
    sync_progress_pct: 100,
    wizard_step: 3,
    has_resumable_checkpoint: true,
    resumable_campaign_id: "d0d0d0d0-d0d0-d0d0-d0d0-d0d0d0d0d0d0",
    last_checkpoint_batch: 7,
    checkpoint_total_batches: 12,
    checkpoint_message: "Saved at batch 7 of 12.",
  },
  shadow_slots: [],
};

const FIXTURE_TOP20: Top20QueueResponse = {
  rows: [
    {
      rank: 1,
      broker: "Dhan",
      segment: "F&O",
      symbol: "NIFTY26DEC24500CE",
      strategy_label: "NIFTY Iron Condor",
      conviction_bps: 8800,
      est_margin_paise: 5500000,
      status: "ALLOCATED",
    },
  ],
  conviction_floor_bps: 6000,
  above_floor_count: 1,
  universe_total: 120,
  product_rule: "Intraday MIS only",
};

describe("StrategyDiscoveryPage", () => {
  it("renders Strategy Discovery overview with integer INR and plain English", () => {
    const html = renderToStaticMarkup(
      <StrategyDiscoveryPage
        liveMode={false}
        initialOverview={FIXTURE_OVERVIEW}
        initialTop20={FIXTURE_TOP20}
      />,
    );

    expect(html).toContain("Strategy Discovery");
    expect(html).toContain("NIFTY Iron Condor Weekly");
    expect(html).toContain("Intraday MIS only");
    expect(html).toContain("₹");
    expect(html).toContain("Duplicate checks skipped");

    // PRE-UI-07: zero banned technical jargon
    for (const banned of [
      "C04",
      "C17",
      "C27",
      "RACE-",
      "ARCH-",
      "BLAKE3",
      "Valkey",
      "NATS",
      "AngelOne",
      "Upstox",
      "pgvector",
      "HNSW",
    ]) {
      expect(html).not.toContain(banned);
    }

    // PRE-UI-08: zero manual order-entry controls
    for (const forbidden of ["Buy Call", "Sell Call", "Place Order"]) {
      expect(html).not.toContain(forbidden);
    }
  });

  it("supports Okabe-Ito colorblind palette cleanly", () => {
    const html = renderToStaticMarkup(
      <StrategyDiscoveryPage
        liveMode={false}
        colorblindPalette={true}
        initialOverview={FIXTURE_OVERVIEW}
        initialTop20={FIXTURE_TOP20}
      />,
    );
    expect(html).toContain("text-sky-400");
  });
});
