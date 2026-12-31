import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { SecretVaultPage } from "./SecretVaultPage";

const FORBIDDEN_VAULT_JARGON = /\b(Shamir|KV v2|HCL|C25|Place Order|Buy Now)\b/i;

describe("Secret Vault Control Center (16.1-16.8)", () => {
  it("renders locked unlock console, LocalDevMemoryOnly warning, P0 access-rule drift alert, masked inventory, Test All, and Emergency Seal with zero jargon", () => {
    const html = renderToStaticMarkup(
      <SecretVaultPage
        initialSealed={true}
        initialStorageMode="LocalDevMemoryOnly"
        initialPolicyDrift={true}
        initialOpenPositions={2}
      />,
    );

    expect(html).toContain("Secret Vault");
    expect(html).toContain("Status: Locked (0/2)");
    expect(html).toContain("Submit Unlock Key");
    expect(html).toContain("temporary in-memory development mode");
    expect(html).toContain("Access rule drift detected");
    expect(html).toContain("Repair Access Rules");
    expect(html).toContain("••••7a2f");
    expect(html).toContain("Restore Previous Version");
    expect(html).toContain("Test All");
    expect(html).toContain("Emergency Seal");
    expect(html).not.toMatch(FORBIDDEN_VAULT_JARGON);
  });
});
