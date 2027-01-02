import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { parseInrStringToPaise } from "@/lib/api";
import { ItrTaxDesk } from "./ItrTaxDesk";

const INTERNAL_SPEC_CODE_RE = /\bC(?:0[1-9]|1[0-9]|2[0-3])\b/;
const RAW_PAN_RE = /\b[A-Z]{5}[0-9]{4}[A-Z]\b/;

describe("ItrTaxDesk", () => {
  it("renders Indian Paise-formatted STCG/LTCG KPIs, ICAI vs Sec 44AB gauge, Advance Tax, TLH Radar, 3-broker CSV recon, 6-Digit Phone Code FY lock, and 8-file CA ZIP link with zero jargon or raw PANs", () => {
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
    expect(html).toContain("Audit Turnover Gauge (Sec 44AB)");
    expect(html).toContain("Mid-Year Budget 2024 Split");
    expect(html).toContain("Advance Tax Installments");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
    expect(html).not.toMatch(RAW_PAN_RE);
  });

  it("parses INR strings to exact integer paise via BigInt with zero float drift", () => {
    expect(parseInrStringToPaise("₹1,23,456.78")).toBe(12_345_678);
    expect(parseInrStringToPaise("25000")).toBe(2_500_000);
    expect(parseInrStringToPaise("-500.05")).toBe(-50_005);
    expect(parseInrStringToPaise("")).toBe(0);
    expect(() => parseInrStringToPaise("10.123")).toThrow();
  });
});
