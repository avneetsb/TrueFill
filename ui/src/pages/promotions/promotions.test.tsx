import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { LivePromotionsPage } from "./LivePromotionsPage";
import { ActiveLiveBoardTab } from "./ActiveLiveBoardTab";
import { RetiredArchiveTab } from "./RetiredArchiveTab";
import { WindingDownGuardrailsTab } from "./WindingDownGuardrailsTab";
import { DEFAULT_RULES, rulesLoosen } from "./types";
import type { GovMatrixCellDto } from "@/lib/api";

const INTERNAL_JARGON_RE = /\b(BLAKE3|Valkey|NATS|TFWL|Shamir|PromQL|RACE-|ARCH-)\b/;

const SAMPLE_CELLS: GovMatrixCellDto[] = [
  {
    strategy_id: "strat-live-1",
    strategy_name: "Nifty Trend Rider",
    symbol: "NIFTY",
    broker_id: 1,
    broker_label: "Dhan F&O",
    broker_account_id: "DHAN-FNO-01",
    stage: "PENDING_GATE",
    plain_stage_label: "Ready for Review",
    active_cert_id: null,
    cert_hash_short: null,
    cert_expires_in_days: null,
    capital_cap_paise: 50_000_000,
    min_required_capital_paise: 125_000_000,
    max_lots: 4,
    pnl_30d_paise: 1_250_000,
    live_trading_days: 14,
    open_positions_count: 0,
    cusum_s_t_milli: 1200,
    slippage_drift_bps: 3,
    losing_streak: 0,
    dip_from_peak_bps: 120,
    wind_down_elapsed_secs: null,
    wind_down_deadline_secs: 3600,
    pending_resize_blocked: false,
    pending_resize_summary: null,
    equity_curve_30_paise: [0, 150_000, 300_000, 500_000],
    cash_headroom_bps: 3840,
    cash_age_secs: 1,
    open_dossier_id: null,
    machine_checks_passed: true,
    checks: Array.from({ length: 11 }, (_, i) => ({
      check_id: `CHK_${i + 1}`,
      title: `${i + 1}. Safety Check ${i + 1}`,
      passed: true,
      observed: "OK",
      required: "PASS",
    })),
  },
  {
    strategy_id: "strat-watch-1",
    strategy_name: "BankNifty Fade",
    symbol: "BANKNIFTY",
    broker_id: 2,
    broker_label: "Zerodha EQ",
    broker_account_id: "ZERODHA-EQ-01",
    stage: "PROBATION",
    plain_stage_label: "Watchlist",
    active_cert_id: "cert-w1",
    cert_hash_short: "abcdef123456",
    cert_expires_in_days: 12,
    capital_cap_paise: 25_000_000,
    min_required_capital_paise: 62_500_000,
    max_lots: 2,
    pnl_30d_paise: -450_000,
    live_trading_days: 22,
    open_positions_count: 1,
    cusum_s_t_milli: 4850,
    slippage_drift_bps: 14,
    losing_streak: 5,
    dip_from_peak_bps: 810,
    wind_down_elapsed_secs: null,
    wind_down_deadline_secs: 3600,
    pending_resize_blocked: false,
    pending_resize_summary: null,
    equity_curve_30_paise: [400_000, 200_000, 50_000, -100_000],
    cash_headroom_bps: 2900,
    cash_age_secs: 2,
    open_dossier_id: null,
    machine_checks_passed: false,
    checks: [
      {
        check_id: "CHK_FAIL",
        title: "4. Cash Cushion",
        passed: false,
        observed: "14%",
        required: ">= 20%",
      },
    ],
  },
];

describe("LivePromotionsPage (Paper 10.1–10.9)", () => {
  it("renders 11 safety checks, ladder, and zero jargon", () => {
    const html = renderToStaticMarkup(<LivePromotionsPage initialCells={SAMPLE_CELLS} />);
    expect(html).toContain('data-testid="lifecycle-matrix-view"');
    expect(html).toContain("11-Item Safety Checklist");
    expect(html).toContain("6-Digit Phone Code (Authenticator App)");
    expect(html).toContain("Wind Down (No Code Needed)");
    expect(html).not.toMatch(INTERNAL_JARGON_RE);
  });

  it("physically disables Approve when any safety check fails", () => {
    const html = renderToStaticMarkup(
      <LivePromotionsPage initialCells={SAMPLE_CELLS} initialSelectedIndex={1} />,
    );
    expect(html).toContain('data-testid="approve-promotion-btn"');
    expect(html).toContain('disabled=""');
    expect(html).not.toMatch(INTERNAL_JARGON_RE);
  });

  it("renders Active Live Board GOVERNANCE ONLY badge and Watchlist auto-halve card", () => {
    const liveHtml = renderToStaticMarkup(
      <ActiveLiveBoardTab
        cells={[]}
        brokerSlots={[]}
        onSwitchBroker={() => {}}
        onBrake={() => {}}
      />,
    );
    expect(liveHtml).toContain("GOVERNANCE ONLY");

    const watchHtml = renderToStaticMarkup(
      <WindingDownGuardrailsTab cells={[SAMPLE_CELLS[1]]} onBrake={() => {}} />,
    );
    expect(watchHtml).toContain("Auto-Halved (50% Cap)");
    expect(watchHtml).toContain("Drift Score");

    const retHtml = renderToStaticMarkup(<RetiredArchiveTab items={[]} />);
    expect(retHtml).toContain("No retired strategies archived yet");
  });

  it("correctly classifies tighten vs loosen rule changes", () => {
    expect(
      rulesLoosen({ ...DEFAULT_RULES, min_practice_days: 15 }, DEFAULT_RULES),
    ).toBe(false);
    expect(
      rulesLoosen({ ...DEFAULT_RULES, min_practice_days: 5 }, DEFAULT_RULES),
    ).toBe(true);
  });
});
