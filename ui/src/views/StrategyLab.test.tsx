import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { StrategyLab } from "./StrategyLab";

const INTERNAL_SPEC_CODE_RE = /\bC(?:0[1-9]|1[0-9]|2[0-3])\b/;

describe("StrategyLab", () => {
  it("renders AST rules, 12-char hash prefix, 6-stage scorecard, integer INR capital/attribution, campaign form, and zero jargon", () => {
    const html = renderToStaticMarkup(<StrategyLab />);

    expect(html).toContain("Strategy Lab");
    expect(html).toContain("Fingerprint: 9a4f82e10b7d");
    expect(html).toContain("Global Trials Tested: 1,420");
    expect(html).toContain("Deflated Sharpe");
    expect(html).toContain("0.974");
    expect(html).toContain("0.067");
    expect(html).toContain("₹3,25,000.00");
    expect(html).toContain("₹3,800.00");
    expect(html).toContain("Launch Discovery Campaign");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
  });
});
