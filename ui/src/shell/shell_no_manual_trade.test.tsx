import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { MobileBottomNav } from "@/responsive/MobileBottomNav";
import { DEFAULT_SAFETY_HEADER_STATE, SafetyHeader } from "./SafetyHeader";
import { L5OptionChain } from "@/views/L5OptionChain";
import { ActionCenterView } from "@/views/ActionCenterView";

const FORBIDDEN_MANUAL_TRADE_RE = /Buy Call|Sell Call|Place Manual Order|Quick Trade|Place Order/i;
const INTERNAL_SPEC_CODE_RE = /\bC(?:0[1-9]|1[0-9]|2[0-3])\b/;

describe("shell_no_manual_trade", () => {
  it("renders 08:45 IST Pre-Market Risk and CAS lockout banners with Automated Only badge and strictly zero manual trade controls", () => {
    const headerHtml = renderToStaticMarkup(
      <SafetyHeader
        initialState={{
          ...DEFAULT_SAFETY_HEADER_STATE,
          casLockoutActive: true,
        }}
      />,
    );
    const chainHtml = renderToStaticMarkup(<L5OptionChain />);
    const approvalsHtml = renderToStaticMarkup(<ActionCenterView />);
    const mobileNavHtml = renderToStaticMarkup(
      <MobileBottomNav activeTab="overview" onSelectTab={() => {}} />,
    );

    expect(headerHtml).toContain("Automated Only — Intraday MIS");
    expect(headerHtml).toContain("08:45 IST Pre-Market Risk:");
    expect(headerHtml).toContain("CAS Window Lockout Active");
    expect(headerHtml).toContain("KILL SWITCH");
    expect(mobileNavHtml).toContain("Risk &amp; Top-20");

    for (const html of [headerHtml, chainHtml, approvalsHtml, mobileNavHtml]) {
      expect(html).not.toMatch(FORBIDDEN_MANUAL_TRADE_RE);
      expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
    }
  });
});
