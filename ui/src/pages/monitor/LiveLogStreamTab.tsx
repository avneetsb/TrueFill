import { useState } from "react";
import type { MonitorLogEntryDto, MonitorSavedViewDto, MonitorWsStatus } from "@/lib/api";

export interface LiveLogStreamTabProps {
  logs: MonitorLogEntryDto[];
  savedViews?: MonitorSavedViewDto[];
  wsStatus?: MonitorWsStatus;
  initialPaused?: boolean;
  bufferedCount?: number;
  droppedTotal?: number;
  onTogglePause?: (paused: boolean) => void;
  onFilterChange?: (filters: { service: string; level: string; q: string }) => void;
  onSaveView?: (title: string, filterJson: Record<string, unknown>) => void;
  onDeleteView?: (viewId: string) => void;
  onBookmark?: (entry: MonitorLogEntryDto) => void;
  onOpenTrace?: (traceId: string) => void;
}

const DEFAULT_SAVED_VIEWS: MonitorSavedViewDto[] = [
  {
    view_id: "default-errors-warnings",
    title: "Errors & Warnings",
    filter_json: { level: "WARN" },
    created_at: "2026-12-31T00:00:00Z",
  },
  {
    view_id: "default-order-exec",
    title: "Order Execution Only",
    filter_json: { service: "tf-trading-engine" },
    created_at: "2026-12-31T00:00:00Z",
  },
  {
    view_id: "default-auth-events",
    title: "Daily Auth Events",
    filter_json: { service: "api-gateway" },
    created_at: "2026-12-31T00:00:00Z",
  },
];

const SERVICES = [
  "ALL",
  "api-gateway",
  "event-worker",
  "ml-service",
  "tf-trading-engine",
  "tf-market-ingestor",
  "tf-oms",
  "tf-watchdog",
];

const LEVELS = ["ALL", "INFO", "WARN", "ERROR"];

