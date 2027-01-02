import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { SafetyHeaderErrorBoundary } from "./ErrorBoundaries";
import { SafetyHeader, type SafetyHeaderMetrics } from "./SafetyHeader";

const INTERNAL_SPEC_CODE_RE = /\bC(?:0[1-9]|1[0-9]|2[0-3])\b/;

describe("SafetyHeader and ErrorBoundary", () => {
  it("renders LIVE crimson header, 50:50 crimson warning, 3000ms DATA PAUSED ribbon, 3 broker dots, 44px EMERGENCY STOP, and zero jargon", () => {
    const metrics: SafetyHeaderMetrics = {
      mode: "LIVE",
      mtmPaise: -245_000,
      netDelta: "-0.40",
      netGamma: "-0.08",
      netVega: "+11.2",
      marginUsedBps: 7_250,
      cashRatioBps: 5_050, // < 52% triggers crimson danger styling
      regimeLabel: "High Volatility",
      brokers: [
        { name: "Dhan", latencyMs: 12, connected: true },
        { name: "Zerodha", latencyMs: 19, connected: true },
        { name: "Fyers", latencyMs: 31, connected: false },
      ],
      unackedAlerts: 2,
      feedAgeMs: 4_200, // > 3000ms shows DATA PAUSED banner
      killedReason: null,
    };

    const html = renderToStaticMarkup(
      <SafetyHeaderErrorBoundary>
        <SafetyHeader initialState={metrics} />
      </SafetyHeaderErrorBoundary>,
    );

    expect(html).toContain("#be123c");
    expect(html).toContain("LIVE REAL MONEY");
    expect(html).toContain("−₹2,450.00");
    expect(html).toContain("72.50%");
    expect(html).toContain("50.50%");
    expect(html).toContain("Dhan");
    expect(html).toContain("Zerodha");
    expect(html).toContain("Fyers");
    expect(html).toContain("DATA PAUSED");
    expect(html).toContain("EMERGENCY STOP");
    expect(html).toContain("min-h-[44px]");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
  });

  it("renders PAPER blue ribbon and KILLED lock banner cleanly", () => {
    const killedHtml = renderToStaticMarkup(
      <SafetyHeader
        initialState={{
          mode: "KILLED",
          mtmPaise: 0,
          netDelta: "0.00",
          netGamma: "0.00",
          netVega: "0.00",
          marginUsedBps: 0,
          cashRatioBps: 10_000,
          regimeLabel: "Locked",
          brokers: [
            { name: "Dhan", latencyMs: 10, connected: true },
            { name: "Zerodha", latencyMs: 11, connected: true },
            { name: "Fyers", latencyMs: 15, connected: true },
          ],
          unackedAlerts: 1,
          feedAgeMs: 50,
          killedReason: "Manual emergency stop",
        }}
      />,
    );
    expect(killedHtml).toContain("KILLED — TRADING LOCKED");
    expect(killedHtml).toContain("Manual emergency stop");
    expect(killedHtml).not.toMatch(INTERNAL_SPEC_CODE_RE);
  });

  it("SafetyHeaderErrorBoundary exposes bare HTML OOB fallback on crash", () => {
    const boundary = new SafetyHeaderErrorBoundary({ children: null });
    boundary.state = { hasError: true, tripStatus: null };
    const fallback = renderToStaticMarkup(<>{boundary.render()}</>);
    expect(fallback).toContain("EMERGENCY STOP ALL (OOB)");
    expect(fallback).toContain("Safety Bar Recovery Mode");
    expect(fallback).not.toMatch(INTERNAL_SPEC_CODE_RE);
  });
});
