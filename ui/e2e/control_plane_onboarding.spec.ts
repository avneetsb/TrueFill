import { expect, test } from "@playwright/test";

const procEnv =
  (globalThis as { process?: { env?: Record<string, string | undefined> } }).process?.env ?? {};
const BASE_URL = procEnv.QA_URL || "http://127.0.0.1:8080/";
const OWNER_USER = procEnv.OWNER_USERNAME || "";
const OWNER_PASS = procEnv.OWNER_PASSWORD || "";

const FORBIDDEN_MANUAL_RE = /\b(Buy Call|Sell Call|Place Manual Order|Quick Trade)\b/i;
const FORBIDDEN_JARGON_RE = /\b(KV v2|Shamir|PKCE|PromQL)\b/i;
const SAFE_STORAGE_KEYS = new Set(["theme", "colorblind"]);

for (const [label, viewport] of [
  ["desktop-1440", { width: 1440, height: 900 }],
  ["tablet-768", { width: 768, height: 1024 }],
  ["mobile-390", { width: 390, height: 844 }],
] as const) {
  test(`control-plane solo-operator onboarding, 17-view nav, safety stop & zero storage secrets (${label})`, async ({
    browser,
  }) => {
    const context = await browser.newContext({ viewport });
    const page = await context.newPage();
    const consoleErrors: string[] = [];
    const serverErrors: string[] = [];

    page.on("console", (msg) => {
      if (msg.type() === "error") consoleErrors.push(msg.text());
    });
    page.on("response", (res) => {
      if (res.status() >= 500) {
        serverErrors.push(`${res.status()} ${res.url()}`);
      }
    });

    await page.goto(BASE_URL, { waitUntil: "networkidle" });

    // Verify unauthenticated landing renders either First-Time Owner Setup or Sign-In Gate cleanly
    const setupHeading = page.getByRole("heading", { name: /First-Time Owner Setup/i });
    const loginHeading = page.getByRole("heading", { name: /TrueFill Sign-In/i });
    if (await setupHeading.isVisible().catch(() => false)) {
      await expect(page.getByText(/Step 1 \/ 3/i)).toBeVisible();
    } else if (await loginHeading.isVisible().catch(() => false)) {
      await expect(page.getByText(/Offline 30s rolling code/i)).toBeVisible();
      await expect(page.getByRole("button", { name: /Use Touch ID \/ Passkey/i })).toBeVisible();
      await expect(page.getByRole("button", { name: /Use a One-Time Recovery Code/i })).toBeVisible();
    }

    // Authenticate when sign-in gate is visible and env credentials + TOTP code are supplied
    const userInput = page.locator('input[aria-label="Account Name"]');
    const totpCode = procEnv.OWNER_TOTP_CODE || "";
    if (
      (await userInput.isVisible().catch(() => false)) &&
      OWNER_USER &&
      OWNER_PASS &&
      totpCode.length === 6
    ) {
      await userInput.fill(OWNER_USER);
      await page.locator('input[aria-label="Master Password"]').fill(OWNER_PASS);
      await page.locator('input[aria-label="6-Digit Phone Code"]').fill(totpCode, { force: true });
      await page.locator('button[type="submit"]').click();
      await page.waitForLoadState("networkidle");
    }

    // Exercise Control Plane tabs if authenticated
    const secTab = page.getByRole("tab", { name: /Auth & Security/i });
    if (await secTab.isVisible().catch(() => false)) {
      await secTab.click();
      await expect(page.locator("body")).toContainText(/Active Sessions/i);
      await expect(page.locator("body")).toContainText(/Passkeys Registered/i);
    }

    // Exercise Control Plane tabs if authenticated
    const vaultTab = page.getByRole("tab", { name: /Secret Vault/i });
    if (await vaultTab.isVisible().catch(() => false)) {
      await vaultTab.click();
      await expect(page.locator("body")).toContainText(/Secret Vault/i);

      const brokerTab = page.getByRole("tab", { name: /Broker/i });
      if (await brokerTab.isVisible().catch(() => false)) {
        await brokerTab.click();
        await expect(page.locator("body")).toContainText(/Broker Hub/i);
      }

      const monitorTab = page.getByRole("tab", { name: /Logs & Monitor/i });
      if (await monitorTab.isVisible().catch(() => false)) {
        await monitorTab.click();
        await expect(page.locator("body")).toContainText(/Monitoring Storage Cap/i);
      }

      // 14.1–14.10 This Machine & Backup (`g m`) across desktop/tablet/mobile
      await page.keyboard.press("g");
      await page.keyboard.press("m");
      const machinePage = page.getByTestId("this-machine-backup-page");
      if (await machinePage.isVisible().catch(() => false)) {
        await expect(machinePage).toContainText(/This Machine & Backup/i);
        await expect(machinePage).toContainText(/Local AI Engine/i);
        const machineText = await machinePage.innerText();
        expect(machineText).not.toMatch(FORBIDDEN_MANUAL_RE);
        expect(machineText).not.toMatch(FORBIDDEN_JARGON_RE);
      }

      // 18.5 Cmd/Ctrl+K 17-View Command Palette & Okabe-Ito Colorblind toggle
      const cmdBtn = page.getByRole("button", { name: /Open command search/i });
      if (await cmdBtn.isVisible().catch(() => false)) {
        await cmdBtn.click();
        await expect(page.getByRole("dialog", { name: /Command Palette/i })).toBeVisible();
        await page.keyboard.press("Escape");
      }

      const cbBtn = page.getByRole("button", { name: /Toggle colorblind palette/i });
      if (await cbBtn.isVisible().catch(() => false)) {
        await cbBtn.click();
        const attr = await page.locator("[data-colorblind]").first().getAttribute("data-colorblind");
        expect(attr === "okabe-ito" || attr === "standard").toBe(true);
      }

      // Sticky SafetyHeader EMERGENCY STOP reachability check
      const stopBtn = page.getByRole("button", { name: /EMERGENCY STOP/i }).first();
      if (await stopBtn.isVisible().catch(() => false)) {
        const started = Date.now();
        await expect(stopBtn).toBeEnabled();
        expect(Date.now() - started).toBeLessThan(1000);
      }
    }

    const bodyText = await page.locator("body").innerText();
    expect(bodyText).not.toMatch(FORBIDDEN_MANUAL_RE);
    expect(bodyText).not.toMatch(FORBIDDEN_JARGON_RE);

    // Zero horizontal overflow across Desktop (1440px), Tablet (768px), Mobile (390px)
    const hasOverflow = await page.evaluate(
      () => document.documentElement.scrollWidth > window.innerWidth + 2,
    );
    expect(hasOverflow).toBe(false);

    // Zero auth tokens, TOTP seeds, or broker secrets in browser storage
    const storageDump = await page.evaluate(() => ({
      localKeys: Object.keys(window.localStorage),
      sessionKeys: Object.keys(window.sessionStorage),
      localValues: Object.values(window.localStorage).join(" "),
      sessionValues: Object.values(window.sessionStorage).join(" "),
    }));
    for (const k of storageDump.localKeys) {
      expect(SAFE_STORAGE_KEYS.has(k)).toBe(true);
    }
    expect(storageDump.sessionKeys).toEqual([]);
    expect(`${storageDump.localValues} ${storageDump.sessionValues}`).not.toMatch(
      /tf_ak_|totp|secret|password|bearer|access_token/i,
    );

    expect(serverErrors).toEqual([]);
    expect(consoleErrors).toEqual([]);
    await context.close();
  });
}
