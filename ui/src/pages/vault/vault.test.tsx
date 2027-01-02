import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { SecretVaultPage } from "./SecretVaultPage";

const FORBIDDEN_VAULT_JARGON =
  /\b(Shamir|KV v2|HCL|C25|ARCH-04|RACE-28|PKCE|PromQL|Place Order|Buy Now|Sell Now|Buy Call|Sell Call)\b/i;

describe("Secret Vault Control Center (16.1-16.8)", () => {
  it("renders locked unlock console, LocalDevMemoryOnly warning, P0 access-rule drift alert, masked inventory, Test All, and Emergency Seal with zero jargon", () => {
    const html = renderToStaticMarkup(
      <SecretVaultPage
        initialSealed={true}
        initialInitialized={true}
        initialStorageMode="LocalDevMemoryOnly"
        initialPolicyDrift={true}
        initialOpenPositions={2}
      />,
    );

    expect(html).toContain("Secret Vault &amp; Key Control Center");
    expect(html).toContain("Status: Locked (0/2)");
    expect(html).toContain("Submit Key 1 &amp; Unlock Vault");
    expect(html).toContain("Auto-Unlock From USB Vault");
    expect(html).toContain("temporary in-memory development mode");
    expect(html).toContain("Run Persistent Setup");
    expect(html).toContain("Access rule drift detected");
    expect(html).toContain("Repair Access Rules");
    expect(html).toContain("••••7a2f");
    expect(html).toContain("History");
    expect(html).toContain("Test All");
    expect(html).toContain("Emergency Seal");
    expect(html).toContain("What this means in plain English");
    expect(html).not.toMatch(FORBIDDEN_VAULT_JARGON);
  });

  it("renders first-time persistent setup (16.2) with one-time recovery kit prompt when uninitialized", () => {
    const html = renderToStaticMarkup(
      <SecretVaultPage initialSealed={true} initialInitialized={false} />,
    );

    expect(html).toContain("Initialize Persistent Encrypted Vault");
    expect(html).toContain("SHOWN ONCE ONLY");
    expect(html).toContain("Generate 3 Recovery Keys");
    expect(html).not.toMatch(FORBIDDEN_VAULT_JARGON);
  });

  it("renders unlocked inventory across all 5 domains, 7 access policy rows, empty backup card, and zero jargon (16.1/16.4/16.8)", () => {
    const html = renderToStaticMarkup(
      <SecretVaultPage initialSealed={false} initialInitialized={true} />,
    );

    expect(html).toContain("UNLOCKED · ENCRYPTED DISK");
    expect(html).toContain("Dhan F&amp;O Primary API Credentials");
    expect(html).toContain("Zerodha Kite Equity API Credentials");
    expect(html).toContain("Fyers Failover &amp; MCX API Credentials");
    expect(html).toContain("Telegram Bot Notification Token");
    expect(html).toContain("SMTP Email Relay Credentials");
    expect(html).toContain("Encrypted Backup Key");
    expect(html).toContain("Operator Auth Signing Master Key");
    expect(html).toContain("Live Approval Signing Key");
    expect(html).toContain("AI Strategy Lab (Overnight Research)");
    expect(html).toContain("HARD-BLOCKED (0 ACCESS)");
    expect(html).toContain("Create First USB Snapshot");
    expect(html).not.toMatch(FORBIDDEN_VAULT_JARGON);
  });

  it("renders fail-closed unreachable error state (16.4) with retry button", () => {
    const html = renderToStaticMarkup(
      <SecretVaultPage initialSealed={true} initialUnreachable={true} />,
    );

    expect(html).toContain("Secret Vault service is temporarily unreachable");
    expect(html).toContain("Retry Vault Health Check");
    expect(html).not.toMatch(FORBIDDEN_VAULT_JARGON);
  });
});
