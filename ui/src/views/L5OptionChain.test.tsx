import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { computeVirtualWindow, L5OptionChain } from "./L5OptionChain";
import type { OptionChainResponseDto, OptionChainRowDto } from "@/lib/api";

const INTERNAL_SPEC_CODE_RE = /\bC(?:0[1-9]|1[0-9]|2[0-3])\b/;

function makeRow(strikeRupees: number, isAtm: boolean, provenance: string, crossed: boolean): OptionChainRowDto {
  const leg = {
    ltp_1e4: 1_250_000,
    bid_1e4: crossed ? 1_270_000 : 1_240_000,
    ask_1e4: crossed ? 1_230_000 : 1_260_000,
    oi: 220_000,
    volume: 330_000,
    iv_bps: 1_450,
    delta_1e4: 5_100,
    gamma_1e6: 1_200,
    theta_1e4: -14_500,
    vega_1e4: 82_000,
    gex_paise: 12_500_000,
    provenance,
    crossed_book: crossed,
    bids: Array.from({ length: 5 }, (_, i) => ({ price_1e4: 1_240_000 - i * 500, qty: 150, orders: 4 })),
    asks: Array.from({ length: 5 }, (_, i) => ({ price_1e4: 1_260_000 + i * 500, qty: 150, orders: 5 })),
  };
  return {
    strike_1e4: strikeRupees * 10_000,
    is_atm: isAtm,
    call: leg,
    put: { ...leg, delta_1e4: -4_900, crossed_book: false },
  };
}

describe("L5OptionChain view", () => {
  it("windows 240+ option strikes without rendering the full list into DOM", () => {
    const win = computeVirtualWindow(241, 44, 520, 44 * 100, 6);
    expect(win.startIndex).toBe(94);
    expect(win.endIndex - win.startIndex).toBeLessThan(30);
    expect(win.topSpacerPx).toBe(94 * 44);
    expect(win.bottomSpacerPx).toBeGreaterThan(0);
  });

  it("renders backend-computed Greeks, provenance badges, crossed rows, and zero internal jargon", () => {
    const chain: OptionChainResponseDto = {
      exchange: "NSE",
      underlying: "NIFTY",
      expiry: "2026-12-31",
      spot_1e4: 245_000_000,
      atm_strike_1e4: 245_000_000,
      updated_at: "2026-12-30T09:15:00Z",
      rows: [
        makeRow(24_450, false, "LIVE_REAL", false),
        makeRow(24_500, true, "LIVE_REAL", false),
        makeRow(24_550, false, "HIST_REAL", false),
        makeRow(24_600, false, "BACKFILL_SYNTH", false),
        makeRow(24_650, false, "BACKFILL_SYNTH", true),
      ],
    };

    const html = renderToStaticMarkup(<L5OptionChain initialChain={chain} />);
    expect(html).toContain("24,500.00");
    expect(html).toContain("Live Feed");
    expect(html).toContain("Historical");
    expect(html).toContain("Synthetic Fill");
    expect(html).toContain("Crossed Book");
    expect(html).toContain("14.50%");
    expect(html).toContain("0.5100");
    expect(html).toContain("₹1,25,000.00");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
  });
});
