import { useState } from "react";
import type { MonitorLogEntryDto } from "@/lib/api";

export interface LiveLogStreamTabProps {
  logs: MonitorLogEntryDto[];
  initialPaused?: boolean;
  bufferedCount?: number;
  savedViews?: string[];
  onBookmark?: (entry: MonitorLogEntryDto) => void;
}

export function LiveLogStreamTab({
  logs,
  initialPaused = false,
  bufferedCount = 0,
  savedViews = ["Errors & Warnings", "Order Execution Only", "Daily Auth Events"],
  onBookmark,
}: LiveLogStreamTabProps) {
  const [paused, setPaused] = useState(initialPaused);
  const [serviceFilter, setServiceFilter] = useState("ALL");
  const [levelFilter, setLevelFilter] = useState("ALL");
  const [searchQuery, setSearchQuery] = useState("");
  const [selectedIdx, setSelectedIdx] = useState<number | null>(logs.length > 0 ? 0 : null);

  const filtered = logs.filter((entry) => {
    if (serviceFilter !== "ALL" && entry.service !== serviceFilter) return false;
    if (levelFilter !== "ALL" && entry.level.toUpperCase() !== levelFilter) return false;
    if (
      searchQuery.trim() &&
      !entry.message.toLowerCase().includes(searchQuery.trim().toLowerCase())
    ) {
      return false;
    }
    return true;
  });

  const selected = selectedIdx !== null ? filtered[selectedIdx] ?? null : null;

  return (
    <div className="space-y-3 rounded-xl border border-[#232730] bg-[#12151C] p-4 text-xs">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => setPaused((p) => !p)}
            className={`rounded-lg px-3 py-1.5 font-semibold ${
              paused
                ? "bg-amber-600 text-white"
                : "border border-emerald-500/40 bg-emerald-950/40 text-emerald-200"
            }`}
          >
            {paused ? `Paused (${bufferedCount} buffered) — Resume` : "Live Stream (150ms batches)"}
          </button>

          <label htmlFor="log-service-filter" className="sr-only">
            Filter by service
          </label>
          <select
            id="log-service-filter"
            aria-label="Filter logs by service"
            value={serviceFilter}
            onChange={(e) => setServiceFilter(e.target.value)}
            className="rounded-lg border border-[#323846] bg-[#0A0B0D] px-2.5 py-1.5"
          >
            <option value="ALL">All Services</option>
            <option value="api-gateway">api-gateway</option>
            <option value="tf-trading-engine">tf-trading-engine</option>
            <option value="tf-market-ingestor">tf-market-ingestor</option>
            <option value="event-worker">event-worker</option>
          </select>

          <label htmlFor="log-level-filter" className="sr-only">
            Filter by log level
          </label>
          <select
            id="log-level-filter"
            aria-label="Filter logs by severity level"
            value={levelFilter}
            onChange={(e) => setLevelFilter(e.target.value)}
            className="rounded-lg border border-[#323846] bg-[#0A0B0D] px-2.5 py-1.5"
          >
            <option value="ALL">All Levels</option>
            <option value="ERROR">ERROR</option>
            <option value="WARN">WARN</option>
            <option value="INFO">INFO</option>
          </select>

          <label htmlFor="log-search-input" className="sr-only">
            Search live logs
          </label>
          <input
            id="log-search-input"
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            placeholder="Search scrubbed logs..."
            className="rounded-lg border border-[#323846] bg-[#0A0B0D] px-2.5 py-1.5 font-mono"
          />
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          {savedViews.map((viewName) => (
            <button
              key={viewName}
              type="button"
              onClick={() => {
                if (viewName.includes("Errors")) setLevelFilter("ERROR");
                else setLevelFilter("ALL");
              }}
              className="rounded-full border border-[#323846] bg-[#0E1014] px-2.5 py-1 text-[11px] text-[#A0A8B8] hover:text-white"
            >
              {viewName}
            </button>
          ))}
        </div>
      </div>

      <div className="grid gap-3 lg:grid-cols-3">
        <div className="max-h-72 overflow-y-auto rounded-lg border border-[#232730] bg-[#0A0B0D] p-2 font-mono lg:col-span-2">
          {filtered.slice(0, 200).map((row, idx) => (
            <button
              key={`${row.ts}-${idx}`}
              type="button"
              onClick={() => setSelectedIdx(idx)}
              className={`flex w-full items-center gap-2 rounded px-2 py-1 text-left text-[11px] hover:bg-[#181B22] ${
                selectedIdx === idx ? "bg-[#1F242E]" : ""
              }`}
            >
              <span className="shrink-0 text-[#6E7788]">{row.ts.slice(11, 19)}</span>
              <span
                className={`shrink-0 font-semibold ${
                  row.level === "ERROR"
                    ? "text-rose-400"
                    : row.level === "WARN"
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
            <p className="p-4 text-center text-[#A0A8B8]">No scrubbed log entries match filter.</p>
          )}
        </div>

        <div className="rounded-lg border border-[#232730] bg-[#0E1014] p-3">
          <div className="mb-2 flex items-center justify-between">
            <span className="font-semibold text-[#F3F5F8]">Log Detail Inspector</span>
            {selected && onBookmark && (
              <button
                type="button"
                onClick={() => onBookmark(selected)}
                className="rounded border border-blue-500/40 px-2 py-0.5 text-[11px] text-blue-200"
              >
                Bookmark
              </button>
            )}
          </div>
          {selected ? (
            <pre className="max-h-56 overflow-auto rounded bg-[#0A0B0D] p-2 font-mono text-[11px] text-[#D5DCE6]">
              {JSON.stringify(selected, null, 2)}
            </pre>
          ) : (
            <p className="text-[#A0A8B8]">Select a log row to inspect structured fields.</p>
          )}
        </div>
      </div>
    </div>
  );
}
