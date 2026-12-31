import { defineConfig } from "@playwright/test";

const envUrl = (
  globalThis as { process?: { env?: Record<string, string | undefined> } }
).process?.env?.QA_URL;

export default defineConfig({
  testDir: "./e2e",
  timeout: 60_000,
  retries: 0,
  use: {
    baseURL: envUrl || "http://127.0.0.1:8080/",
    headless: true,
    trace: "retain-on-failure",
  },
});
