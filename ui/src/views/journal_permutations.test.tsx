import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { JournalPermutationsPanel } from "./JournalPermutationsPanel";

const JARGON_RE =
  /\b(?:C(?:0[1-9]|1[0-9]|2[0-7])|DR-OPE|LCB|ECE|DAY_HOUR|Vector similarity|SPREAD_TOO_WIDE|DAILY_NSE_BSE|Rust)\b/i;

describe("journal_permutations", () => {
  it("renders period toggles, 6 grouping axes, timing lift, and plain-English learning checks with zero jargon", () => {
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
    expect(html).toContain("Day &amp; Hour Heatmap");
    expect(html).toContain("By Playbook");
    expect(html).toContain("Timing Opportunities &amp; Assistant Lift");
    expect(html).toContain("Confidence-Bound Reward vs Current");
    expect(html).toContain("1.8% (Under 4% Limit)");
    expect(html).toContain("var(--color-profit)");
    expect(html).not.toMatch(/emerald-|rose-|amber-/i);
    expect(html).not.toMatch(JARGON_RE);
  });
});
