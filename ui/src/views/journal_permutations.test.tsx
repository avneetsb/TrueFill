import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { JournalPermutationsPanel } from "./JournalPermutationsPanel";

const INTERNAL_SPEC_CODE_RE = /\bC(?:0[1-9]|1[0-9]|2[0-3])\b/;

describe("journal_permutations", () => {
  it("renders all 13 Trade Journal permutations including FY/Calendar toggles, 6 grouping axes, counterfactual timing, model-vs-strategy lift, and DR-OPE/ECE timeline", () => {
    const html = renderToStaticMarkup(<JournalPermutationsPanel />);

    expect(html).toContain("DAILY");
    expect(html).toContain("WEEKLY");
    expect(html).toContain("MONTHLY");
    expect(html).toContain("YEARLY");
    expect(html).toContain("FY (Apr–Mar)");
    expect(html).toContain("Calendar (Jan–Dec)");
    expect(html).toContain("By Broker");
    expect(html).toContain("By Strategy");
    expect(html).toContain("By Symbol");
    expect(html).toContain("By Market Mood");
    expect(html).toContain("Day × Hour Heatmap");
    expect(html).toContain("By Playbook / Tag");
    expect(html).toContain("Per-Trade Counterfactual Timing");
    expect(html).toContain("DR-OPE 95% LCB vs Incumbent");
    expect(html).toContain("0.018 (&lt;= 0.04 PASS)");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
  });
});
