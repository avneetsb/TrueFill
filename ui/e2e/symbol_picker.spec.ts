import { expect, test } from "@playwright/test";

const INTERNAL_JARGON_RE = /\bC(?:0[1-9]|1[0-9]|2[0-3])\b/;
const MANUAL_TRADE_RE = /\b(place order|manual trade|buy now|sell now)\b/i;

const VIEWPORTS = [
  { name: "desktop", width: 1440, height: 900 },
  { name: "tablet", width: 768, height: 1024 },
  { name: "mobile", width: 390, height: 844 },
] as const;

for (const vp of VIEWPORTS) {
  test(`Symbol Picker (${vp.name} ${vp.width}x${vp.height}) loads cleanly without horizontal overflow or jargon`, async ({
    page,
  }) => {
    const consoleErrors: string[] = [];
    page.on("console", (msg) => {
      if (msg.type() === "error") consoleErrors.push(msg.text());
    });

    await page.setViewportSize({ width: vp.width, height: vp.height });
    const resp = await page.goto("/");
    expect(resp?.status()).toBeLessThan(500);

    // Confirm no horizontal overflow across viewport
    const overflow = await page.evaluate(
      () => document.documentElement.scrollWidth > document.documentElement.clientWidth + 2,
    );
    expect(overflow, `horizontal overflow at ${vp.width}px`).toBe(false);

    // Unauthenticated shell must still avoid internal spec jargon and manual trade forms
    const bodyText = await page.locator("body").innerText();
    expect(bodyText).not.toMatch(INTERNAL_JARGON_RE);
    expect(bodyText).not.toMatch(MANUAL_TRADE_RE);

    // Ignore expected 401 probes when unauthenticated against strict forward_auth
    const unexpectedErrors = consoleErrors.filter((e) => !e.includes("401"));
    expect(unexpectedErrors).toEqual([]);
  });
}
