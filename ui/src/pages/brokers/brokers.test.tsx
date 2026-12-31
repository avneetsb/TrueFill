import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { BrokerHubPage } from "./BrokerHubPage";

const FORBIDDEN_JARGON = /\b(OAuth|PKCE|KV v2|HMAC|OpenBao|C24|C25|C27)\b/i;
const FORBIDDEN_MANUAL_TRADE = /\b(Buy Call|Sell Call|Place Order|Buy Now|Quick Trade)\b/i;

describe("15 · Broker Hub React Screens (15.1-15.10)", () => {
  it("renders all 3 Indian broker cards, SEBI static IP banner, dev-vault warning, mobile checklist, and zero jargon or manual trade controls", () => {
    const html = renderToStaticMarkup(
      <BrokerHubPage vaultDevMemoryMode={true} viewportHint="mobile" />,
    );
    expect(html).toContain("Broker Hub");
    expect(html).toContain("Dhan");
    expect(html).toContain("Zerodha Kite");
    expect(html).toContain("Fyers");
    expect(html).toContain("SEBI Whitelisted Static IP");
    expect(html).toContain("203.0.113.10");
    expect(html).toContain("Temporary Development Vault Active");
    expect(html).toContain("08:45 IST Mobile Quick Reconnect");
    expect(html).toContain("₹8,50,000.50");
    expect(html).not.toMatch(FORBIDDEN_JARGON);
    expect(html).not.toMatch(FORBIDDEN_MANUAL_TRADE);
  });

  it("renders write-only partial rotation wizard with live phone-code preview countdown", () => {
    const html = renderToStaticMarkup(<BrokerHubPage initialModal="rotate" />);
    expect(html).toContain("Rotate Broker Credentials");
    expect(html).toContain("Leave any field blank to keep its current saved value untouched.");
    expect(html).toContain("Live Phone-Code Preview");
    expect(html).toContain("482910");
    expect(html).toContain("Refreshes in 24s");
    expect(html).not.toMatch(FORBIDDEN_JARGON);
  });

  it("renders daily morning 1-click sign-in and CAPTCHA manual redirect paste fallback", () => {
    const html = renderToStaticMarkup(<BrokerHubPage initialModal="reconnect" />);
    expect(html).toContain("Start 1-Click Daily Sign-In");
    expect(html).toContain("CAPTCHA / Manual Redirect Paste Fallback");
    expect(html).toContain("Complete Manual Sign-In");
    expect(html).not.toMatch(FORBIDDEN_JARGON);
  });

  it("renders strictly read-only 8-point connection check drawer with probe history", () => {
    const html = renderToStaticMarkup(<BrokerHubPage initialModal="probe" />);
    expect(html).toContain("8-Point Read-Only Connection Check");
    expect(html).toContain("Never submits orders");
    expect(html).toContain("Recent Check History (1)");
    expect(html).toContain("8. SEBI Static IP Match");
    expect(html).not.toMatch(FORBIDDEN_JARGON);
    expect(html).not.toMatch(FORBIDDEN_MANUAL_TRADE);
  });

  it("enforces HTTP 412 dev-vault guard on mode switch and HTTP 409 open-position guard on disconnect", () => {
    const modeHtml = renderToStaticMarkup(
      <BrokerHubPage initialModal="mode" vaultDevMemoryMode={true} />,
    );
    expect(modeHtml).toContain("Trading Mode Governance");
    expect(modeHtml).toContain("HTTP 412 guard");

    const wipeHtml = renderToStaticMarkup(
      <BrokerHubPage initialModal="disconnect" openPositionsCount={2} />,
    );
    expect(wipeHtml).toContain("Open Position Safety Guard (409)");
    expect(wipeHtml).toContain("2 open intraday");
    expect(wipeHtml).not.toMatch(FORBIDDEN_JARGON);
    expect(wipeHtml).not.toMatch(FORBIDDEN_MANUAL_TRADE);
  });
});
