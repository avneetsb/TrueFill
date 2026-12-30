import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { RmsPolicyView } from "./RmsPolicyView";

const INTERNAL_SPEC_CODE_RE = /\bC(?:0[1-9]|1[0-9]|2[0-3])\b/;

describe("RmsPolicyView", () => {
  it("renders SPAN margin, 50:50 compliance strip, stress matrix, banned symbols, Anti-Tilt banner, and zero jargon", () => {
    const html = renderToStaticMarkup(
      <RmsPolicyView
        initialSpanMarginPaise={42_500_000}
        initialAntiTiltError="Anti-Tilt Protection Active (HTTP 409): mid-session loosening blocked."
      />,
    );

    expect(html).toContain("Risk &amp; Rules Editor");
    expect(html).toContain("₹4,25,000.00");
    expect(html).toContain("Anti-Tilt Lock Armed");
    expect(html).toContain("Anti-Tilt Protection Active (HTTP 409)");
    expect(html).toContain("ZEEL");
    expect(html).toContain("−₹31,200.00");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
  });
});
