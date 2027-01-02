import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { BrokerCapitalCards } from "./BrokerCapitalCards";
import { DailyLossGaugeAndGuards } from "./DailyLossGaugeAndGuards";
import { LimitChangeModal } from "./LimitChangeModal";
import { PremarketFundsAndTop20Panel } from "./PremarketFundsAndTop20Panel";
import { RiskRulesPage } from "./RiskRulesPage";
import { RulesHistoryDrawer } from "./RulesHistoryDrawer";
import { SebiChecklistAndWarnings } from "./SebiChecklistAndWarnings";
import { StressMatrixHeatmap } from "./StressMatrixHeatmap";
import { WhatIfMarginModal } from "./WhatIfMarginModal";
import { WindowsCasGovernorPanel } from "./WindowsCasGovernorPanel";
import type { RiskRulesOverviewDto } from "@/lib/api";

const INTERNAL_JARGON_RE = /\b(C(?:0[1-9]|1[0-9]|2[0-7])|RACE-\d+|ARCH-\d+|TFWL|BLAKE3|m0024|Valkey|NATS)\b/;

const MOCK_OVERVIEW: RiskRulesOverviewDto = {
  combined_free_margin_paise: 145_000_000,
  total_capital_paise: 200_000_000,
  combined_cash_ratio_bps: 6_250,
  combined_collateral_ratio_bps: 3_750,
  daily_loss_used_paise: 450_000,
  daily_loss_cap_paise: 2_500_000,
  daily_loss_headroom_paise: 2_050_000,
  daily_loss_used_bps: 1_800,
  monthly_drawdown_brake_bps: 300,
  monthly_drawdown_cap_paise: 6_000_000,
  active_symbols_count: 3,
  active_symbols_preview: ["NIFTY", "RELIANCE", "GOLDM"],
  max_active_symbols_cap: 52,
  funds_fetched_age_secs: 4,
  is_flat_account: false,
  checks_passed_count: 11,
  checks_total_count: 11,
  brokers: [
    {
      broker_account_id: "b-dhan",
      broker_slug: "dhan",
      display_name: "Dhan · F&O",
      segment_label: "F&O MIS",
      span_paise: 24_000_000,
      exposure_paise: 6_000_000,
      delivery_paise: 0,
      total_margin_paise: 30_000_000,
      broker_used_paise: 30_000_000,
      effective_used_paise: 30_000_000,
      cash_available_paise: 50_000_000,
      pledged_collateral_paise: 40_000_000,
      haircut_paise: 4_000_000,
      haircut_bps: 1_000,
      effective_collateral_paise: 36_000_000,
      free_margin_paise: 56_000_000,
      cash_shortfall_paise: 0,
      daily_interest_paise: 0,
      cash_ratio_bps: 5_813,
      utilization_bps: 3_488,
      peak_margin_paise: 32_000_000,
      peak_margin_cap_bps: 8_500,
      drift_bps: 0,
      anomaly_discarded: false,
      fetched_age_secs: 3,
      capital_stale: false,
      static_ip_verified: true,
      active_symbols: ["NIFTY"],
      max_candidate_ideas_per_broker: 20,
      escalation_state: "NORMAL",
    },
  ],
  stress: {
    spot_shocks_bps: [-500, 0, 500],
    vol_shocks_bps: [2000, 0],
    cells: [
      { spot_bps: -500, vol_bps: 2000, pnl_paise: -3_120_000, cash_left_paise: 46_880_000, inside_buffer: true },
      { spot_bps: 0, vol_bps: 2000, pnl_paise: -850_000, cash_left_paise: 49_150_000, inside_buffer: true },
      { spot_bps: 500, vol_bps: 2000, pnl_paise: -1_900_000, cash_left_paise: 48_100_000, inside_buffer: true },
      { spot_bps: -500, vol_bps: 0, pnl_paise: -1_420_000, cash_left_paise: 48_580_000, inside_buffer: true },
      { spot_bps: 0, vol_bps: 0, pnl_paise: 145_250, cash_left_paise: 50_145_250, inside_buffer: true },
      { spot_bps: 500, vol_bps: 0, pnl_paise: 890_000, cash_left_paise: 50_890_000, inside_buffer: true },
    ],
    grid_7x3_paise: [[-3_120_000, -1_420_000, 890_000]],
    worst_tail_loss_paise: 3_120_000,
    buffer_multiple_x100: 250,
    buffer_holds: true,
    net_delta_paise: 120_000,
    net_gamma_paise: -15_000,
    net_vega_paise: -85_000,
    net_theta_paise: 45_000,
    stale_iv_flag: false,
    highlight_callout: {
      label: "-5% Gap & +20% Fear Shock",
      est_loss_paise: -3_120_000,
      cash_left_paise: 46_880_000,
      note: "Buffer holds under stress.",
    },
    computed_at_ms: 1_767_000_000_000,
  },
  checklist: Array.from({ length: 11 }, (_, i) => ({
    index: i + 1,
    rule_name: `Safety Check ${i + 1}`,
    current_value: "OK",
    limit_label: "Active",
    what_this_means: "Protects intraday capital",
    status: "PASS",
  })),
  ban_watch: [
    { symbol: "IDEA", flag: "FNO_BAN", mwpl_bps: 9_740, status: "IN_BAN" },
  ],
  warnings: {
    cash_5050_breach_brokers: [],
    vol_spike_alert: true,
    vol_spike_message: "VIX jumped sharply — sizing stepped down.",
    cooldown_remaining_secs: 600,
    rules_sync_age_hours: 30,
    rules_sync_stale: true,
  },
  execution_guards: [
    { key: "market_block", label: "Market Order Block", value: "ON", detail: "Limit orders only", status: "ACTIVE" },
  ],
  limit_profiles: [
    {
      level: "GLOBAL",
      target_key: "DEFAULT",
      direction_policy: "HEDGED_SPREAD_ONLY",
      max_margin_paise: 250_000_000,
      max_daily_loss_paise: 3_500_000,
      max_tail_loss_paise: 7_500_000,
      max_abs_delta_paise: 50_000_000,
      max_abs_vega_paise: 10_000_000,
      max_order_notional_paise: 50_000_000,
      updated_at: "2027-01-02T00:00:00Z",
    },
  ],
  generated_at: "2027-01-02T00:00:00Z",
};

