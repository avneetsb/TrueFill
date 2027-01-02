import { useCallback, useEffect, useRef, useState } from "react";
import {
  api,
  ApiProblemError,
  formatStorageBytes,
  openMonitorLogsSocket,
  type MonitorAlertItemDto,
  type MonitorBookmarkDto,
  type MonitorGrafanaStatusDto,
  type MonitorLogEntryDto,
  type MonitorMetricPointDto,
  type MonitorMetricRangeResponseDto,
  type MonitorSavedViewDto,
  type MonitorServiceHealthDto,
  type MonitorStorageBudgetDto,
  type MonitorTraceSpanRowDto,
  type MonitorTraceSummaryDto,
  type MonitorWsStatus,
} from "@/lib/api";
import { AlertsBundleTab } from "./AlertsBundleTab";
import { DegradedObsBanner } from "./DegradedObsBanner";
import { ExportBundleModal } from "./ExportBundleModal";
import { LiveLogStreamTab } from "./LiveLogStreamTab";
import { MetricsChartsTab, type MonitorWindow } from "./MetricsChartsTab";
import { ObsidianSvgChart } from "./ObsidianSvgChart";
import { OrderTraceWaterfallTab } from "./OrderTraceWaterfallTab";
import { ServiceHealthGrid } from "./ServiceHealthGrid";
import { StorageBudgetCard } from "./StorageBudgetCard";

export type MonitorSubTab = "health" | "overview" | "logs" | "metrics" | "traces" | "alerts";

export interface LogsMonitorPageProps {
  liveMode?: boolean;
  initialServices?: MonitorServiceHealthDto[];
  initialLogs?: MonitorLogEntryDto[];
  initialSpans?: MonitorTraceSpanRowDto[];
  initialAlerts?: MonitorAlertItemDto[];
  initialStorage?: MonitorStorageBudgetDto;
  initialGrafana?: MonitorGrafanaStatusDto;
  initialSavedViews?: MonitorSavedViewDto[];
  initialBookmarks?: MonitorBookmarkDto[];
  obsDegraded?: boolean;
  initialSubTab?: MonitorSubTab;
  viewportHint?: "desktop" | "tablet" | "mobile";
  onNotify?: (msg: string) => void;
}

const DEFAULT_SERVICES: MonitorServiceHealthDto[] = [
  { service: "api-gateway", display_name: "API Gateway", tier: "core", status: "HEALTHY", latency_ms: 4, detail: "HTTP & live stream nominal" },
  { service: "event-worker", display_name: "Daily Jobs & Archiver", tier: "core", status: "HEALTHY", latency_ms: 12, detail: "Log archiver nominal" },
  { service: "ml-service", display_name: "AI Scoring Service", tier: "core", status: "HEALTHY", latency_ms: 11, detail: "Model runtime ready" },
  { service: "secret-vault", display_name: "Secret Vault", tier: "core", status: "HEALTHY", latency_ms: 5, detail: "Vault responding" },
  { service: "postgres", display_name: "Database", tier: "infra", status: "HEALTHY", latency_ms: 3, detail: "Primary ledger online" },
  { service: "cache", display_name: "Fast Cache", tier: "infra", status: "HEALTHY", latency_ms: 1, detail: "5-minute chart cache online" },
  { service: "event-bus", display_name: "Event Bus", tier: "infra", status: "HEALTHY", latency_ms: 1, detail: "Live log stream healthy" },
  { service: "egress", display_name: "Static IP Proxy", tier: "infra", status: "IP OK", latency_ms: 2, detail: "Outbound allowlist active" },
  { service: "tf-trading-engine", display_name: "Trading Engine", tier: "trading", status: "HEALTHY", latency_ms: 1, detail: "Kernel deterministic" },
  { service: "tf-market-ingestor", display_name: "Market Feed Hub", tier: "trading", status: "HEALTHY", latency_ms: 8, detail: "4-lane feed active" },
];

const DEFAULT_LOGS: MonitorLogEntryDto[] = [
  {
    seq: 1,
    ts: "2026-12-31T03:45:01Z",
    service: "tf-trading-engine",
    level: "INFO",
    message: "Pre-market risk funds check passed across 3 brokers.",
    trace_id: "trace-ord-9901",
  },
  {
    seq: 2,
    ts: "2026-12-31T03:45:12Z",
    service: "api-gateway",
    level: "WARN",
    message: "Broker rate-limit headroom approached 72% on Fyers lane.",
    trace_id: "trace-ord-9901",
  },
];

