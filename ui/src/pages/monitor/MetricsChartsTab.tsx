import { ObsidianSvgChart } from "./ObsidianSvgChart";
import type { MonitorMetricRangeResponseDto } from "@/lib/api";

export type MonitorWindow = "15m" | "1h" | "6h" | "24h" | "7d";

export interface MetricsChartsTabProps {
  window: MonitorWindow;
  seriesById: Record<string, MonitorMetricRangeResponseDto | undefined>;
  loading?: boolean;
  degraded?: boolean;
  onWindowChange: (w: MonitorWindow) => void;
  onBookmarkWindow?: (queryId: string, window: MonitorWindow) => void;
}

const METRIC_CATALOG: Array<{
  id: string;
  title: string;
  subtitle: string;
  unit: string;
  color: string;
}> = [
  {
    id: "order_latency_p50",
    title: "Order Latency (p50 Median)",
    subtitle: "Half of all requests complete faster than this value",
    unit: "ms",
    color: "#10b981",
  },
  {
    id: "order_latency_p95",
    title: "Order Latency (p95)",
    subtitle: "95th percentile execution and API round-trip",
    unit: "ms",
    color: "#3b82f6",
  },
  {
    id: "order_latency_p99",
    title: "Order Latency (p99 Tail)",
    subtitle: "Slowest 1% tail latency across the selected window",
    unit: "ms",
    color: "#f59e0b",
  },
  {
    id: "broker_ws_lag_ms",
    title: "Broker Feed Tick Lag",
    subtitle: "Maximum delay from exchange tick to local ingest",
    unit: "ms",
    color: "#38bdf8",
  },
  {
    id: "cpu_usage_pct",
    title: "Host CPU Utilization",
    subtitle: "Aggregate compute load across active services",
    unit: "%",
    color: "#a78bfa",
  },
  {
    id: "memory_rss_mb",
    title: "Active Host Memory Footprint",
    subtitle: "Total resident RAM used by TrueFill processes",
    unit: "MB",
    color: "#10b981",
  },
  {
    id: "disk_headroom_pct",
    title: "Disk Headroom Remaining",
    subtitle: "Free SSD capacity available before warning threshold",
    unit: "%",
    color: "#22d3ee",
  },
  {
    id: "api_error_rate_5m",
    title: "Server Error Rate (5m)",
    subtitle: "Requests returning unexpected server failures",
    unit: "/s",
    color: "#f43f5e",
  },
  {
    id: "nats_stream_depth",
    title: "Event Queue Depth",
    subtitle: "Pending buffered events awaiting background processing",
    unit: "msgs",
    color: "#fb923c",
  },
  {
    id: "pg_pool_utilization",
    title: "Database Active Connections",
    subtitle: "Pooled database connections currently in flight",
    unit: "conn",
    color: "#60a5fa",
  },
  {
    id: "dropped_logs_rate",
    title: "Dropped Log Rate (Safety Shed)",
    subtitle: "Non-blocking log drops under extreme burst load",
    unit: "/s",
    color: "#facc15",
  },
  {
    id: "vault_seal_state",
    title: "Secret Vault Ready State",
    subtitle: "1 = unlocked & ready, 0 = locked / sealed",
    unit: "flag",
    color: "#34d399",
  },
];

const WINDOWS: MonitorWindow[] = ["15m", "1h", "6h", "24h", "7d"];

export function MetricsChartsTab({
  window,
  seriesById,
  loading = false,
  degraded = false,
  onWindowChange,
  onBookmarkWindow,
}: MetricsChartsTabProps) {
  return (
    <div className="space-y-4" data-testid="metrics-charts-tab">
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[#232730] bg-[#12151C] p-3.5 text-xs">
        <div>
          <h3 className="text-sm font-semibold text-[#F3F5F8]">
            System Metrics &amp; Performance Charts
          </h3>
          <p className="text-[#A0A8B8]">
            Pre-approved health series capped at 180 points per chart with 5-minute offline cache.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <div
            className="flex items-center gap-1 rounded-lg border border-[#232730] bg-[#0A0B0D] p-1"
            role="group"
            aria-label="Metrics time window"
          >
            {WINDOWS.map((w) => (
              <button
                key={w}
                type="button"
                onClick={() => onWindowChange(w)}
                className={`rounded-md px-2.5 py-1 font-mono text-[11px] font-medium ${
                  window === w ? "bg-[#262C38] text-white" : "text-[#A0A8B8] hover:text-white"
                }`}
              >
                {w}
              </button>
            ))}
          </div>
          {onBookmarkWindow && (
            <button
              type="button"
              onClick={() => onBookmarkWindow("order_latency_p99", window)}
              className="rounded-lg border border-blue-500/40 bg-blue-950/30 px-3 py-1.5 font-medium text-blue-200 hover:bg-blue-900/40"
            >
              Bookmark Metric Window
            </button>
          )}
        </div>
      </div>

      <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
        {METRIC_CATALOG.map((metric) => {
          const resp = seriesById[metric.id];
          return (
            <ObsidianSvgChart
              key={metric.id}
              title={metric.title}
              subtitle={metric.subtitle}
              unit={resp?.unit || metric.unit}
              points={resp?.points ?? []}
              strokeColor={metric.color}
              degraded={degraded || Boolean(resp?.degraded)}
              loading={loading && !resp}
            />
          );
        })}
      </div>
    </div>
  );
}
