import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { IdleLockPage } from "./IdleLockPage";
import { LoginPage } from "./LoginPage";
import { OwnerSetupPage } from "./OwnerSetupPage";
import { buildQrMatrix, QrCodeSvg } from "./QrCodeSvg";
import { RecoveryLoginModal } from "./RecoveryLoginModal";
import { TotpCodeInput } from "./TotpCodeInput";

const FORBIDDEN_JARGON = /\b(C2[4-7]|C0[1-9]|C1[0-9]|Shamir|KV v2|HCL|PKCE|PromQL|Place Order|Buy Now)\b/i;

describe("Login, Owner Setup, QR, TOTP & Idle Lock Screens (01.1-01.9)", () => {
  it("renders sealed-vault banner, lockout countdown, passkey & recovery triggers with zero internal jargon", () => {
    const html = renderToStaticMarkup(<LoginPage vaultSealed={true} lockoutSeconds={900} />);
    expect(html).toContain("TrueFill Sign-In");
    expect(html).toContain("Secret Vault is currently locked after restart");
    expect(html).toContain("Locked for 900s countdown");
    expect(html).toContain("Use Touch ID / Passkey");
    expect(html).toContain("Use a One-Time Recovery Code");
    expect(html).toContain("Offline 30s rolling code");
    expect(html).not.toMatch(FORBIDDEN_JARGON);
  });

  it("renders first-time owner setup wizard and recovery sign-in modal cleanly", () => {
    const setupHtml = renderToStaticMarkup(<OwnerSetupPage />);
    expect(setupHtml).toContain("First-Time Owner Setup");
    expect(setupHtml).toContain("Create Owner Account");
    expect(setupHtml).toContain("Auto-Lock After Idle");
    expect(setupHtml).not.toMatch(FORBIDDEN_JARGON);

    const recHtml = renderToStaticMarkup(
      <RecoveryLoginModal onClose={() => undefined} onRecovered={() => undefined} />,
    );
    expect(recHtml).toContain("Sign In with Recovery Code");
    expect(recHtml).toContain("Recovery Account Name");
    expect(recHtml).not.toMatch(FORBIDDEN_JARGON);
  });

  it("keeps EMERGENCY STOP active while idle-locked with phone-code & passkey unlock", () => {
    const html = renderToStaticMarkup(<IdleLockPage username="owner" emergencyStopped={false} />);
    expect(html).toContain("EMERGENCY STOP");
    expect(html).toContain("Workspace Locked (owner)");
    expect(html).toContain("Unlock Session");
    expect(html).toContain("Use Touch ID / Passkey");
    expect(html).toContain("Sign Out Completely");
    expect(html).not.toMatch(FORBIDDEN_JARGON);
  });

  it("builds a valid ISO/IEC 18004 QR matrix with finder patterns and renders crisp SVG", () => {
    const uri = "otpauth://totp/TrueFill:owner?secret=JBSWY3DPEHPK3PXP&issuer=TrueFill";
    const matrix = buildQrMatrix(uri);
    expect(matrix.length).toBeGreaterThanOrEqual(21);
    expect((matrix.length - 17) % 4).toBe(0);
    // Top-left 7x7 finder outer border corners must be dark
    expect(matrix[0][0]).toBe(true);
    expect(matrix[0][6]).toBe(true);
    expect(matrix[6][0]).toBe(true);
    expect(matrix[6][6]).toBe(true);
    // Center 3x3 of finder pattern must be dark
    expect(matrix[3][3]).toBe(true);
    // Top-right and bottom-left finder centers must be dark
    const n = matrix.length;
    expect(matrix[3][n - 4]).toBe(true);
    expect(matrix[n - 4][3]).toBe(true);

    const svg = renderToStaticMarkup(<QrCodeSvg value={uri} size={160} />);
    expect(svg).toContain("<svg");
    expect(svg).toContain("data-testid=\"qr-code-svg\"");
    expect(svg).toContain("<path d=\"M");
  });

  it("renders 6-box TotpCodeInput with paste-ready numeric cells and countdown", () => {
    const html = renderToStaticMarkup(
      <TotpCodeInput value="123456" onChange={() => undefined} />,
    );
    expect(html).toContain("digit 1");
    expect(html).toContain("digit 6");
    expect(html).toContain("s left");
    expect(html).toContain("Never SMS OTP");
  });
});