describe("Risk & Rules modular UI (05.1–05.9, 19.7)", () => {
  it("renders RiskRulesPage header, tabs, and zero internal jargon", () => {
    const html = renderToStaticMarkup(<RiskRulesPage />);
    expect(html).toContain("Risk &amp; Rules");
    expect(html).toContain("What-If Margin Preview");
    expect(html).toContain("Change Risk Limits");
    expect(html).toContain("Fee &amp; Lot Log");
    expect(html).toContain("Overview &amp; Stress");
    expect(html).toContain("Pre-Market &amp; Top-20");
    expect(html).toContain("Windows &amp; Rate Limits");
    expect(html).not.toMatch(INTERNAL_JARGON_RE);
  });

  it("renders broker cards, stress matrix, 11-item checklist, warnings, and loss gauge", () => {
    const cards = renderToStaticMarkup(
      <BrokerCapitalCards
        overview={MOCK_OVERVIEW}
        selectedBrokerSlug="dhan"
        onSelectBroker={() => {}}
      />,
    );
    expect(cards).toContain("Combined Free Margin");
    expect(cards).toContain("₹14,50,000.00");
    expect(cards).toContain("Dhan · F&amp;O");
    expect(cards).toContain("50:50 Safe");

    const stress = renderToStaticMarkup(
      <StressMatrixHeatmap
        stress={MOCK_OVERVIEW.stress}
        brokerSlug="combined"
        onChangeBroker={() => {}}
      />,
    );
    expect(stress).toContain("Crash &amp; Volatility Stress Grid (5 × 7)");
    expect(stress).toContain("Safety Buffer Holds");
    expect(stress).toContain("−₹31,200.00");

    const checklist = renderToStaticMarkup(
      <SebiChecklistAndWarnings
        checklist={MOCK_OVERVIEW.checklist}
        passedCount={11}
        totalCount={11}
        banWatch={MOCK_OVERVIEW.ban_watch}
        warnings={MOCK_OVERVIEW.warnings}
        onRefreshRules={() => {}}
      />,
    );
    expect(checklist).toContain("11-Item Pre-Trade Safety Checklist");
    expect(checklist).toContain("11 / 11 Passed");
    expect(checklist).toContain("IDEA");
    expect(checklist).toContain("Sudden Volatility Spike");
    expect(checklist).toContain("Loss Cooldown Active");
    expect(checklist).toContain("Refresh Rules Now");

    const gauge = renderToStaticMarkup(
      <DailyLossGaugeAndGuards overview={MOCK_OVERVIEW} />,
    );
    expect(gauge).toContain("Daily Loss Safety Gauge");
    expect(gauge).toContain("Monthly Drawdown Brake");
    expect(gauge).toContain("Market Order Block");
    expect(gauge).not.toMatch(INTERNAL_JARGON_RE);
  });

  it("renders Pre-Market & Top-20 panel and Windows/CAS/Governor ledger", () => {
    const pm = renderToStaticMarkup(
      <PremarketFundsAndTop20Panel
        premarketPlan={{
          trading_date_ist: "2027-01-02",
          derived_at_ist: "2027-01-02 08:45:00 IST",
          auto_flat_cutoffs_ist: ["15:00 IST", "15:05 IST", "22:55 IST"],
          cas_lockout_active: true,
          cas_banner_message: "CAS Window Lockout Active",
          total_live_equity_paise: 80_000_000,
          total_allocatable_paise: 80_000_000,
          total_daily_max_loss_paise: 2_000_000,
          brokers_derived_count: 1,
          fail_closed_armed: true,
          brokers: [
            {
              broker_name: "Dhan",
              segment_label: "F&O MIS",
              cash_paise: 50_000_000,
              collateral_paise: 30_000_000,
              cash_ratio_bps: 6_250,
              usable_5050_paise: 80_000_000,
              deployable_margin_paise: 80_000_000,
              daily_loss_cap_paise: 2_000_000,
              per_trade_risk_paise: 500_000,
              remaining_loss_headroom_paise: 1_800_000,
              short_haircut_label: "10% Haircut",
              opening_entries_allowed: true,
              derivation_state: "DERIVED",
            },
          ],
        }}
        top20Queue={null}
        shortMargins={null}
        onRefreshBalances={() => {}}
      />,
    );
    expect(pm).toContain("08:45 IST Pre-Market Risk Sheet");
    expect(pm).toContain("CAS Window Lockout Active");
    expect(pm).toContain("+2% Expiry ELM");

    const win = renderToStaticMarkup(
      <WindowsCasGovernorPanel
        contiguousWindows={null}
        governorAudit={null}
        ledger={{
          total_watchers: 18,
          extra_feeds_count: 3,
          poll_cadence_ist: "06:30 IST",
          rules_corpus_bytes: 1_000_000,
          historical_span_label: "5 years",
          staged_review_count: 1,
          entries: [
            {
              entry_id: "ev-1",
              effective_date_ist: "2027-01-15",
              exchange: "BSE",
              source_watcher: "BSE_CIRCULAR",
              category: "LOT_SIZE",
              title: "SENSEX lot size revision",
              detail: "20 to 25",
              diff_sha256_hex: "abc",
              review_state: "STAGED_REVIEW",
            },
          ],
        }}
        onApproveStaged={async () => {}}
        onRejectStaged={async () => {}}
      />,
    );
    expect(win).toContain("Order Speed Governor");
    expect(win).toContain("Blocked Call Auction (CAS) Windows");
    expect(win).toContain("SENSEX lot size revision");
    expect(win).toContain("Approve");
    expect(win).not.toMatch(INTERNAL_JARGON_RE);
  });

  it("renders What-If preview as read-only with zero order buttons and LimitChangeModal cleanly", () => {
    const whatIf = renderToStaticMarkup(<WhatIfMarginModal open onClose={() => {}} />);
    expect(whatIf).toContain("PREVIEW ONLY · ZERO ORDER SENT");
    expect(whatIf).toContain("Run Stress Recalculation");
    expect(whatIf).not.toContain("Send to Approval Queue");
    expect(whatIf).not.toContain("Place Order");

    const limits = renderToStaticMarkup(
      <LimitChangeModal
        open
        onClose={() => {}}
        activePolicy={{ version: 1, max_daily_loss_paise: 2_500_000 }}
        profiles={MOCK_OVERVIEW.limit_profiles}
        antiTiltActive={true}
        cooldownRemainingSecs={0}
        onSaved={() => {}}
      />,
    );
    expect(limits).toContain("Tightening · Instant");
    expect(limits).toContain("Run Dry-Run Simulation");

    const drawer = renderToStaticMarkup(
      <RulesHistoryDrawer
        open
        onClose={() => {}}
        rulesHistory={[]}
        policyHistory={[]}
        onOverrideCreated={() => {}}
      />,
    );
    expect(drawer).toContain("Fee &amp; Lot Log");
    expect(drawer).toContain("Manual Override");
  });
});