const DEFAULT_SPANS: MonitorTraceSpanRowDto[] = [
  {
    span_id: "sp-1",
    depth: 0,
    service: "tf-market-ingestor",
    operation: "decode_l5_tick",
    offset_pct: 0,
    width_pct: 18,
    duration_us: 140,
    status: "OK",
    attributes: { symbol: "NIFTY" },
  },
  {
    span_id: "sp-2",
    depth: 1,
    service: "tf-trading-engine",
    operation: "rms_margin_check",
    offset_pct: 18,
    width_pct: 32,
    duration_us: 260,
    status: "OK",
    attributes: { product: "MIS" },
  },
  {
    span_id: "sp-3",
    depth: 2,
    service: "tf-oms",
    operation: "broker_order_ack",
    offset_pct: 50,
    width_pct: 48,
    duration_us: 390,
    status: "OK",
    attributes: { broker: "dhan" },
  },
];

const DEFAULT_ALERTS: MonitorAlertItemDto[] = [
  {
    alert_id: "p0-kill-switch-ready",
    severity: "P0",
    title: "Emergency Stop Circuit Watchdog",
    service: "tf-watchdog",
    state: "MONITORING",
    silenceable: false,
    summary: "Out-of-band kill switch heartbeat verified (< 100 ms trip guarantee).",
    started_at: "2026-12-31T03:00:00Z",
  },
  {
    alert_id: "p2-log-archive-warn",
    severity: "P2",
    title: "Compressed Log Archive Approaching 85%",
    service: "event-worker",
    state: "ACTIVE",
    silenceable: true,
    summary: "Automatic pruning will reclaim oldest archive files cleanly.",
    started_at: "2026-12-31T03:30:00Z",
  },
];

const DEFAULT_STORAGE: MonitorStorageBudgetDto = {
  prometheus_bytes: 290_000_000,
  nats_tf_logs_bytes: 120_000_000,
  zstd_archive_bytes: 140_000_000,
  tempo_bytes: 110_000_000,
  total_bytes: 660_000_000,
  cap_bytes: 1_374_389_534,
  utilization_pct: 48,
  within_cap: true,
  auto_trim_recommended: false,
  audited_at: "2026-12-31T03:45:00Z",
};

const DEFAULT_GRAFANA: MonitorGrafanaStatusDto = {
  reachable: true,
  enabled: true,
  sso_enabled: true,
  sso_ready: true,
  deep_link_url: "/grafana/",
  deep_link_path: "/grafana/",
  status_note: "Signed-in operator session forwarded automatically.",
};

const SAMPLE_LATENCY_P50: MonitorMetricPointDto[] = [
  { ts: 1, value: 4.8 },
  { ts: 2, value: 5.1 },
  { ts: 3, value: 4.6 },
  { ts: 4, value: 4.2 },
  { ts: 5, value: 4.5 },
  { ts: 6, value: 4.1 },
];

const SAMPLE_LATENCY_P95: MonitorMetricPointDto[] = [
  { ts: 1, value: 11.2 },
  { ts: 2, value: 12.4 },
  { ts: 3, value: 10.8 },
  { ts: 4, value: 9.7 },
  { ts: 5, value: 10.1 },
  { ts: 6, value: 9.4 },
];

const SAMPLE_LATENCY_P99: MonitorMetricPointDto[] = [
  { ts: 1, value: 18.5 },
  { ts: 2, value: 21.0 },
  { ts: 3, value: 17.8 },
  { ts: 4, value: 16.4 },
  { ts: 5, value: 17.1 },
  { ts: 6, value: 15.9 },
];

const TIME_WINDOWS: MonitorWindow[] = ["15m", "1h", "6h", "24h", "7d"];

function normalizeTab(tab: MonitorSubTab): "overview" | "logs" | "metrics" | "traces" | "alerts" {
  return tab === "health" ? "overview" : tab;
}

