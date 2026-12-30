import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { DecisionReplay } from "./DecisionReplay";

const INTERNAL_SPEC_CODE_RE = /\bC(?:0[1-9]|1[0-9]|2[0-3])\b/;

describe("TradeJournalAnalytics", () => {
  it("renders period/FY/8-dim switchers, calendar heatmap, stop-out bounded timing SVGs, efficiency quadrant, fees/slippages, RL evolution, and model/strategy matrices with zero jargon", () => {
    const html = renderToStaticMarkup(<DecisionReplay />);

    expect(html).toContain("Indian FY (Apr–Mar)");
    expect(html).toContain("Calendar (Jan–Dec)");
    expect(html).toContain("Broker");
    expect(html).toContain("Strategy");
    expect(html).toContain("Symbol");
    expect(html).toContain("Market Mood");
    expect(html).toContain("Day of Week");
    expect(html).toContain("Hour");
    expect(html).toContain("Side");
    expect(html).toContain("Tag");
    expect(html).toContain("Daily P&amp;L Calendar Heatmap");
    expect(html).toContain("Entry Timing Counterfactual");
    expect(html).toContain("Risk-Bounded Exit Timing");
    expect(html).toContain("Stop-Out Bounded");
    expect(html).toContain("Execution Efficiency Quadrant");
    expect(html).toContain("Model vs Model vs Rule-Only Matrix");
    expect(html).toContain("Rule-Only Baseline");
    expect(html).toContain("Strategy Comparison &amp; Fees/Slippage Drag");
    expect(html).toContain("Learning Evolution Timeline");
    expect(html).toContain("Gen 2");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
  });
});
