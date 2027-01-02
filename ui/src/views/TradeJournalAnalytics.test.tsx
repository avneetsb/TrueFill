import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { DecisionReplay } from "./DecisionReplay";

const JARGON_RE =
  /\b(?:C(?:0[1-9]|1[0-9]|2[0-7])|DR-OPE|LCB|Vector similarity|SPREAD_TOO_WIDE|DAILY_NSE_BSE|Rust)\b/i;

describe("TradeJournalAnalytics", () => {
  it("renders all 19-screen modules with Okabe-Ito vars, zero jargon, and zero manual trade UI", () => {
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
    expect(html).toContain("Daily Profit &amp; Loss Calendar");
    expect(html).toContain("Entry Timing Counterfactual");
    expect(html).toContain("Risk-Bounded Exit Timing");
    expect(html).toContain("Stop-Out Bounded");
    expect(html).toContain("Execution Efficiency Quadrant");
    expect(html).toContain("Assistant Models vs Rules-Only Baseline");
    expect(html).toContain("By Strategy");
    expect(html).toContain("Learning Progress Over Time");
    expect(html).toContain("Gen 2");
    expect(html).toContain("Broker Contract-Note Check");
    expect(html).toContain("Skipped Trade Signals (What We Dodged)");
    expect(html).toContain("var(--color-profit)");
    expect(html).not.toMatch(/bg-emerald-|bg-rose-|#10b981|#e11d48/i);
    expect(html).not.toMatch(JARGON_RE);
    expect(html).not.toMatch(/Place Order|Custom Order/i);
  });
});
