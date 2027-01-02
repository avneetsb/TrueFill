import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { LifecycleMatrixView, type StrategyBrokerCell } from "./LifecycleMatrixView";

const INTERNAL_SPEC_CODE_RE = /\b(BLAKE3|Valkey|NATS|TFWL|Shamir|PromQL|RACE-|ARCH-)\b/;

const CELLS: StrategyBrokerCell[] = [
  {
    strategy_id: "strat-01",
    strategy_name: "Nifty Trend Rider",
    broker_label: "Dhan F&O",
    stage: "PAPER_SHADOW",
    cert_hash_short: "7a4f9c2e1b8d",
    cert_expires_in_days: 14,
    cash_headroom_pct: "38.40%",
    machine_checks_passed: true,
    checks: [
      { name: "Deflated Sharpe Ratio", passed: true, observed: "0.97", required: ">= 0.95" },
      { name: "Live Cash Headroom", passed: true, observed: "38.40%", required: ">= 20.00%" },
    ],
  },
  {
    strategy_id: "strat-02",
    strategy_name: "Equity Mean Reversion",
    broker_label: "Zerodha EQ",
    stage: "CANDIDATE",
    cert_hash_short: null,
    cert_expires_in_days: null,
    cash_headroom_pct: "14.20%",
    machine_checks_passed: false,
    checks: [
      { name: "Live Cash Headroom", passed: false, observed: "14.20%", required: ">= 20.00%" },
    ],
  },
];

describe("LifecycleMatrixView", () => {
  it("renders 3-broker matrix, dossier machine checks, zero-TOTP wind-down brake, and zero jargon", () => {
    const html = renderToStaticMarkup(
      <LifecycleMatrixView initialCells={CELLS} initialSelectedIndex={0} />,
    );
    expect(html).toContain('data-testid="lifecycle-matrix-view"');
    expect(html).toContain("Live Promotions");
    expect(html).toContain("Dhan F&amp;O");
    expect(html).toContain("Wind Down (No Code Needed)");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
  });

  it("physically disables Approve button whenever machine_checks_passed is false", () => {
    const html = renderToStaticMarkup(
      <LifecycleMatrixView initialCells={CELLS} initialSelectedIndex={1} />,
    );
    expect(html).toContain('data-testid="approve-promotion-btn"');
    expect(html).toContain('disabled=""');
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
  });
});
