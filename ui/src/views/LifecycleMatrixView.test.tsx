import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { LifecycleMatrixView } from "./LifecycleMatrixView";

const INTERNAL_SPEC_CODE_RE = /\bC(?:0[1-9]|1[0-9]|2[0-3])\b/;

describe("LifecycleMatrixView", () => {
  it("renders 3-broker matrix, dossier machine checks, zero-TOTP Drain Only brake, and zero jargon", () => {
    const html = renderToStaticMarkup(<LifecycleMatrixView initialSelectedIndex={0} />);
    expect(html).toContain("Live Promotions Matrix");
    expect(html).toContain("Dhan F&amp;O");
    expect(html).toContain("Zerodha EQ");
    expect(html).toContain("Fyers MCX");
    expect(html).toContain("Deflated Sharpe Ratio");
    expect(html).toContain("20/20 PASS");
    expect(html).toContain("Drain Only");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
  });

  it("physically disables Approve button whenever machine_checks_passed is false", () => {
    const html = renderToStaticMarkup(<LifecycleMatrixView initialSelectedIndex={1} />);
    expect(html).toContain("Approve Disabled — Machine Checks Incomplete");
    expect(html).toContain("disabled=\"\"");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
  });
});
