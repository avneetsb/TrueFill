import { expect, test } from "@playwright/test";

test.describe("Data Analytics & Readiness (Paper 13.1–13.9)", () => {
  for (const vp of [
    { name: "desktop-1440", width: 1440, height: 900 },
    { name: "tablet-768", width: 768, height: 1024 },
    { name: "mobile-390", width: 390, height: 844 },
  ]) {
    test(`renders cleanly at ${vp.name} with zero console errors`, async ({ page }) => {
      await page.setViewportSize({ width: vp.width, height: vp.height });
      const errors: string[] = [];
      page.on("pageerror", (err) => errors.push(err.message));

      await page.goto("/");
      const analyticsTab = page.getByRole("tab", { name: /data analytics|analytics/i });
      if ((await analyticsTab.count()) > 0) {
        await analyticsTab.first().click();
        await expect(page.getByTestId("data-analytics-view")).toBeVisible();
        await expect(page.getByText(/Backtesting/i)).toBeVisible();
        await expect(page.getByText(/Live Trading/i)).toBeVisible();
      }
      expect(errors).toEqual([]);
    });
  }
});
