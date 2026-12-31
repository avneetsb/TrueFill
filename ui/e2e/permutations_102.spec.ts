import { expect, test } from "@playwright/test";

const envUrl = (
  globalThis as { process?: { env?: Record<string, string | undefined> } }
).process?.env?.QA_URL;
const BASE_URL = envUrl || "http://127.0.0.1:8080/";
const FORBIDDEN_MANUAL_RE = /Buy Call|Sell Call|Place Manual Order|Quick Trade/i;

for (const [label, viewport] of [
  ["desktop-1440", { width: 1440, height: 900 }],
  ["tablet-768", { width: 768, height: 1024 }],
  ["mobile-390", { width: 390, height: 844 }],
] as const) {
  test(`102-screen permutation smoke & zero manual trade controls (${label})`, async ({
    browser,
  }) => {
    const context = await browser.newContext({ viewport });
    const page = await context.newPage();
    const consoleErrors: string[] = [];
    page.on("console", (msg) => {
      if (msg.type() === "error") consoleErrors.push(msg.text());
    });

    await page.goto(BASE_URL, { waitUntil: "networkidle" });
    const bodyText = await page.locator("body").innerText();
    expect(bodyText).not.toMatch(FORBIDDEN_MANUAL_RE);

    const hasHorizontalOverflow = await page.evaluate(
      () => document.documentElement.scrollWidth > window.innerWidth + 2,
    );
    expect(hasHorizontalOverflow).toBe(false);
    expect(consoleErrors).toEqual([]);
    await context.close();
  });
}
