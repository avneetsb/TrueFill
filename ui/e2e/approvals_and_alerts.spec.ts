import { expect, test } from "@playwright/test";

const procEnv =
  (globalThis as { process?: { env?: Record<string, string | undefined> } }).process?.env ?? {};
const BASE_URL = procEnv.QA_URL || "http://127.0.0.1:8080/";

const FORBIDDEN_MANUAL_RE = /\b(Buy Call|Sell Call|Place Manual Order|Quick Trade)\b/i;
const FORBIDDEN_JARGON_RE = /\b(KV v2|Shamir|PKCE|PromQL)\b/i;

for (const [label, viewport] of [
  ["desktop-1440", { width: 1440, height: 900 }],
  ["tablet-768", { width: 768, height: 1024 }],
  ["mobile-390", { width: 390, height: 844 }],
] as const) {
  test(`approvals & alerts screen responsive layout and zero overflow (${label})`, async ({
    browser,
  }) => {
    const context = await browser.newContext({ viewport });
    const page = await context.newPage();
    await page.goto(BASE_URL, { waitUntil: "networkidle" });

    const tab = page.getByRole("tab", { name: /Approvals & Alerts/i });
    if (await tab.isVisible().catch(() => false)) {
      await tab.click();
      await expect(page.locator("[data-testid='action-center-view']")).toBeVisible();
      const bodyText = await page.locator("body").innerText();
      expect(bodyText).not.toMatch(FORBIDDEN_MANUAL_RE);
      expect(bodyText).not.toMatch(FORBIDDEN_JARGON_RE);
    }

    const hasOverflow = await page.evaluate(
      () => document.documentElement.scrollWidth > window.innerWidth + 2,
    );
    expect(hasOverflow).toBe(false);
    await context.close();
  });
}