export function LiveLogStreamTab({
  logs,
  savedViews = DEFAULT_SAVED_VIEWS,
  wsStatus = "open",
  initialPaused = false,
  bufferedCount = 0,
  droppedTotal = 0,
  onTogglePause,
  onFilterChange,
  onSaveView,
  onDeleteView,
  onBookmark,
  onOpenTrace,
}: LiveLogStreamTabProps) {
  const [paused, setPaused] = useState(initialPaused);
  const [serviceFilter, setServiceFilter] = useState("ALL");
  const [levelFilter, setLevelFilter] = useState("ALL");
  const [searchQuery, setSearchQuery] = useState("");
  const [selectedIdx, setSelectedIdx] = useState<number | null>(logs.length > 0 ? 0 : null);
  const [savingView, setSavingView] = useState(false);
  const [newViewTitle, setNewViewTitle] = useState("");

  const applyFilter = (nextService: string, nextLevel: string, nextQ: string) => {
    setServiceFilter(nextService);
    setLevelFilter(nextLevel);
    setSearchQuery(nextQ);
    onFilterChange?.({ service: nextService, level: nextLevel, q: nextQ });
  };

  const handlePauseToggle = () => {
    const next = !paused;
    setPaused(next);
    onTogglePause?.(next);
  };

  const filtered = logs.filter((entry) => {
    if (serviceFilter !== "ALL" && entry.service !== serviceFilter) return false;
    if (levelFilter !== "ALL" && entry.level.toUpperCase() !== levelFilter) return false;
    if (searchQuery.trim()) {
      const needle = searchQuery.trim().toLowerCase();
      const hitMsg = entry.message.toLowerCase().includes(needle);
      const hitSvc = entry.service.toLowerCase().includes(needle);
      const hitTrace = (entry.trace_id ?? "").toLowerCase().includes(needle);
      if (!hitMsg && !hitSvc && !hitTrace) return false;
    }
    return true;
  });

  const selected = selectedIdx !== null ? (filtered[selectedIdx] ?? filtered[0] ?? null) : null;

  const handleDownloadLogs = () => {
    if (typeof window === "undefined" || typeof Blob === "undefined") return;
    const blob = new Blob([JSON.stringify(filtered, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "truefill-scrubbed-logs.json";
    a.click();
    URL.revokeObjectURL(url);
  };

  const handleApplySavedView = (view: MonitorSavedViewDto) => {
    const f = view.filter_json ?? {};
    const svc = typeof f.service === "string" && f.service ? f.service : "ALL";
    const lvl = typeof f.level === "string" && f.level ? f.level.toUpperCase() : "ALL";
    const q = typeof f.q === "string" ? f.q : "";
    applyFilter(svc, lvl, q);
  };

  const handleCreateView = () => {
    const title = newViewTitle.trim();
    if (!title || !onSaveView) return;
    const filterJson: Record<string, unknown> = {};
    if (serviceFilter !== "ALL") filterJson.service = serviceFilter;
    if (levelFilter !== "ALL") filterJson.level = levelFilter;
    if (searchQuery.trim()) filterJson.q = searchQuery.trim();
    onSaveView(title, filterJson);
    setNewViewTitle("");
    setSavingView(false);
  };

  return (
    <div className="space-y-3 rounded-xl border border-[#232730] bg-[#12151C] p-4 text-xs">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={handlePauseToggle}
            className={`rounded-lg px-3 py-1.5 font-semibold ${
              paused
                ? "bg-amber-600 text-white"
                : "border border-emerald-500/40 bg-emerald-950/40 text-emerald-200"
            }`}
          >
            {paused
              ? `Paused (${bufferedCount} buffered) — Resume`
              : "Live Stream (150ms batches)"}
          </button>

          <span className="rounded-full border border-emerald-500/30 bg-emerald-950/30 px-2.5 py-1 text-[10px] font-semibold uppercase tracking-wide text-emerald-200">
            {paused
              ? "Buffer Held"
              : wsStatus === "locked"
                ? "Session Locked"
                : "Streaming Live · Secrets Scrubbed"}
          </span>

          {droppedTotal > 0 && (
            <span className="rounded-full border border-amber-500/30 bg-amber-950/40 px-2 py-0.5 font-mono text-[10px] text-amber-200">
              {droppedTotal} shed under burst
            </span>
          )}
        </div>

        <div className="flex flex-wrap items-center gap-2">
          {onSaveView && (
            <button
              type="button"
              onClick={() => setSavingView((v) => !v)}
              className="rounded-lg border border-[#323846] bg-[#0E1014] px-2.5 py-1.5 text-[11px] font-medium text-[#D5DCE6] hover:text-white"
            >
              Save Current View
            </button>
          )}
          <button
            type="button"
            onClick={handleDownloadLogs}
            className="rounded-lg border border-[#323846] bg-[#0E1014] px-2.5 py-1.5 text-[11px] font-medium text-[#D5DCE6] hover:text-white"
          >
            Download Scrubbed Logs
          </button>
        </div>
      </div>

      {savingView && onSaveView && (
        <div className="flex flex-wrap items-center gap-2 rounded-lg border border-blue-500/40 bg-[#0A0B0D] p-2.5">
          <input
            value={newViewTitle}
            onChange={(e) => setNewViewTitle(e.target.value)}
            placeholder="Name this filter view (e.g. Execution Errors)..."
            className="min-w-52 flex-1 rounded border border-[#323846] bg-[#12151C] px-2.5 py-1.5 text-xs"
          />
          <button
            type="button"
            onClick={handleCreateView}
            className="rounded-lg bg-blue-600 px-3 py-1.5 font-semibold text-white"
          >
            Save View
          </button>
          <button
            type="button"
            onClick={() => setSavingView(false)}
            className="rounded-lg border border-[#323846] px-2.5 py-1.5 text-[#A0A8B8]"
          >
            Cancel
          </button>
        </div>
      )}

      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-2">
          <div
            className="flex items-center gap-1 rounded-lg border border-[#232730] bg-[#0A0B0D] p-0.5"
            role="group"
            aria-label="Log severity pills"
          >
            {LEVELS.map((lvl) => (
              <button
                key={lvl}
                type="button"
                onClick={() => applyFilter(serviceFilter, lvl, searchQuery)}
                className={`rounded-md px-2.5 py-1 font-mono text-[11px] font-medium ${
                  levelFilter === lvl
                    ? "bg-[#262C38] text-white"
                    : "text-[#A0A8B8] hover:text-white"
                }`}
              >
                {lvl === "ALL" ? "All" : lvl}
              </button>
            ))}
          </div>

          <label htmlFor="log-service-filter" className="sr-only">
            Filter by service
          </label>
          <select
            id="log-service-filter"
            aria-label="Filter logs by service"
            value={serviceFilter}
            onChange={(e) => applyFilter(e.target.value, levelFilter, searchQuery)}
            className="rounded-lg border border-[#323846] bg-[#0A0B0D] px-2.5 py-1.5"
          >
            {SERVICES.map((svc) => (
              <option key={svc} value={svc}>
                {svc === "ALL" ? "All Services" : svc}
              </option>
            ))}
          </select>

          <label htmlFor="log-search-input" className="sr-only">
            Search live logs
          </label>
          <input
            id="log-search-input"
            value={searchQuery}
            onChange={(e) => applyFilter(serviceFilter, levelFilter, e.target.value)}
            placeholder="Search scrubbed logs or trace ID..."
            className="min-w-48 rounded-lg border border-[#323846] bg-[#0A0B0D] px-2.5 py-1.5 font-mono"
          />
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          {savedViews.map((view) => (
            <span
              key={view.view_id}
              className="inline-flex items-center gap-1 rounded-full border border-[#323846] bg-[#0E1014] px-2.5 py-1 text-[11px] text-[#A0A8B8]"
            >
              <button
                type="button"
                onClick={() => handleApplySavedView(view)}
                className="hover:text-white"
              >
                {view.title}
              </button>
              {onDeleteView && !view.view_id.startsWith("default-") && (
                <button
                  type="button"
                  aria-label={`Delete view ${view.title}`}
                  onClick={() => onDeleteView(view.view_id)}
                  className="ml-0.5 text-[#6E7788] hover:text-rose-300"
                >
                  &times;
                </button>
              )}
            </span>
          ))}
        </div>
      </div>

      <div className="grid gap-3 lg:grid-cols-5">
        <div className="max-h-96 overflow-y-auto rounded-lg border border-[#232730] bg-[#0A0B0D] p-2 font-mono lg:col-span-3">
          {filtered.slice(0, 200).map((row, idx) => (
            <button
              key={`${row.ts}-${row.seq ?? idx}`}
              type="button"
              onClick={() => setSelectedIdx(idx)}
              className={`flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-[11px] hover:bg-[#181B22] ${
                selected === row ? "bg-[#1F242E]" : ""
              }`}
            >
              <span className="shrink-0 text-[#6E7788]">{row.ts.slice(11, 19)}</span>
              <span
                className={`shrink-0 font-semibold ${
                  row.level.toUpperCase() === "ERROR"
                    ? "text-rose-400"
                    : row.level.toUpperCase() === "WARN"
                      ? "text-amber-300"
                      : "text-emerald-300"
                }`}
              >
                {row.level}
              </span>
              <span className="shrink-0 text-blue-300">{row.service}</span>
              <span className="truncate text-[#D5DCE6]">{row.message}</span>
            </button>
          ))}
          {filtered.length === 0 && (
            <div className="p-8 text-center">
              <div className="font-sans text-sm font-medium text-[#D5DCE6]">
                No matching scrubbed log entries
              </div>
              <p className="mt-1 font-sans text-xs text-[#6E7788]">
                Relax your service, severity, or search filter to inspect recent system activity.
              </p>
            </div>
          )}
        </div>

        <div className="flex flex-col rounded-lg border border-[#232730] bg-[#0E1014] p-3 lg:col-span-2">
          <div className="mb-2 flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <span className="font-semibold text-[#F3F5F8]">Log Detail Inspector</span>
              <span className="rounded bg-emerald-950/60 px-1.5 py-0.5 font-mono text-[10px] text-emerald-300">
                0 SECRETS
              </span>
            </div>
            {selected && onBookmark && (
              <button
                type="button"
                onClick={() => onBookmark(selected)}
                className="rounded border border-blue-500/40 px-2 py-0.5 text-[11px] text-blue-200 hover:bg-blue-900/30"
              >
                Bookmark
              </button>
            )}
          </div>
          {selected ? (
            <>
              <pre className="max-h-72 flex-1 overflow-auto rounded bg-[#0A0B0D] p-2.5 font-mono text-[11px] text-[#D5DCE6]">
                {JSON.stringify(selected, null, 2)}
              </pre>
              {selected.trace_id && onOpenTrace && (
                <button
                  type="button"
                  onClick={() => onOpenTrace(selected.trace_id!)}
                  className="mt-2.5 w-full rounded-lg border border-blue-500/40 bg-blue-950/35 px-3 py-1.5 text-center font-semibold text-blue-200 hover:bg-blue-900/40"
                >
                  Open Matching Order Trace ({selected.trace_id.slice(0, 16)})
                </button>
              )}
            </>
          ) : (
            <p className="text-[#A0A8B8]">Select a log row to inspect structured fields.</p>
          )}
        </div>
      </div>
    </div>
  );
}
