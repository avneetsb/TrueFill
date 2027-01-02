import { expect, test } from "@playwright/test";

const VIEWPORTS = [
  { name: "desktop", width: 1440, height: 900 },
  { name: "tablet", width: 768, height: 1024 },
  { name: "mobile", width: 390, height: 844 },
];

const FORBIDDEN_MANUAL_TRADE_LABELS = [
  "Buy Call",
  "Sell Call",
  "Place Manual Order",
  "Quick Trade",
  "Buy Now",
];

const FORBIDDEN_JARGON = [
  "TFWL",
  "BLAKE3",
  "pgvector",
  "HNSW",
  "BOCPD",
  "CompactL5",
  "Float16",
  "Valkey",
  "OpenBao",
  "PromQL",
];

for (const vp of VIEWPORTS) {
  test(`option chain ${vp.name} viewport has zero overflow, zero jargon, and zero manual trade controls`, async ({
    page,
  }) => {
    const errors: string[] = [];
    page.on("pageerror", (err) => errors.push(err.message));

    await page.setViewportSize({ width: vp.width, height: vp.height });
    await page.goto("/");

    const bodyText = await page.locator("body").innerText();
    for (const bad of FORBIDDEN_MANUAL_TRADE_LABELS) {
      expect(bodyText.toLowerCase()).not.toContain(bad.toLowerCase());
    }
    for (const jargon of FORBIDDEN_JARGON) {
      expect(bodyText).not.toContain(jargon);
    }

    const overflow = await page.evaluate(
      () => document.documentElement.scrollWidth > document.documentElement.clientWidth + 1,
    );
    expect(overflow).toBe(false);
    expect(errors).toEqual([]);
  });
}
