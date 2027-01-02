import { expect, test } from "@playwright/test";

const JARGON_RE =
  /\b(?:C(?:0[1-9]|1[0-9]|2[0-7])|DR-OPE|LCB|Vector similarity|SPREAD_TOO_WIDE|DAILY_NSE_BSE)\b/i;
const MANUAL_TRADE_RE = /\b(place order|manual trade|custom order|buy now|sell now)\b/i;

const VIEWPORTS = [
  { name: "desktop", width: 1440, height: 900 },
  { name: "tablet", width: 768, height: 1024 },
  { name: "mobile", width: 390, height: 844 },
] as const;

for (const vp of VIEWPORTS) {
  test(`Trade Journal (${vp.name} ${vp.width}x${vp.height}) loads cleanly without horizontal overflow, jargon, or manual trade UI`, async ({
    page,
  }) => {
    const consoleErrors: string[] = [];
    page.on("console", (msg) => {
      if (msg.type() === "error") consoleErrors.push(msg.text());
    });

    await page.setViewportSize({ width: vp.width, height: vp.height });
    const resp = await page.goto("/");
    expect(resp?.status()).toBeLessThan(500);

    const overflow = await page.evaluate(
      () => document.documentElement.scrollWidth > document.documentElement.clientWidth + 2,
    );
    expect(overflow, `horizontal overflow at ${vp.width}px`).toBe(false);

    const bodyText = await page.locator("body").innerText();
    expect(bodyText).not.toMatch(JARGON_RE);
    expect(bodyText).not.toMatch(MANUAL_TRADE_RE);

    const unexpectedErrors = consoleErrors.filter((e) => !e.includes("401"));
    expect(unexpectedErrors).toEqual([]);
  });
}
