import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { ExportBundleModal } from "./ExportBundleModal";
import { LogsMonitorPage } from "./LogsMonitorPage";
import { clampWaterfallBar, OrderTraceWaterfallTab } from "./OrderTraceWaterfallTab";

const FORBIDDEN_MONITOR_JARGON =
  /\b(PromQL|TraceQL|OTLP|Zstd-19|JetStream|Valkey|NATS|BLAKE3|C26|C27|OpenBao|TF_LOGS)\b/i;
const FORBIDDEN_MANUAL_TRADE = /\b(Buy Call|Sell Call|Place Order|Buy Now|Quick Trade)\b/i;

describe("17 · Logs & Monitor React Screens (17.1-17.9)", () => {
  it("renders service health matrix, obsidian SVG multi-series chart, <= 1.28 GB storage gauge, 90% auto-trim alert, and degraded banner with zero jargon", () => {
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
    expect(html).toContain("Services Healthy");
    expect(html).toContain("Tick-to-Order p99");
    expect(html).toContain("Errors (Last 1h)");
    expect(html).toContain("Monitor Storage Cap");
    expect(html).toContain("Minimal-RAM Mode Active");
    expect(html).toContain("View Startup Guide");
    expect(html).toContain("api-gateway");
    expect(html).toContain("Order Round-Trip Latency (p50 / p95 / p99)");
    expect(html).toContain("Monitoring Storage Cap (&lt;= 1.28 GB)");
    expect(html).toContain("90% Auto-Trim Threshold Reached");
    expect(html).toContain("Trim Now");
    expect(html).not.toMatch(FORBIDDEN_MONITOR_JARGON);
    expect(html).not.toMatch(FORBIDDEN_MANUAL_TRADE);
  });

  it("renders live 150ms batched log stream with JSON detail inspector, 0 SECRETS badge, and saved views", () => {
    const html = renderToStaticMarkup(<LogsMonitorPage initialSubTab="logs" />);
    expect(html).toContain("Live Stream (150ms batches)");
    expect(html).toContain("Download Scrubbed Logs");
    expect(html).toContain("Log Detail Inspector");
    expect(html).toContain("0 SECRETS");
    expect(html).toContain("Errors &amp; Warnings");
    expect(html).toContain("Open Matching Order Trace");
    expect(html).not.toMatch(FORBIDDEN_MONITOR_JARGON);
    expect(html).not.toMatch(FORBIDDEN_MANUAL_TRADE);
  });

  it("renders Metrics & Charts catalog tab with all allowlisted charts and window selector", () => {
    const html = renderToStaticMarkup(<LogsMonitorPage initialSubTab="metrics" />);
    expect(html).toContain("System Metrics &amp; Performance Charts");
    expect(html).toContain("Order Latency (p50 Median)");
    expect(html).toContain("Order Latency (p99 Tail)");
    expect(html).toContain("Host CPU Utilization");
    expect(html).toContain("Active Host Memory Footprint");
    expect(html).toContain("Disk Headroom Remaining");
    expect(html).toContain("Secret Vault Ready State");
    expect(html).not.toMatch(FORBIDDEN_MONITOR_JARGON);
    expect(html).not.toMatch(FORBIDDEN_MANUAL_TRADE);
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
            depth: 1,
            service: "tf-oms",
            operation: "broker_ack",
            offset_pct: 85,
            width_pct: 40,
            duration_us: 450,
            status: "OK",
            attributes: { broker: "dhan" },
          },
        ]}
      />,
    );
    expect(html).toContain('data-offset="85.0"');
    expect(html).toContain('data-width="15.0"');
    expect(html).toContain("Search Another Trace");
    expect(html).toContain("Selected Span Details");
    expect(html).not.toMatch(FORBIDDEN_MONITOR_JARGON);
  });

  it("renders non-silenceable P0 safety badge, P1/P2 silence action, bookmarks card, Grafana SSO link, and 1-click scrubbed bundle download", () => {
    const html = renderToStaticMarkup(
      <LogsMonitorPage
        initialSubTab="alerts"
        initialBookmarks={[
          {
            bookmark_id: "bm-1",
            kind: "trace_id",
            title: "Morning Spike Trace",
            query_json: { trace_id: "trace-ord-9901" },
            note: "Investigate broker ack jitter",
            created_at: "2026-12-31T03:45:00Z",
          },
        ]}
      />,
    );
    expect(html).toContain("Critical Safety (P0 — Cannot Be Silenced)");
    expect(html).toContain("Silence (up to 4h)");
    expect(html).toContain("Saved Log &amp; Trace Bookmarks (1)");
    expect(html).toContain("Morning Spike Trace");
    expect(html).toContain("Authenticated Grafana Deep-Link");
    expect(html).toContain("Zero-Trust Sign-In Active");
    expect(html).toContain("Anonymous Access Blocked");
    expect(html).toContain('href="/grafana/"');
    expect(html).toContain("Download Support Bundle");
    expect(html).not.toMatch(FORBIDDEN_MONITOR_JARGON);
    expect(html).not.toMatch(FORBIDDEN_MANUAL_TRADE);
  });

  it("renders Export Scrubbed Support Bundle modal with dual-pass redaction and verified digest", () => {
    const html = renderToStaticMarkup(
      <ExportBundleModal
        open={true}
        exporting={false}
        availableServices={["api-gateway", "event-worker"]}
        lastDigest="abcdef0123456789"
        lastSizeBytes={2048}
        onClose={() => {}}
        onConfirmExport={() => {}}
      />,
    );
    expect(html).toContain("Export Scrubbed Support Bundle (.json)");
    expect(html).toContain("Dual-Pass Secret Redaction Enabled");
    expect(html).toContain("Cryptographic Digest Verified");
    expect(html).toContain("abcdef0123456789");
    expect(html).not.toMatch(FORBIDDEN_MONITOR_JARGON);
    expect(html).not.toMatch(FORBIDDEN_MANUAL_TRADE);
  });

  it("renders mobile (17.8) and tablet (17.9) responsive layouts with zero jargon", () => {
    const mobileHtml = renderToStaticMarkup(<LogsMonitorPage viewportHint="mobile" />);
    expect(mobileHtml).toContain('data-viewport-layout="mobile"');
    expect(mobileHtml).toContain("Services Healthy");
    expect(mobileHtml).toContain("Errors (Last 1h)");
    expect(mobileHtml).not.toMatch(FORBIDDEN_MONITOR_JARGON);

    const tabletHtml = renderToStaticMarkup(<LogsMonitorPage viewportHint="tablet" />);
    expect(tabletHtml).toContain('data-viewport-layout="tablet"');
    expect(tabletHtml).toContain("Order Latency &amp; Service Health");
    expect(tabletHtml).not.toMatch(FORBIDDEN_MONITOR_JARGON);
  });
});
