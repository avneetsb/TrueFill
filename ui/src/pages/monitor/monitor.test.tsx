import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { LogsMonitorPage } from "./LogsMonitorPage";
import { clampWaterfallBar, OrderTraceWaterfallTab } from "./OrderTraceWaterfallTab";

const FORBIDDEN_MONITOR_JARGON = /\b(PromQL|TraceQL|OTLP|Zstd-19|JetStream|C26|C27|OpenBao)\b/i;
const FORBIDDEN_MANUAL_TRADE = /\b(Buy Call|Sell Call|Place Order|Buy Now|Quick Trade)\b/i;

describe("17 · Logs & Monitor React Screens (17.1-17.9)", () => {
  it("renders service health matrix, obsidian SVG charts, <= 1.28 GB storage gauge, 90% auto-trim alert, and degraded banner with zero jargon", () => {
    const html = renderToStaticMarkup(
      <LogsMonitorPage
        obsDegraded={true}
        initialStorage={{
          prometheus_bytes: 500_000_000,
          nats_tf_logs_bytes: 250_000_000,
          zstd_archive_bytes: 250_000_000,
          tempo_bytes: 260_000_000,
          total_bytes: 1_260_000_000,
          cap_bytes: 1_374_389_534,
          utilization_pct: 92,
          within_cap: true,
          auto_trim_recommended: true,
          audited_at: "2026-12-31T04:00:00Z",
        }}
      />,
    );

    expect(html).toContain("Logs &amp; Monitor");
    expect(html).toContain("Minimal-RAM Mode Active");
    expect(html).toContain("api-gateway");
    expect(html).toContain("Order Round-Trip Latency (p95)");
    expect(html).toContain("Monitoring Storage Cap (&lt;= 1.28 GB)");
    expect(html).toContain("90% Auto-Trim Threshold Reached");
    expect(html).toContain("Trim Now");
    expect(html).not.toMatch(FORBIDDEN_MONITOR_JARGON);
    expect(html).not.toMatch(FORBIDDEN_MANUAL_TRADE);
  });

  it("renders live 150ms batched log stream with JSON detail inspector and saved views", () => {
    const html = renderToStaticMarkup(<LogsMonitorPage initialSubTab="logs" />);
    expect(html).toContain("Live Stream (150ms batches)");
    expect(html).toContain("Log Detail Inspector");
    expect(html).toContain("Errors &amp; Warnings");
    expect(html).not.toMatch(FORBIDDEN_MONITOR_JARGON);
  });

  it("clamps order trace waterfall bars strictly within 100% preventing horizontal overflow", () => {
    const overflow = clampWaterfallBar(85, 45);
    expect(overflow.offset + overflow.width).toBeLessThanOrEqual(100);
    const neg = clampWaterfallBar(-12, 0);
    expect(neg.offset).toBe(0);
    expect(neg.width).toBeGreaterThanOrEqual(0.5);

    const html = renderToStaticMarkup(
      <OrderTraceWaterfallTab
        traceId="trace-overflow-check"
        spans={[
          {
            span_id: "sp-overflow",
            service: "tf-oms",
            operation: "broker_ack",
            offset_pct: 85,
            width_pct: 40,
            duration_us: 450,
            status: "OK",
            attributes: {},
          },
        ]}
      />,
    );
    expect(html).toContain('data-offset="85.0"');
    expect(html).toContain('data-width="15.0"');
    expect(html).not.toMatch(FORBIDDEN_MONITOR_JARGON);
  });

  it("renders non-silenceable P0 safety badge, P1/P2 silence action, Grafana SSO link, and 1-click scrubbed bundle download", () => {
    const html = renderToStaticMarkup(<LogsMonitorPage initialSubTab="alerts" />);
    expect(html).toContain("Critical Safety (P0 — Cannot Be Silenced)");
    expect(html).toContain("Silence (up to 4h)");
    expect(html).toContain('href="/grafana/"');
    expect(html).toContain("Download Support Bundle");
    expect(html).not.toMatch(FORBIDDEN_MONITOR_JARGON);
    expect(html).not.toMatch(FORBIDDEN_MANUAL_TRADE);
  });
});
