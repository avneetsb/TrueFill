import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { ScreenerUniverse } from "./ScreenerUniverse";
import type { ScreenerScoresDto, ScreenerUniverseDto } from "@/lib/api";

const INTERNAL_SPEC_CODE_RE = /\bC(?:0[1-9]|1[0-9]|2[0-3])\b/;

describe("ScreenerUniverse view", () => {
  it("renders tier budgets, system-protected pin locks, 7-factor integer bps table, and zero jargon", () => {
    const universe: ScreenerUniverseDto = {
      run_id: "01960000-0000-7000-8000-000000000301",
      universe_hash: "abcdef1234567890",
      updated_at: "2026-12-30T11:15:00Z",
      tier_a_used: 12,
      tier_a_cap: 12,
      tier_b_used: 3,
      tier_b_cap: 30,
      tier_c_used: 0,
      tier_c_cap: 200,
      pinned_saturation_warn: false,
      members: [
        {
          canonical_id: "NFO:NIFTY:FUT:20261231:0:FUT",
          instrument_key: 1001,
          broker_segment: "Dhan F&O",
          tier: "TIER_A_FULL_L5",
          composite_score_bps: 9_450,
          pin_reason: "LIVE_CERT",
          system_protected: true,
          dwell_days: 15,
        },
        {
          canonical_id: "NSE:SBIN:EQ:PERP:0:EQ",
          instrument_key: 2002,
          broker_segment: "Zerodha EQ",
          tier: "TIER_B_1S_L1",
          composite_score_bps: 8_010,
          pin_reason: "NONE",
          system_protected: false,
          dwell_days: 14,
        },
      ],
    };
    const scores: ScreenerScoresDto = {
      run_id: universe.run_id,
      scores: [
        {
          canonical_id: "NFO:NIFTY:FUT:20261231:0:FUT",
          instrument_key: 1001,
          composite_score_bps: 9_450,
          tie_break_hash: 42,
          factors: {
            liquidity_turnover_bps: 9_800,
            spread_tightness_bps: 9_700,
            top5_depth_resilience_bps: 9_600,
            realized_vol_range_bps: 8_400,
            option_oi_density_bps: 9_900,
            margin_efficiency_bps: 9_100,
            edge_probe_bps: 8_800,
          },
          disqualifier_reason: null,
        },
      ],
    };

    const html = renderToStaticMarkup(
      <ScreenerUniverse initialUniverse={universe} initialScores={scores} />,
    );
    expect(html).toContain("Symbol Picker");
    expect(html).toContain("12 / 12");
    expect(html).toContain("3 / 30");
    expect(html).toContain("Live Certified");
    expect(html).toContain("System Locked");
    expect(html).toContain("94.50%");
    expect(html).toContain("9800");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
  });
});
