import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { SEVENTEEN_VIEW_NAV, SidebarNav } from "@/shell/SidebarNav";
import { SessionExpiredReAuthModal, StepUpReAuthModal } from "@/shell/StepUpReAuthModal";
import { AuditLogTab } from "./AuditLogTab";
import { SecuritySessionsPage } from "./SecuritySessionsPage";

describe("Security & Sessions Console + 17-View Navigation (01.4-01.9, 00.5, 18.5)", () => {
  it("renders KPI cards, active devices, recovery repair banner, tabs, and Okabe-Ito colorblind toggle", () => {
    const html = renderToStaticMarkup(
      <SecuritySessionsPage colorblindPalette={true} needsTotpRepair={true} failedLogins7d={3} />,
    );
    expect(html).toContain("Login, Auth &amp; Security");
    expect(html).toContain("Colorblind Palette: Okabe-Ito On");
    expect(html).toContain("Register Touch ID Passkey");
    expect(html).toContain("Regenerate Recovery Codes");
    expect(html).toContain("Pair your replacement phone authenticator app");
    expect(html).toContain("Active Sessions");
    expect(html).toContain("Passkeys Registered");
    expect(html).toContain("7-Day Failed Logins");
    expect(html).toContain("Remote Lock");
    expect(html).toContain("Sign Out Device");
    expect(html).toContain("Read-Only Automation Keys");
    expect(html).toContain("Security Audit Log");
    expect(html).not.toMatch(/\b(C27|Shamir|KV v2|PKCE|PromQL|Place Order|Buy Now)\b/i);
  });

  it("renders AuditLogTab category filters and CSV export button", () => {
    const html = renderToStaticMarkup(
      <AuditLogTab
        events={[
          {
            created_at: "2026-12-31T08:00:00Z",
            event_type: "FAILED_LOGIN",
            ip_addr: "127.0.0.1",
            detail_redacted: "reason=invalid_totp",
          },
        ]}
        counts={{ all: 1, sign_ins: 0, step_up: 0, failed_lockouts: 1, api_keys: 0 }}
        category="all"
        onCategoryChange={() => undefined}
        onExportCsv={() => undefined}
        exportedCsv={null}
      />,
    );
    expect(html).toContain("Export Audit CSV");
    expect(html).toContain("Failed &amp; Lockouts");
    expect(html).toContain("FAILED_LOGIN");
  });

  it("renders all 17 hierarchical operator navigation views, Step-Up modal, and Session Expired recovery modal", () => {
    expect(SEVENTEEN_VIEW_NAV).toHaveLength(17);
    const navHtml = renderToStaticMarkup(
      <SidebarNav activeView="security" onSelect={() => undefined} />,
    );
    expect(navHtml).toContain("Login, Auth &amp; Security");
    expect(navHtml).toContain("Broker Hub");
    expect(navHtml).toContain("Secret Vault");
    expect(navHtml).toContain("Logs &amp; Monitor");

    const modalHtml = renderToStaticMarkup(
      <StepUpReAuthModal
        open={true}
        actionLabel="Seal Secret Vault"
        onCancel={() => undefined}
        onConfirm={() => undefined}
      />,
    );
    expect(modalHtml).toContain("Confirm With 6-Digit Phone Code");
    expect(modalHtml).toContain("Seal Secret Vault");
    expect(modalHtml).toContain("Step-Up 6-Digit Code");

    const expiredHtml = renderToStaticMarkup(
      <SessionExpiredReAuthModal
        open={true}
        username="owner"
        onRestored={() => undefined}
        onSignOut={() => undefined}
      />,
    );
    expect(expiredHtml).toContain("Session Expired — Sign Back In");
    expect(expiredHtml).toContain("Resume Session");
    expect(expiredHtml).not.toMatch(/\b(C27|Shamir|KV v2|PKCE|PromQL)\b/i);
  });
});
