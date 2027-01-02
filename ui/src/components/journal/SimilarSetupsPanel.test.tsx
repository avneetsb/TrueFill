import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { SimilarSetupsPanel } from "./SimilarSetupsPanel";

const JARGON_RE =
  /\b(?:C(?:0[1-9]|1[0-9]|2[0-7])|DR-OPE|LCB|Vector similarity|SPREAD_TOO_WIDE|DAILY_NSE_BSE|Rust)\b/i;

describe("SimilarSetupsPanel", () => {
  it("renders ranked similar setups, mode toggle, KPI pills, match %, Okabe-Ito vars, and zero jargon", () => {
    const html = renderToStaticMarkup(
      <SimilarSetupsPanel
        activeHeaderMode="PAPER"
        modeFilter="ALL"
        minCoveragePct={98.0}
        k={20}
        winRateBps={7500}
        medianNetPaise={312_000}
        queryLatencyMs={4}
        neighbors={[
          {
            decision_id: "d9d9d9d9-d9d9-d9d9-d9d9-d9d9d9d9d9d9",
            mode: "PAPER",
            strategy_id: "strat-orb-nifty",
            instrument_id: "NIFTY26JANFUT",
            provenance_code: 1,
            distance: 0.0142,
            net_pnl_paise: 312_000,
            mae_bps: 110,
            mfe_bps: 540,
            exit_regret_paise: 4_000,
          },
        ]}
      />,
    );

    expect(html).toContain("Similar Past Setups (Top 20 Analogues)");
    expect(html).toContain("Win Rate: 75.00%");
    expect(html).toContain("Median Net: ₹3,120.00");
    expect(html).toContain("Latency: 4 ms");
    expect(html).toContain("Cross-Mode Analogues Included");
    expect(html).toContain("99% match");
    expect(html).toContain("NIFTY Opening Breakout");
    expect(html).toContain("Side-by-Side");
    expect(html).toContain("var(--color-profit)");
    expect(html).not.toMatch(JARGON_RE);
  });
});
