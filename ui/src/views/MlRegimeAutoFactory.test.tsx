import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { MlRegimeAutoFactory } from "./MlRegimeAutoFactory";

const INTERNAL_SPEC_CODE_RE = /\bC(?:0[1-9]|1[0-9]|2[0-3])\b/;
const FORBIDDEN_MANUAL_TRADE_RE = /Buy Call|Sell Call|Place Manual Order|Quick Trade/i;

describe("MlRegimeAutoFactory", () => {
  it("renders Champion/Challenger scorecards, PSI/Brier drift, 6-Macro + 4-Intraday regimes, Bayesian affinity, BOCPD shock meter, and active local AI callout with zero jargon", () => {
    const html = renderToStaticMarkup(<MlRegimeAutoFactory />);

    expect(html).toContain("AI &amp; Market Mood");
    expect(html).toContain("Champion &amp; Challenger Models");
    expect(html).toContain("10-Bin Feature Drift (PSI)");
    expect(html).toContain("50-Trade Rolling Brier Delta");
    expect(html).toContain("Sudden Shock Changepoint Probability");
    expect(html).toContain("6 Macro Market Regimes");
    expect(html).toContain("4 Intraday Flow Regimes");
    expect(html).toContain("Bayesian Strategy");
    expect(html).toContain("Clear Fallback (6-Digit Phone Code)");
    expect(html).toContain("Splash (Host Mac · $0)");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
    expect(html).not.toMatch(FORBIDDEN_MANUAL_TRADE_RE);
  });
});
