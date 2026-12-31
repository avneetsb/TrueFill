import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { IdleLockPage } from "./IdleLockPage";
import { LoginPage } from "./LoginPage";
import { OwnerSetupPage } from "./OwnerSetupPage";
import { RecoveryLoginModal } from "./RecoveryLoginModal";

const FORBIDDEN_JARGON = /\b(C2[4-7]|C0[1-9]|C1[0-9]|Shamir|KV v2|HCL|PKCE|Place Order|Buy Now)\b/i;

describe("Login, Owner Setup & Idle Lock Screens (01.1-01.9)", () => {
  it("renders sealed-vault banner, lockout countdown, passkey & recovery triggers with zero internal jargon", () => {
    const html = renderToStaticMarkup(<LoginPage vaultSealed={true} lockoutSeconds={900} />);
    expect(html).toContain("TrueFill Sign-In");
    expect(html).toContain("Secret Vault is currently locked after restart");
    expect(html).toContain("Locked for 900s countdown");
    expect(html).toContain("Use Touch ID / Passkey");
    expect(html).toContain("Use a One-Time Recovery Code");
    expect(html).not.toMatch(FORBIDDEN_JARGON);
  });

  it("renders first-time owner setup and recovery sign-in modal cleanly", () => {
    const setupHtml = renderToStaticMarkup(<OwnerSetupPage />);
    expect(setupHtml).toContain("First-Time Owner Setup");
    expect(setupHtml).toContain("Create Owner Account");
    expect(setupHtml).not.toMatch(FORBIDDEN_JARGON);

    const recHtml = renderToStaticMarkup(
      <RecoveryLoginModal onClose={() => undefined} onRecovered={() => undefined} />,
    );
    expect(recHtml).toContain("Sign In with Recovery Code");
    expect(recHtml).not.toMatch(FORBIDDEN_JARGON);
  });

  it("keeps EMERGENCY STOP active while idle-locked", () => {
    const html = renderToStaticMarkup(<IdleLockPage username="owner" emergencyStopped={false} />);
    expect(html).toContain("EMERGENCY STOP");
    expect(html).toContain("Workspace Locked (owner)");
    expect(html).toContain("Unlock Session");
    expect(html).not.toMatch(FORBIDDEN_JARGON);
  });
});
