import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import {
  BrokerFeedHealth,
  isBrokerFeedStale,
  STALE_FEED_THRESHOLD_MS,
} from "./BrokerFeedHealth";
import type { BrokerHealthDto, ReconciliationDiffDto } from "@/lib/api";

const INTERNAL_SPEC_CODE_RE = /\bC(?:0[1-9]|1[0-9]|2[0-3])\b/;

describe("BrokerFeedHealth view", () => {
  it("renders all 3 segment-locked brokers, INR cash, stale-feed alert, and zero internal jargon", () => {
    const brokers: BrokerHealthDto[] = [
      {
        broker_id: 1,
        broker_name: "Dhan",
        segment: "F&O (NSE/BSE Derivatives)",
        status: "CONNECTED",
        available_cash_paise: 125_000_000,
        collateral_paise: 45_000_000,
        utilized_margin_paise: 28_500_000,
        p95_latency_us: 48,
        active_sockets: 3,
        heartbeat_age_ms: 180,
        manual_auth_url: null,
        updated_at: "2026-12-30T09:15:00Z",
      },
      {
        broker_id: 2,
        broker_name: "Zerodha",
        segment: "Equities (NSE Cash)",
        status: "CONNECTED",
        available_cash_paise: 82_000_000,
        collateral_paise: 20_000_000,
        utilized_margin_paise: 14_200_000,
        p95_latency_us: 62,
        active_sockets: 2,
        heartbeat_age_ms: 240,
        manual_auth_url: null,
        updated_at: "2026-12-30T09:15:00Z",
      },
      {
        broker_id: 3,
        broker_name: "Fyers",
        segment: "Commodities (MCX)",
        status: "MANUAL_AUTH_REQUIRED",
        available_cash_paise: 64_000_000,
        collateral_paise: 10_000_000,
        utilized_margin_paise: 0,
        p95_latency_us: 79,
        active_sockets: 0,
        heartbeat_age_ms: 4_200,
        manual_auth_url: "https://api-t1.fyers.in/api/v3/generate-authcode",
        updated_at: "2026-12-30T09:15:00Z",
      },
    ];
    const diffs: ReconciliationDiffDto[] = [
      {
        diff_id: "01960000-0000-7000-8000-000000000101",
        broker_name: "Dhan",
        kind: "MARGIN_SNAPSHOT_DRIFT",
        symbol: "NFO:NIFTY:FUT:20261231:0:FUT",
        expected_value_paise: 28_500_000,
        observed_value_paise: 28_512_500,
        severity: "LOW",
        status: "RECONCILED",
        detected_at: "2026-12-30T09:15:00Z",
      },
    ];

    const html = renderToStaticMarkup(
      <BrokerFeedHealth initialBrokers={brokers} initialDiffs={diffs} />,
    );
    expect(html).toContain("Dhan");
    expect(html).toContain("Zerodha");
    expect(html).toContain("Fyers");
    expect(html).toContain("₹12,50,000.00");
    expect(html).toContain("MANUAL AUTH REQUIRED");
    expect(html).toContain("Feed stale (4200 ms");
    expect(html).toContain("Complete Manual Sign-In");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
    expect(html).not.toMatch(/\bTOTP\b/i);

    expect(isBrokerFeedStale(STALE_FEED_THRESHOLD_MS)).toBe(false);
    expect(isBrokerFeedStale(STALE_FEED_THRESHOLD_MS + 1)).toBe(true);
  });
});
