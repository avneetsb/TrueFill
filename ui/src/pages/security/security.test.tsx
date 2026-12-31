import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { SEVENTEEN_VIEW_NAV, SidebarNav } from "@/shell/SidebarNav";
import { StepUpReAuthModal } from "@/shell/StepUpReAuthModal";
import { SecuritySessionsPage } from "./SecuritySessionsPage";

describe("Security & Sessions Console + 17-View Navigation (01.4-01.9, 00.5, 18.5)", () => {
  it("renders active devices, remote lock, recovery regeneration, read-only keys, CSV export, and Okabe-Ito colorblind toggle", () => {
    const html = renderToStaticMarkup(<SecuritySessionsPage colorblindPalette={true} />);
    expect(html).toContain("Login, Auth &amp; Security");
    expect(html).toContain("Colorblind Palette: Okabe-Ito On");
    expect(html).toContain("Register Touch ID Passkey");
    expect(html).toContain("Regenerate Recovery Codes");
    expect(html).toContain("Remote Lock");
    expect(html).toContain("Sign Out Device");
    expect(html).toContain("Read-Only Automation Keys");
    expect(html).toContain("Export Audit CSV");
    expect(html).not.toMatch(/\b(C27|Place Order|Buy Now)\b/i);
  });

  it("renders all 17 hierarchical operator navigation views and Step-Up confirmation modal", () => {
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
  });
});
