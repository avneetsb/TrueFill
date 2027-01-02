import { expect, test } from "@playwright/test";

const VIEWPORTS = [
  { name: "desktop-1440", width: 1440, height: 900 },
  { name: "tablet-768", width: 768, height: 1024 },
  { name: "mobile-390", width: 390, height: 844 },
];

const FORBIDDEN_JARGON_RE =
  /\b(?:C(?:0[1-9]|1[0-9]|2[0-7])|RACE-\d+|ARCH-\d+|TFWL|BLAKE3|pgvector|HNSW|BOCPD|CompactL5|Float16|Valkey|NATS|AngelOne|Upstox|META_GBDT|SURVIVAL_EXIT|FALLBACK_DEGRADED|WARN_PSI)\b/;
const FORBIDDEN_MANUAL_TRADE_RE = /Buy Call|Sell Call|Place Manual Order|Quick Trade/i;

for (const vp of VIEWPORTS) {
  test(`AI & Market Mood renders cleanly at ${vp.name} with zero overflow, jargon, or manual trade controls`, async ({
    page,
  }) => {
    const errors: string[] = [];
    page.on("pageerror", (err) => errors.push(err.message));

    await page.setViewportSize({ width: vp.width, height: vp.height });
    await page.goto("/ml-autofactory", { waitUntil: "domcontentloaded" });

    const overflow = await page.evaluate(
      () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
    );
    expect(overflow).toBeLessThanOrEqual(2);

    const text = await page.textContent("body");
    expect(text ?? "").not.toMatch(FORBIDDEN_JARGON_RE);
    expect(text ?? "").not.toMatch(FORBIDDEN_MANUAL_TRADE_RE);
    expect(errors).toEqual([]);
  });
}
