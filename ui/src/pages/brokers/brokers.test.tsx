import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { BrokerHubPage } from "./BrokerHubPage";

const FORBIDDEN_JARGON = /\b(OAuth|PKCE|KV v2|HMAC|OpenBao|C24|C25|C27)\b/i;
const FORBIDDEN_MANUAL_TRADE = /\b(Buy Call|Sell Call|Place Order|Buy Now|Quick Trade)\b/i;

function stripAllowedCallbackUrls(html: string): string {
  return html.replace(/\/api\/v1\/brokers\/oauth\/callback\/[a-z0-9-]+/gi, "/callback-url");
}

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
    expect(html).toContain("482 910");
    expect(html).toContain("Refreshes in 24s");
    expect(stripAllowedCallbackUrls(html)).not.toMatch(FORBIDDEN_JARGON);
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

  it("renders setup wizard (15.2) with 3-step stepper, copyable portal checklist, and dry-run button", () => {
    const html = renderToStaticMarkup(<BrokerHubPage initialModal="setup" />);
    expect(html).toContain("Connect");
    expect(html).toContain("Dry Run");
    expect(html).toContain("Live Phone-Code Preview");
    expect(stripAllowedCallbackUrls(html)).not.toMatch(FORBIDDEN_JARGON);
    expect(html).not.toMatch(FORBIDDEN_MANUAL_TRADE);
  });

  it("renders 15.5 operational states: loading skeleton, gateway timeout error, expired callback link, and 0-of-3 onboarding", () => {
    const loadingHtml = renderToStaticMarkup(<BrokerHubPage initialLoading={true} />);
    expect(loadingHtml).toContain("Broker Hub");
    expect(loadingHtml).not.toMatch(FORBIDDEN_JARGON);

    const errHtml = renderToStaticMarkup(
      <BrokerHubPage initialError="Gateway timed out after 5s" />,
    );
    expect(errHtml).toContain("Gateway timed out after 5s");
    expect(errHtml).not.toMatch(FORBIDDEN_JARGON);

    const expiredHtml = renderToStaticMarkup(
      <BrokerHubPage oauthCallbackNotice={{ error: "Sign-in link expired after 5 minutes" }} />,
    );
    expect(expiredHtml).toContain("One-click login link expired safely");
    expect(expiredHtml).not.toMatch(FORBIDDEN_JARGON);

    const emptyHtml = renderToStaticMarkup(<BrokerHubPage initialBrokers={[]} />);
    expect(emptyHtml).toContain("0");
    expect(emptyHtml).not.toMatch(FORBIDDEN_JARGON);
  });

  it("renders 15.4 safety guards (static IP mismatch) and 15.10 tablet layout without jargon", () => {
    const ipMismatchHtml = renderToStaticMarkup(
      <BrokerHubPage
        viewportHint="tablet"
        initialIpCheck={{
          check_id: "ip-check-mismatch-1",
          observed_ipv4: "198.51.100.42",
          expected_sebi_ipv4: "203.0.113.10",
          source_a_ip: "198.51.100.42",
          source_b_ip: "198.51.100.42",
          is_match: false,
          message: "Current outbound address differs from your SEBI registered IP.",
          checked_at: "2026-12-31T03:15:00Z",
        }}
      />,
    );
    expect(ipMismatchHtml).toContain("198.51.100.42");
    expect(ipMismatchHtml).toContain("203.0.113.10");
    expect(ipMismatchHtml).not.toMatch(FORBIDDEN_JARGON);
    expect(ipMismatchHtml).not.toMatch(FORBIDDEN_MANUAL_TRADE);
  });
});
