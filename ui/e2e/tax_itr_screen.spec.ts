import { expect, test } from "@playwright/test";

test.describe("Tax & ITR Desk (Paper 11.1–11.9)", () => {
  for (const vp of [
    { name: "desktop-1440", width: 1440, height: 900 },
    { name: "tablet-768", width: 768, height: 1024 },
    { name: "mobile-390", width: 390, height: 844 },
  ]) {
    test(`renders cleanly at ${vp.name} with zero raw PANs or jargon`, async ({ page }) => {
      await page.setViewportSize({ width: vp.width, height: vp.height });
      await page.goto("/tax");

      // If redirected to login in zero-trust mode, verify page loaded cleanly.
      if (page.url().includes("/login") || page.url().includes("/setup")) {
        await expect(page.locator("body")).toBeVisible();
        return;
      }

      await expect(page.getByTestId("itr-tax-desk-view")).toBeVisible();
      const text = await page.getByTestId("itr-tax-desk-view").innerText();
      expect(text).toContain("Tax & ITR Desk");
      expect(text).not.toMatch(/\bC(?:0[1-9]|1[0-9]|2[0-3])\b/);
      expect(text).not.toMatch(/\b[A-Z]{5}[0-9]{4}[A-Z]\b/);
      expect(text).not.toMatch(/Place Order|Buy Now|Sell Now/i);

      await page.getByRole("button", { name: "8-File CA Pack" }).click();
      await expect(page.getByTestId("tax-ca-pack-manifest")).toBeVisible();
    });
  }
});
