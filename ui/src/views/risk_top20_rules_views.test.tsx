import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { RiskTop20RulesView } from "./RiskTop20RulesView";

const INTERNAL_SPEC_CODE_RE = /\bC(?:0[1-9]|1[0-9]|2[0-3])\b/;
const FORBIDDEN_MANUAL_TRADE_RE = /Buy Call|Sell Call|Place Manual Order|Quick Trade/i;

describe("risk_top20_rules_views", () => {
  it("renders Top-20 conviction queue, 08:45 IST pre-market risk sheet, rate-limit/OTR 35:1 governor, and 5-year autonomous rules ledger with zero jargon", () => {
    const html = renderToStaticMarkup(<RiskTop20RulesView />);

    expect(html).toContain("Top-20 Conviction Queue");
    expect(html).toContain("+2% Expiry ELM");
    expect(html).toContain("0 Calendar Benefit");
    expect(html).toContain("20% EQ Floor");
    expect(html).toContain("MCX Tender Buffer");
    expect(html).toContain("SKIPPED_MARGIN");
    expect(html).toContain("08:45 IST Pre-Market Risk Sheet");
    expect(html).toContain("Rate-Limit Governor &amp; OTR 35:1 Headroom");
    expect(html).toContain("Autonomous 5-Year Rules Ledger (18 Circular Watchers");
    expect(html).toContain("STAGED_REVIEW");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
    expect(html).not.toMatch(FORBIDDEN_MANUAL_TRADE_RE);
  });
});
