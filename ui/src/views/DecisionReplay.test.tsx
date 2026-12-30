import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { DecisionReplay } from "./DecisionReplay";

const INTERNAL_SPEC_CODE_RE = /\bC(?:0[1-9]|1[0-9]|2[0-3])\b/;

describe("DecisionReplay", () => {
  it("renders taken/skipped blotter, replay scrubber, 4 alt-action cards, exact 0.00 waterfall badge, verified review shield, and zero jargon", () => {
    const html = renderToStaticMarkup(<DecisionReplay />);

    expect(html).toContain("Trade Journal &amp; Decision Replay");
    expect(html).toContain("Replay Scrubber Canvas");
    expect(html).toContain("Wider Stop (+0.5 ATR)");
    expect(html).toContain("Tighter Trailing Stop");
    expect(html).toContain("Hold to Next Horizon");
    expect(html).toContain("Take Skipped Signal");
    expect(html).toContain("Exact Balance: ₹0.00 difference");
    expect(html).toContain("Verified Facts Shield");
    expect(html).toContain("₹4,647.00");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
  });
});
