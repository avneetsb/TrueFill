import { expect, test } from "@playwright/test";

const VIEWPORTS = [
  { name: "desktop", width: 1440, height: 900 },
  { name: "tablet", width: 768, height: 1024 },
  { name: "mobile", width: 390, height: 844 },
] as const;

for (const vp of VIEWPORTS) {
  test(`Live Promotions renders cleanly on ${vp.name} (${vp.width}x${vp.height})`, async ({
    page,
  }) => {
    await page.setViewportSize({ width: vp.width, height: vp.height });
    await page.goto("/");
    const navBtn = page.getByRole("button", { name: /Live Promotions/i }).first();
    if (await navBtn.isVisible().catch(() => false)) {
      await navBtn.click();
    } else {
      await page.keyboard.press("g");
      await page.keyboard.press("9");
    }
    const view = page.getByTestId("lifecycle-matrix-view");
    await expect(view).toBeVisible({ timeout: 10_000 });
    await expect(view.getByText("Live Promotions")).toBeVisible();
  });
}
