import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { CoverageMatrixPanel, type CoverageCellItem } from "./CoverageMatrixPanel";

const INTERNAL_SPEC_CODE_RE = /\bC(?:0[1-9]|1[0-9]|2[0-3])\b/;

const ALL_FIVE_CELLS: CoverageCellItem[] = [
  {
    cell_id: "c1",
    underlying: "NIFTY",
    timeframe_sec: 300,
    strategy_family: "ORB_MOMENTUM",
    feature_set_id: "FSET_STD",
    ml_model_family: "GBDT_V2",
    regime_profile_id: "TRENDING_LOW_VOL",
    pos_mgmt_family: "HOUSE_MONEY_PYRAMID",
    status: "WINNER_FOUND",
    trials_tested: 48,
    holdout_touches: 1,
    best_dsr_bps: 9_720,
    latest_trial_id: "trial-win-01",
  },
  {
    cell_id: "c2",
    underlying: "BANKNIFTY",
    timeframe_sec: 60,
    strategy_family: "MEAN_REVERSION",
    feature_set_id: "FSET_OF",
    ml_model_family: "RULE_ONLY",
    regime_profile_id: "RANGE_BOUND",
    pos_mgmt_family: "SCALE_OUT_3",
    status: "EXPLORING",
    trials_tested: 12,
    holdout_touches: 0,
    best_dsr_bps: 8_400,
  },
  {
    cell_id: "c3",
    underlying: "RELIANCE",
    timeframe_sec: 900,
    strategy_family: "VWAP_PULLBACK",
    feature_set_id: "FSET_STRUCT",
    ml_model_family: "CQL_V1",
    regime_profile_id: "TRENDING_HIGH_VOL",
    pos_mgmt_family: "FIXED_1R",
    status: "UNEXPLORED",
    trials_tested: 0,
    holdout_touches: 0,
    best_dsr_bps: 0,
  },
  {
    cell_id: "c4",
    underlying: "CRUDEOIL",
    timeframe_sec: 300,
    strategy_family: "BREAKOUT_TRAP",
    feature_set_id: "FSET_PAT",
    ml_model_family: "RULE_ONLY",
    regime_profile_id: "CHOPPY",
    pos_mgmt_family: "FIXED_1R",
    status: "EXHAUSTED_DEAD",
    trials_tested: 120,
    holdout_touches: 0,
    best_dsr_bps: 4_100,
  },
  {
    cell_id: "c5",
    underlying: "FINNIFTY",
    timeframe_sec: 300,
    strategy_family: "IRON_CONDOR",
    feature_set_id: "FSET_GREEKS",
    ml_model_family: "GBDT_V1",
    regime_profile_id: "LOW_IV",
    pos_mgmt_family: "EXPIRY_ROLL",
    status: "RETIRED_ONLY",
    trials_tested: 64,
    holdout_touches: 1,
    best_dsr_bps: 6_200,
  },
];

describe("CoverageMatrixPanel", () => {
  it("renders all 5 cell status badges, 7-dimension metadata, memo cache stats, colorblind support, and zero spec jargon", () => {
    const html = renderToStaticMarkup(
      <CoverageMatrixPanel
        cells={ALL_FIVE_CELLS}
        cumulativeUniqueTrialsN={1842}
        memoStats={{
          used_gib_hundredths: 640,
          cap_gib_hundredths: 1200,
          hit_rate_bps: 8450,
          cached_entries: 940,
        }}
        colorblindPalette
      />,
    );

    expect(html).toContain("Search-Space Coverage Matrix");
    expect(html).toContain("Unexplored");
    expect(html).toContain("Exploring");
    expect(html).toContain("Winner Found");
    expect(html).toContain("Exhausted Dead");
    expect(html).toContain("Retired Only (180d Lock)");
    expect(html).toContain("1,842");
    expect(html).toContain("6.40 / 12.00 GiB");
    expect(html).toContain("Colorblind Palette: On");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
  });
});
