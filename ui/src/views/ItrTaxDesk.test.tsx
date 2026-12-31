import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { ItrTaxDesk } from "./ItrTaxDesk";

const INTERNAL_SPEC_CODE_RE = /\bC(?:0[1-9]|1[0-9]|2[0-3])\b/;

describe("ItrTaxDesk", () => {
  it("renders Indian Paise-formatted STCG/LTCG KPIs, ICAI vs Sec 44AB gauge, Advance Tax, TLH Radar, 3-broker CSV recon, 6-Digit Phone Code FY lock, and 8-file CA ZIP link with zero jargon", () => {
    const html = renderToStaticMarkup(<ItrTaxDesk />);

    expect(html).toContain("Tax &amp; ITR Desk");
    expect(html).toContain("Short-Term Gains (Sec 111A)");
    expect(html).toContain("Long-Term Gains (Sec 112A)");
    expect(html).toContain("ICAI Business Turnover vs Sec 44AB");
    expect(html).toContain("Advance Tax &amp; Sec 234B/234C");
    expect(html).toContain("3-Broker CSV Reconciliation (Max 50 MiB)");
    expect(html).toContain("6-Digit Phone Code (Authenticator App)");
    expect(html).toContain("Download 8-File CA ZIP");
    expect(html).toContain("March Tax-Loss Harvesting (TLH) Radar");
    expect(html).toContain("₹24,000.00");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
  });
});