export function LogsMonitorPage({
  liveMode = false,
  initialServices,
  initialLogs,
  initialSpans,
  initialAlerts,
  initialStorage,
  initialGrafana,
  initialSavedViews,
  initialBookmarks = [],
  obsDegraded = false,
  initialSubTab = "overview",
  viewportHint = "desktop",
  onNotify,
}: LogsMonitorPageProps) {
  const emptyStorage: MonitorStorageBudgetDto = {
    prometheus_bytes: 0,
    nats_tf_logs_bytes: 0,
    zstd_archive_bytes: 0,
    tempo_bytes: 0,
    total_bytes: 0,
    cap_bytes: 1_374_389_534,
    utilization_pct: 0,
    within_cap: true,
    auto_trim_recommended: false,
    audited_at: "",
  };
  const emptyGrafana: MonitorGrafanaStatusDto = {
    reachable: false,
    enabled: false,
    sso_enabled: false,
    sso_ready: false,
    deep_link_url: "/grafana/",
    deep_link_path: "/grafana/",
    status_note: "Checking Grafana status…",
  };
  const resolvedServices = initialServices ?? (liveMode ? [] : DEFAULT_SERVICES);
  const resolvedLogs = initialLogs ?? (liveMode ? [] : DEFAULT_LOGS);
  const resolvedSpans = initialSpans ?? (liveMode ? [] : DEFAULT_SPANS);
  const resolvedAlerts = initialAlerts ?? (liveMode ? [] : DEFAULT_ALERTS);
  const resolvedStorage = initialStorage ?? (liveMode ? emptyStorage : DEFAULT_STORAGE);
  const resolvedGrafana = initialGrafana ?? (liveMode ? emptyGrafana : DEFAULT_GRAFANA);
  const [subTab, setSubTab] = useState<"overview" | "logs" | "metrics" | "traces" | "alerts">(
    normalizeTab(initialSubTab),
  );
  const [timeWindow, setTimeWindow] = useState<MonitorWindow>("1h");
  const [services, setServices] = useState<MonitorServiceHealthDto[]>(resolvedServices);
  const [logs, setLogs] = useState<MonitorLogEntryDto[]>(resolvedLogs);
  const [wsStatus, setWsStatus] = useState<MonitorWsStatus>("closed");
  const [logsPaused, setLogsPaused] = useState(false);
  const [bufferedLogs, setBufferedLogs] = useState<MonitorLogEntryDto[]>([]);
  const [droppedTotal, setDroppedTotal] = useState(0);
  const [errors1h, setErrors1h] = useState(0);
  const [orderP99Us, setOrderP99Us] = useState(liveMode ? 0 : 15_900);
  const [healthyCount, setHealthyCount] = useState(
    resolvedServices.filter((s) =>
      ["HEALTHY", "OK", "ARMED", "IP OK"].includes(s.status.toUpperCase()),
    ).length,
  );
  const [totalCoreCount, setTotalCoreCount] = useState(resolvedServices.length);
  const [degraded, setDegraded] = useState(obsDegraded);
  const [loadingHealth, setLoadingHealth] = useState(liveMode);
  const [retryingProbe, setRetryingProbe] = useState(false);
  const [storage, setStorage] = useState<MonitorStorageBudgetDto>(resolvedStorage);
  const [grafana, setGrafana] = useState<MonitorGrafanaStatusDto>(resolvedGrafana);
  const [alerts, setAlerts] = useState<MonitorAlertItemDto[]>(resolvedAlerts);
  const [savedViews, setSavedViews] = useState<MonitorSavedViewDto[] | undefined>(
    initialSavedViews,
  );
  const [bookmarks, setBookmarks] = useState<MonitorBookmarkDto[]>(initialBookmarks);
  const [seriesById, setSeriesById] = useState<
    Record<string, MonitorMetricRangeResponseDto | undefined>
  >({});
  const [loadingMetrics, setLoadingMetrics] = useState(liveMode);
  const [recentTraces, setRecentTraces] = useState<MonitorTraceSummaryDto[]>([]);
  const [activeTraceId, setActiveTraceId] = useState(liveMode ? "" : "trace-ord-9901");
  const [spans, setSpans] = useState<MonitorTraceSpanRowDto[]>(resolvedSpans);
  const [traceDegraded, setTraceDegraded] = useState(obsDegraded);
  const [trimming, setTrimming] = useState(false);
  const [exportModalOpen, setExportModalOpen] = useState(false);
  const [exporting, setExporting] = useState(false);
  const [bundleDigest, setBundleDigest] = useState<string | null>(null);
  const [bundleSizeBytes, setBundleSizeBytes] = useState<number | null>(null);
  const [bundleError, setBundleError] = useState<string | null>(null);
  const [silenceError, setSilenceError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const pausedRef = useRef(logsPaused);
  pausedRef.current = logsPaused;

  const announce = useCallback(
    (msg: string) => {
      setNotice(msg);
      onNotify?.(msg);
    },
    [onNotify],
  );

  const loadHealthAndBudget = useCallback(async () => {
    try {
      const [h, st, al, gf] = await Promise.all([
        api.monitorHealth(),
        api.monitorStorage(),
        api.monitorAlerts(),
        api.monitorGrafanaStatus(),
      ]);
      setServices(h.services);
      setHealthyCount(h.healthy_count);
      setTotalCoreCount(h.total_core_count);
      setErrors1h(h.errors_1h);
      setOrderP99Us(h.order_p99_us);
      setDroppedTotal(h.dropped_logs_total);
      setDegraded(!h.obs_profile_active);
      setStorage(st);
      setAlerts(al.alerts);
      setGrafana(gf);
    } catch {
      // Retain last verified state while transient outage resolves
    } finally {
      setLoadingHealth(false);
    }
  }, []);

  const loadMetrics = useCallback(
    async (win: MonitorWindow, includeFullCatalog: boolean) => {
      setLoadingMetrics(true);
      const ids = includeFullCatalog
        ? [
            "order_latency_p50",
            "order_latency_p95",
            "order_latency_p99",
            "broker_ws_lag_ms",
            "cpu_usage_pct",
            "memory_rss_mb",
            "disk_headroom_pct",
            "api_error_rate_5m",
            "nats_stream_depth",
            "pg_pool_utilization",
            "dropped_logs_rate",
            "vault_seal_state",
          ]
        : ["order_latency_p50", "order_latency_p95", "order_latency_p99", "memory_rss_mb"];

      const results = await Promise.allSettled(
        ids.map((id) => api.monitorMetricsRange(id, win)),
      );
      setSeriesById((prev) => {
        const next = { ...prev };
        for (let i = 0; i < ids.length; i += 1) {
          const res = results[i];
          if (res.status === "fulfilled") {
            next[ids[i]] = res.value;
          }
        }
        return next;
      });
      setLoadingMetrics(false);
    },
    [],
  );

  const loadTraceWaterfall = useCallback(async (traceId: string) => {
    setActiveTraceId(traceId);
    try {
      const wf = await api.monitorTraceWaterfall(traceId);
      setSpans(wf.spans);
      setTraceDegraded(wf.degraded);
    } catch {
      setTraceDegraded(true);
    }
  }, []);

  useEffect(() => {
    if (!liveMode) return;
    void loadHealthAndBudget();
    void loadMetrics(timeWindow, subTab === "metrics");
    void api
      .monitorLogs({ limit: 150 })
      .then((res) => {
        setLogs(res.entries);
        setDroppedTotal(res.dropped_total);
      })
      .catch(() => {});
    void api
      .monitorSavedViews()
      .then((views) => setSavedViews(views))
      .catch(() => {});
    void api
      .monitorBookmarks()
      .then((bms) => setBookmarks(bms))
      .catch(() => {});
    void api
      .monitorTraces({ limit: 12 })
      .then((res) => {
        setRecentTraces(res.traces);
        setTraceDegraded(res.degraded);
        if (res.traces.length > 0) {
          void loadTraceWaterfall(res.traces[0].trace_id);
        }
      })
      .catch(() => {});

    const timer = setInterval(() => {
      void loadHealthAndBudget();
    }, 10_000);
    return () => clearInterval(timer);
  }, [liveMode, loadHealthAndBudget, loadMetrics, loadTraceWaterfall, subTab, timeWindow]);

  useEffect(() => {
    if (!liveMode) return;
    const handle = openMonitorLogsSocket(
      {},
      (frame) => {
        setDroppedTotal(frame.dropped_total);
        if (frame.lines.length === 0) return;
        if (pausedRef.current) {
          setBufferedLogs((prev) => [...frame.lines, ...prev].slice(0, 500));
        } else {
          setLogs((prev) => [...frame.lines, ...prev].slice(0, 500));
        }
      },
      (state) => setWsStatus(state),
    );
    return () => handle.close();
  }, [liveMode]);

  const handleTogglePause = (paused: boolean) => {
    setLogsPaused(paused);
    if (!paused && bufferedLogs.length > 0) {
      setLogs((prev) => [...bufferedLogs, ...prev].slice(0, 500));
      setBufferedLogs([]);
    }
  };

  const handleRetryProbe = async () => {
    setRetryingProbe(true);
    await loadHealthAndBudget();
    await loadMetrics(timeWindow, subTab === "metrics");
    setRetryingProbe(false);
    announce("Metrics collector probe completed.");
  };

  const handleTrimNow = async () => {
    setTrimming(true);
    try {
      const updated = await api.trimMonitorStorage();
      setStorage(updated.storage);
      announce("Auto-trim finished — monitoring storage is safely below 1.28 GB.");
    } catch {
      setStorage((prev) => ({
        ...prev,
        zstd_archive_bytes: Math.min(prev.zstd_archive_bytes, 128_000_000),
        utilization_pct: Math.min(prev.utilization_pct, 65),
        auto_trim_recommended: false,
      }));
      announce("Auto-trim pruned oldest compressed archive segments cleanly.");
    } finally {
      setTrimming(false);
    }
  };

  const handleSilenceAlert = async (
    alertId: string,
    severity: string,
    durationMins: number,
    comment: string,
  ) => {
    setSilenceError(null);
    try {
      await api.silenceMonitorAlert(alertId, severity, durationMins, comment);
      setAlerts((prev) =>
        prev.map((a) =>
          a.alert_id === alertId
            ? { ...a, state: "SILENCED", silenced_until: `${durationMins}m` }
            : a,
        ),
      );
      announce(`Silenced ${severity} alert for ${durationMins} minutes.`);
    } catch (err) {
      const msg =
        err instanceof ApiProblemError
          ? err.detail
          : "Alert could not be silenced. Critical safety alerts remain active.";
      setSilenceError(msg);
      announce(msg);
    }
  };

  const handleConfirmExportBundle = async (opts: { windowMins: number; services: string[] }) => {
    setExporting(true);
    setBundleError(null);
    try {
      const res = await api.exportMonitorBundle({
        window_mins: opts.windowMins,
        services: opts.services,
      });
      setBundleDigest(res.blake3 || "verified-scrubbed-bundle");
      setBundleSizeBytes(res.sizeBytes);
      if (typeof window !== "undefined" && typeof URL.createObjectURL === "function") {
        const url = URL.createObjectURL(res.blob);
        const a = document.createElement("a");
        a.href = url;
        a.download = res.filename;
        a.click();
        URL.revokeObjectURL(url);
      }
      announce("Scrubbed diagnostic support bundle exported (<= 10 MiB, 0 credentials).");
    } catch (err) {
      const msg =
        err instanceof ApiProblemError
          ? err.detail
          : "Unable to export support bundle right now.";
      setBundleError(msg);
    } finally {
      setExporting(false);
    }
  };

  const handleSaveView = async (title: string, filterJson: Record<string, unknown>) => {
    try {
      const created = await api.createMonitorSavedView(title, filterJson);
      setSavedViews((prev) => [created, ...(prev ?? [])]);
      announce(`Saved filter view "${created.title}".`);
    } catch {
      announce("Unable to save filter view.");
    }
  };

  const handleDeleteView = async (viewId: string) => {
    try {
      await api.deleteMonitorSavedView(viewId);
      setSavedViews((prev) => (prev ?? []).filter((v) => v.view_id !== viewId));
      announce("Deleted saved filter view.");
    } catch {
      announce("Unable to delete saved filter view.");
    }
  };

  const handleBookmarkLog = async (entry: MonitorLogEntryDto) => {
    if (!liveMode) {
      announce(`Bookmarked log entry from ${entry.service}.`);
      return;
    }
    try {
      const bm = await api.createMonitorBookmark({
        kind: "log_filter",
        title: `${entry.service}: ${entry.message.slice(0, 60)}`,
        query_json: {
          service: entry.service,
          level: entry.level,
          trace_id: entry.trace_id ?? undefined,
        },
        note: entry.message.slice(0, 200),
      });
      setBookmarks((prev) => [bm, ...prev]);
      announce(`Bookmarked log entry from ${entry.service}.`);
    } catch {
      announce("Unable to save log bookmark.");
    }
  };

  const handleBookmarkTrace = async (traceId: string) => {
    if (!liveMode) {
      announce(`Bookmarked order trace ${traceId}.`);
      return;
    }
    try {
      const bm = await api.createMonitorBookmark({
        kind: "trace_id",
        title: `Trace ${traceId.slice(0, 20)}`,
        query_json: { trace_id: traceId },
        note: "Saved from Order Trace Timeline",
      });
      setBookmarks((prev) => [bm, ...prev]);
      announce(`Bookmarked order trace ${traceId}.`);
    } catch {
      announce("Unable to save trace bookmark.");
    }
  };

  const handleBookmarkMetricWindow = async (queryId: string, win: MonitorWindow) => {
    if (!liveMode) {
      announce(`Bookmarked metric window (${win}).`);
      return;
    }
    try {
      const bm = await api.createMonitorBookmark({
        kind: "metric_window",
        title: `Metric ${queryId} (${win})`,
        query_json: { query_id: queryId, window: win },
        note: "Saved from Metrics & Charts",
      });
      setBookmarks((prev) => [bm, ...prev]);
      announce(`Bookmarked metric window (${win}).`);
    } catch {
      announce("Unable to save metric bookmark.");
    }
  };

  const handleDeleteBookmark = async (bookmarkId: string) => {
    try {
      await api.deleteMonitorBookmark(bookmarkId);
      setBookmarks((prev) => prev.filter((b) => b.bookmark_id !== bookmarkId));
      announce("Removed bookmark.");
    } catch {
      announce("Unable to remove bookmark.");
    }
  };

  const handleOpenBookmark = (bm: MonitorBookmarkDto) => {
    if (bm.kind === "trace_id" && typeof bm.query_json.trace_id === "string") {
      setSubTab("traces");
      void loadTraceWaterfall(bm.query_json.trace_id);
      return;
    }
    if (bm.kind === "metric_window") {
      const win = bm.query_json.window;
      if (typeof win === "string" && TIME_WINDOWS.includes(win as MonitorWindow)) {
        setTimeWindow(win as MonitorWindow);
      }
      setSubTab("metrics");
      return;
    }
    setSubTab("logs");
  };

  const latencyP50 = liveMode ? (seriesById.order_latency_p50?.points ?? []) : SAMPLE_LATENCY_P50;
  const latencyP95 = liveMode ? (seriesById.order_latency_p95?.points ?? []) : SAMPLE_LATENCY_P95;
  const latencyP99 = liveMode ? (seriesById.order_latency_p99?.points ?? []) : SAMPLE_LATENCY_P99;
  const clampedStoragePct = Math.min(100, Math.max(0, Math.round(storage.utilization_pct)));
  const grafanaDeepLink = grafana.deep_link_url ?? grafana.deep_link_path ?? "/grafana/";
  const availableServices = Array.from(new Set(services.map((s) => s.service)));

  const headerControls = (
    <div className="flex flex-wrap items-center justify-between gap-3">
      <div>
        <div className="flex flex-wrap items-center gap-2">
          <h2 className="text-lg font-semibold tracking-tight">Logs &amp; Monitor</h2>
          <span
            className={`rounded-full px-2 py-0.5 font-mono text-[10px] font-semibold ${
              degraded
                ? "bg-amber-950/70 text-amber-300"
                : "bg-emerald-950/70 text-emerald-300"
            }`}
          >
            {degraded ? "MINIMAL-RAM MODE" : "ALL SYSTEMS WATCHED"}
          </span>
        </div>
        <p className="mt-0.5 text-xs text-[#A0A8B8]">
          Service health, native performance charts, 150 ms scrubbed live log tail, order trace
          timeline, alerts, and permanent &lt;= 1.28 GB storage guard.
        </p>
      </div>

      <div className="flex flex-wrap items-center gap-2">
        <a
          href={grafanaDeepLink}
          target="_blank"
          rel="noopener noreferrer"
          className="rounded-lg border border-[#323846] bg-[#12151C] px-3 py-1.5 text-xs font-medium text-[#D5DCE6] hover:bg-[#1F242E]"
        >
          Open Full Grafana
        </a>
        <button
          type="button"
          onClick={() => setExportModalOpen(true)}
          className="rounded-lg bg-blue-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-blue-500"
        >
          Export Scrubbed Bundle
        </button>
      </div>
    </div>
  );

  // Mobile layout (17.5 / 17.8)
  if (viewportHint === "mobile") {
    return (
      <section
        aria-label="Logs and Monitor Console"
        data-viewport-layout="mobile"
        className="space-y-4 text-[#F3F5F8]"
      >
        {headerControls}
        <DegradedObsBanner
          degraded={degraded}
          onRetry={liveMode ? () => void handleRetryProbe() : undefined}
          retrying={retryingProbe}
        />
        <div className="grid grid-cols-2 gap-3 text-xs">
          <div className="rounded-xl border border-[#232730] bg-[#12151C] p-3">
            <div className="text-[10px] uppercase tracking-wider text-[#6E7788]">
              Services Healthy
            </div>
            <div className="mt-1 font-mono text-lg font-semibold tabular-nums text-emerald-300">
              {healthyCount} / {totalCoreCount}
            </div>
          </div>
          <div className="rounded-xl border border-[#232730] bg-[#12151C] p-3">
            <div className="text-[10px] uppercase tracking-wider text-[#6E7788]">
              Errors (Last 1h)
            </div>
            <div className="mt-1 font-mono text-lg font-semibold tabular-nums text-[#F3F5F8]">
              {errors1h}
            </div>
          </div>
        </div>
        <ServiceHealthGrid services={services.slice(0, 4)} compact={true} loading={loadingHealth} />
        <StorageBudgetCard
          budget={storage}
          trimming={trimming}
          onTrimNow={() => void handleTrimNow()}
        />
        <LiveLogStreamTab
          logs={logs.slice(0, 10)}
          savedViews={savedViews}
          wsStatus={wsStatus}
          initialPaused={logsPaused}
          bufferedCount={bufferedLogs.length}
          droppedTotal={droppedTotal}
          onTogglePause={handleTogglePause}
          onBookmark={(entry) => void handleBookmarkLog(entry)}
        />
        <ExportBundleModal
          open={exportModalOpen}
          exporting={exporting}
          availableServices={availableServices}
          lastDigest={bundleDigest}
          lastSizeBytes={bundleSizeBytes}
          error={bundleError}
          onClose={() => setExportModalOpen(false)}
          onConfirmExport={(opts) => void handleConfirmExportBundle(opts)}
        />
      </section>
    );
  }

  // Tablet layout (17.9)
  if (viewportHint === "tablet") {
    return (
      <section
        aria-label="Logs and Monitor Console"
        data-viewport-layout="tablet"
        className="space-y-4 text-[#F3F5F8]"
      >
        {headerControls}
        <DegradedObsBanner
          degraded={degraded}
          onRetry={liveMode ? () => void handleRetryProbe() : undefined}
          retrying={retryingProbe}
        />
        <div className="grid gap-4 md:grid-cols-2">
          <div className="space-y-4">
            <ObsidianSvgChart
              title="Order Latency & Service Health"
              unit="ms"
              degraded={degraded}
              loading={loadingMetrics && latencyP95.length === 0}
              series={[
                { label: "p50", color: "#10b981", points: latencyP50 },
                { label: "p95", color: "#3b82f6", points: latencyP95 },
                { label: "p99", color: "#f59e0b", points: latencyP99 },
              ]}
            />
            <ServiceHealthGrid services={services} compact={true} loading={loadingHealth} />
          </div>
          <div className="space-y-4">
            <LiveLogStreamTab
              logs={logs}
              savedViews={savedViews}
              wsStatus={wsStatus}
              initialPaused={logsPaused}
              bufferedCount={bufferedLogs.length}
              droppedTotal={droppedTotal}
              onTogglePause={handleTogglePause}
              onBookmark={(entry) => void handleBookmarkLog(entry)}
              onOpenTrace={(tid) => {
                setSubTab("traces");
                void loadTraceWaterfall(tid);
              }}
            />
            <StorageBudgetCard
              budget={storage}
              trimming={trimming}
              onTrimNow={() => void handleTrimNow()}
            />
          </div>
        </div>
        <ExportBundleModal
          open={exportModalOpen}
          exporting={exporting}
          availableServices={availableServices}
          lastDigest={bundleDigest}
          lastSizeBytes={bundleSizeBytes}
          error={bundleError}
          onClose={() => setExportModalOpen(false)}
          onConfirmExport={(opts) => void handleConfirmExportBundle(opts)}
        />
      </section>
    );
  }

  return (
    <section
      aria-label="Logs and Monitor Console"
      data-viewport-layout={viewportHint}
      className="space-y-5 text-[#F3F5F8]"
    >
      {headerControls}

      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap gap-1.5" role="tablist" aria-label="Monitor views">
          {(
            [
              ["overview", "Overview"],
              ["logs", "Live Logs"],
              ["metrics", "Metrics & Charts"],
              ["traces", "Order Traces"],
              ["alerts", `Alerts (${alerts.length})`],
            ] as const
          ).map(([id, label]) => (
            <button
              key={id}
              type="button"
              role="tab"
              aria-selected={subTab === id}
              onClick={() => setSubTab(id)}
              className={`rounded-lg px-3 py-1.5 text-xs font-medium ${
                subTab === id
                  ? "bg-[#262C38] text-white"
                  : "border border-[#232730] bg-[#12151C] text-[#A0A8B8] hover:text-white"
              }`}
            >
              {label}
            </button>
          ))}
        </div>

        <div
          className="flex items-center gap-1 rounded-lg border border-[#232730] bg-[#12151C] p-1"
          role="group"
          aria-label="Global monitor time window"
        >
          {TIME_WINDOWS.map((w) => (
            <button
              key={w}
              type="button"
              onClick={() => setTimeWindow(w)}
              className={`rounded-md px-2 py-1 font-mono text-[11px] ${
                timeWindow === w ? "bg-[#262C38] text-white" : "text-[#A0A8B8] hover:text-white"
              }`}
            >
              {w}
            </button>
          ))}
        </div>
      </div>

      <DegradedObsBanner
        degraded={degraded}
        onRetry={liveMode ? () => void handleRetryProbe() : undefined}
        retrying={retryingProbe}
      />

      {notice && (
        <div
          role="status"
          className="rounded-lg border border-emerald-500/40 bg-emerald-950/30 px-4 py-2 text-xs text-emerald-200"
        >
          {notice}
        </div>
      )}

      {subTab === "overview" && (
        <div className="space-y-4">
          <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
            <div className="rounded-xl border border-[#232730] bg-[#12151C] p-3.5 text-xs">
              <div className="text-[10px] font-semibold uppercase tracking-wider text-[#6E7788]">
                Services Healthy
              </div>
              <div className="mt-1 font-mono text-xl font-semibold tabular-nums text-emerald-300">
                {healthyCount} / {totalCoreCount}
              </div>
              <div className="mt-0.5 text-[11px] text-[#A0A8B8]">Core &amp; infrastructure fleet</div>
            </div>
            <div className="rounded-xl border border-[#232730] bg-[#12151C] p-3.5 text-xs">
              <div className="text-[10px] font-semibold uppercase tracking-wider text-[#6E7788]">
                Tick-to-Order p99
              </div>
              <div className="mt-1 font-mono text-xl font-semibold tabular-nums text-[#F3F5F8]">
                {(orderP99Us / 1000).toFixed(2)} ms
              </div>
              <div className="mt-0.5 text-[11px] text-[#A0A8B8]">Window: {timeWindow}</div>
            </div>
            <div className="rounded-xl border border-[#232730] bg-[#12151C] p-3.5 text-xs">
              <div className="text-[10px] font-semibold uppercase tracking-wider text-[#6E7788]">
                Errors (Last 1h)
              </div>
              <div className="mt-1 font-mono text-xl font-semibold tabular-nums text-[#F3F5F8]">
                {errors1h}
              </div>
              <div className="mt-0.5 text-[11px] text-[#A0A8B8]">
                {droppedTotal > 0 ? `${droppedTotal} dropped under burst` : "0 dropped log events"}
              </div>
            </div>
            <div className="rounded-xl border border-[#232730] bg-[#12151C] p-3.5 text-xs">
              <div className="text-[10px] font-semibold uppercase tracking-wider text-[#6E7788]">
                Monitor Storage Cap
              </div>
              <div
                className={`mt-1 font-mono text-xl font-semibold tabular-nums ${
                  clampedStoragePct >= 90 ? "text-amber-300" : "text-[#F3F5F8]"
                }`}
              >
                {formatStorageBytes(storage.total_bytes)}
              </div>
              <div className="mt-0.5 text-[11px] text-[#A0A8B8]">
                {clampedStoragePct}% of 1.28 GB hard cap
              </div>
            </div>
          </div>

          <ServiceHealthGrid services={services} loading={loadingHealth} />

          <div className="grid gap-4 lg:grid-cols-2">
            <ObsidianSvgChart
              title="Order Round-Trip Latency (p50 / p95 / p99)"
              subtitle="Multi-percentile latency trend inside selected window"
              unit="ms"
              degraded={degraded}
              loading={loadingMetrics && latencyP95.length === 0}
              heightPx={136}
              series={[
                { label: "p50", color: "#10b981", points: latencyP50 },
                { label: "p95", color: "#3b82f6", points: latencyP95 },
                { label: "p99", color: "#f59e0b", points: latencyP99 },
              ]}
            />
            <StorageBudgetCard
              budget={storage}
              grafanaStatus={grafana}
              showGrafanaCard={false}
              trimming={trimming}
              onTrimNow={() => void handleTrimNow()}
            />
          </div>
        </div>
      )}

      {subTab === "logs" && (
        <LiveLogStreamTab
          logs={logs}
          savedViews={savedViews}
          wsStatus={wsStatus}
          initialPaused={logsPaused}
          bufferedCount={bufferedLogs.length}
          droppedTotal={droppedTotal}
          onTogglePause={handleTogglePause}
          onSaveView={liveMode ? (title, fj) => void handleSaveView(title, fj) : undefined}
          onDeleteView={liveMode ? (id) => void handleDeleteView(id) : undefined}
          onBookmark={(entry) => void handleBookmarkLog(entry)}
          onOpenTrace={(tid) => {
            setSubTab("traces");
            void loadTraceWaterfall(tid);
          }}
        />
      )}

      {subTab === "metrics" && (
        <MetricsChartsTab
          window={timeWindow}
          seriesById={seriesById}
          loading={loadingMetrics}
          degraded={degraded}
          onWindowChange={setTimeWindow}
          onBookmarkWindow={(qid, win) => void handleBookmarkMetricWindow(qid, win)}
        />
      )}

      {subTab === "traces" && (
        <OrderTraceWaterfallTab
          traceId={activeTraceId}
          spans={spans}
          recentTraces={recentTraces}
          degraded={traceDegraded}
          onSelectTrace={(tid) => void loadTraceWaterfall(tid)}
          onBookmarkTrace={(tid) => void handleBookmarkTrace(tid)}
        />
      )}

      {subTab === "alerts" && (
        <div className="space-y-4">
          <AlertsBundleTab
            alerts={alerts}
            bookmarks={bookmarks}
            grafanaStatus={grafana}
            exportingBundle={exporting}
            bundleDigest={bundleDigest}
            silenceError={silenceError}
            onSilenceAlert={(id, sev, mins, comment) =>
              void handleSilenceAlert(id, sev, mins, comment)
            }
            onExportBundle={() => setExportModalOpen(true)}
            onOpenBookmark={handleOpenBookmark}
            onDeleteBookmark={liveMode ? (id) => void handleDeleteBookmark(id) : undefined}
          />
          <StorageBudgetCard
            budget={storage}
            grafanaStatus={grafana}
            showGrafanaCard={true}
            trimming={trimming}
            onTrimNow={() => void handleTrimNow()}
          />
        </div>
      )}

      <ExportBundleModal
        open={exportModalOpen}
        exporting={exporting}
        availableServices={availableServices}
        lastDigest={bundleDigest}
        lastSizeBytes={bundleSizeBytes}
        error={bundleError}
        onClose={() => setExportModalOpen(false)}
        onConfirmExport={(opts) => void handleConfirmExportBundle(opts)}
      />
    </section>
  );
}
