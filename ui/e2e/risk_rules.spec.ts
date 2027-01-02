import { expect, test } from "@playwright/test";

const QA_URL = process.env.QA_URL ?? "http://127.0.0.1:8080";

const VIEWPORTS = [
  { name: "desktop", width: 1440, height: 900 },
  { name: "tablet", width: 768, height: 1024 },
  { name: "mobile", width: 390, height: 844 },
];

for (const vp of VIEWPORTS) {
  test(`Risk & Rules screen loads cleanly on ${vp.name} (${vp.width}x${vp.height})`, async ({
    page,
  }) => {
    const errors: string[] = [];
    page.on("pageerror", (err) => errors.push(err.message));

    await page.setViewportSize({ width: vp.width, height: vp.height });
    await page.goto(`${QA_URL}/risk`, { waitUntil: "domcontentloaded" });

    // Either shows the Risk & Rules page directly or the auth gate when unauthenticated.
    const bodyText = (await page.locator("body").textContent()) ?? "";
    expect(bodyText.length).toBeGreaterThan(20);
    expect(errors).toEqual([]);
  });
}
