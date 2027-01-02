import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { GlobalCommandPalette17 } from "./GlobalCommandPalette17";
import { OperationalStateOverlays } from "./OperationalStateOverlays";
import { ResponsiveShellAdapters } from "./ResponsiveShellAdapters";

const FORBIDDEN_JARGON = /\b(OAuth|PKCE|KV v2|HMAC|Shamir|OpenBao|PromQL|C24|C25|C26|C27)\b/i;
const FORBIDDEN_MANUAL_TRADE = /\b(Buy Call|Sell Call|Place Order|Buy Now|Quick Trade)\b/i;

describe("Responsive Shell Adapters, Operational Overlays & 17-View Command Palette (00.5, 02.8-19.10)", () => {
  it("renders Desktop 1440px, Tablet 768px compact rail, and Mobile 390px 17-view drawer with Okabe-Ito colorblind token attribute", () => {
    const desktopHtml = renderToStaticMarkup(
      <ResponsiveShellAdapters
        viewport="desktop"
        activeView="brokers"
        colorblindPalette={true}
        onSelectView={() => undefined}
      />,
    );
    expect(desktopHtml).toContain('data-viewport="desktop"');
    expect(desktopHtml).toContain('data-colorblind="okabe-ito"');
    expect(desktopHtml).toContain("Broker Hub");
    expect(desktopHtml).toContain("Logs &amp; Monitor");

    const tabletHtml = renderToStaticMarkup(
      <ResponsiveShellAdapters
        viewport="tablet"
        activeView="monitor"
        onSelectView={() => undefined}
      />,
    );
    expect(tabletHtml).toContain('data-testid="tablet-shell-768"');
    expect(tabletHtml).toContain("w-16");

    const mobileHtml = renderToStaticMarkup(
      <ResponsiveShellAdapters
        viewport="mobile"
        activeView="overview"
        mobileDrawerOpen={true}
        onSelectView={() => undefined}
      />,
    );
    expect(mobileHtml).toContain('data-testid="mobile-shell-390"');
    expect(mobileHtml).toContain("EMERGENCY STOP");
    expect(mobileHtml).toContain("Mobile Complete 17-View Menu Drawer");
    expect(mobileHtml).toContain("Secret Vault");
    expect(mobileHtml).not.toMatch(FORBIDDEN_JARGON);
    expect(mobileHtml).not.toMatch(FORBIDDEN_MANUAL_TRADE);
  });

  it("renders Halted, Holiday, Expiry Payoff, Inbound Webhook Audit Drawer, Demotion Modal, Offline, and Maintenance states cleanly", () => {
    const html = renderToStaticMarkup(
      <OperationalStateOverlays
        halted={true}
        marketHolidayLabel="Republic Day — NSE & MCX Closed"
        offline={true}
        maintenanceBanner="Fyers rate-limit governor cooling down for 12s"
        showExpiryPayoffStrip={true}
        showWebhookAuditDrawer={true}
        webhookReceipts={[
          {
            receipt_id: "01960000-0000-7000-8000-000000000301",
            source: "dhan_oms",
            hmac_verified: true,
            http_status: 200,
            payload_sha256: "a1b2c3d4e5f6",
            summary_redacted: "Verified broker fill confirmation accepted cleanly.",
            received_at: "2027-01-02T03:45:00Z",
          },
        ]}
        showDemotionModal={true}
      />,
    );
    expect(html).toContain("Trading Halted (Emergency Stop Active)");
    expect(html).toContain("Market Closed / Holiday Mode");
    expect(html).toContain("Network Offline — Cached Recovery Bar");
    expect(html).toContain("Broker Rate-Limit / Maintenance Notice");
    expect(html).toContain("Expiry Switcher &amp; Read-Only Payoff Curve Preview");
    expect(html).toContain("Inbound Webhook Delivery Audit Log");
    expect(html).toContain("Signature Verified");
    expect(html).toContain("Wind Down &amp; Demote Strategy");
    expect(html).not.toMatch(FORBIDDEN_JARGON);
    expect(html).not.toMatch(FORBIDDEN_MANUAL_TRADE);
  });

  it("renders 18.5 Global 17-View Command Palette with Okabe-Ito colorblind switch and live search hits", () => {
    const html = renderToStaticMarkup(
      <GlobalCommandPalette17
        open={true}
        colorblindPalette={true}
        initialHits={[
          {
            view_id: "brokers",
            route: "/brokers",
            category: "broker",
            title: "Dhan F&O Primary",
            subtitle: "Connected · Paper Mode",
          },
        ]}
        onSelectView={() => undefined}
        onToggleColorblind={() => undefined}
        onClose={() => undefined}
      />,
    );
    expect(html).toContain("17 Hierarchical Operator Views (17)");
    expect(html).toContain("Colorblind Palette: On");
    expect(html).toContain("Dhan F&amp;O Primary");
    expect(html).not.toMatch(FORBIDDEN_JARGON);
    expect(html).not.toMatch(FORBIDDEN_MANUAL_TRADE);
  });
});
