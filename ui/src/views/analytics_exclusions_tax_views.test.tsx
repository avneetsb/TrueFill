import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import {
  Coverage5YrAndWsLanesPanel,
  ScreenerExclusionsPanel,
} from "./AnalyticsExclusionsTaxPanels";
import { ItrTaxDesk } from "./ItrTaxDesk";

const INTERNAL_SPEC_CODE_RE = /\bC(?:0[1-9]|1[0-9]|2[0-3])\b/;

describe("analytics_exclusions_tax_views", () => {
  it("renders 2021-2026 coverage & 4-lane WS health, exclusions history, speculative/non-speculative tax cards, family PAN selector, and AIS/TIS reconciliation", () => {
    const covHtml = renderToStaticMarkup(<Coverage5YrAndWsLanesPanel />);
    const excHtml = renderToStaticMarkup(<ScreenerExclusionsPanel />);
    const taxHtml = renderToStaticMarkup(<ItrTaxDesk />);

    expect(covHtml).toContain("2021–2026 Market Data Coverage");
    expect(covHtml).toContain("COLD_1M_SYNTH");
    expect(covHtml).toContain("EXEC_HOT");
    expect(covHtml).toContain("QUORUM_PEER");
    expect(covHtml).toContain("ARCHIVE_BULK");
    expect(covHtml).toContain("HIST_BACKFILL");

    expect(excHtml).toContain("Exclusions &amp; F&amp;O Eligibility History");
    expect(excHtml).toContain("FO_BAN");
    expect(excHtml).toContain("AUG_2024_FO_ELIGIBILITY");
    expect(excHtml).toContain("T2T");

    expect(taxHtml).toContain("Speculative (Intraday Equity)");
    expect(taxHtml).toContain("Non-Speculative (F&amp;O &amp; MCX)");
    expect(taxHtml).toContain("Family HUF (PQRST****Z)");
    expect(taxHtml).toContain("Offline AIS/TIS Reconciliation");

    for (const html of [covHtml, excHtml, taxHtml]) {
      expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
    }
  });
});
