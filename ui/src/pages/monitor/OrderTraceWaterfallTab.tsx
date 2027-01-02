import { useState } from "react";
import type { MonitorTraceSpanRowDto, MonitorTraceSummaryDto } from "@/lib/api";

export interface OrderTraceWaterfallTabProps {
  traceId: string;
  spans: MonitorTraceSpanRowDto[];
  recentTraces?: MonitorTraceSummaryDto[];
  degraded?: boolean;
  onSelectTrace?: (traceId: string) => void;
  onBookmarkTrace?: (traceId: string) => void;
}

/** Clamp waterfall bar bounds strictly inside [0, 100] with offset + width <= 100. */
export function clampWaterfallBar(offsetPct: number, widthPct: number): {
  offset: number;
  width: number;
} {
  const offset = Math.min(99.5, Math.max(0, Number.isFinite(offsetPct) ? offsetPct : 0));
  const rawWidth = Number.isFinite(widthPct) ? widthPct : 1;
  const width = Math.min(100 - offset, Math.max(0.5, rawWidth));
  return { offset, width };
}

export function OrderTraceWaterfallTab({
  traceId,
  spans,
  recentTraces = [],
  degraded = false,
  onSelectTrace,
  onBookmarkTrace,
}: OrderTraceWaterfallTabProps) {
  const [searchInput, setSearchInput] = useState(traceId);
  const [selectedSpanId, setSelectedSpanId] = useState<string | null>(
    spans.length > 0 ? spans[0].span_id : null,
  );

  const activeSpan = spans.find((s) => s.span_id === selectedSpanId) ?? spans[0] ?? null;

  const handleSearchSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const cleaned = searchInput.trim();
    if (cleaned && onSelectTrace) {
      onSelectTrace(cleaned);
    }
  };

  return (
    <div
      className="space-y-3 rounded-xl border border-[#232730] bg-[#12151C] p-4 text-xs"
      data-testid="order-trace-waterfall"
    >
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h3 className="text-sm font-semibold text-[#F3F5F8]">Order Trace Timeline</h3>
          <p className="text-[#A0A8B8]">
            End-to-end latency breakdown from market tick to risk guard and fill confirmation.
          </p>
        </div>

        <form onSubmit={handleSearchSubmit} className="flex flex-wrap items-center gap-2">
          <label htmlFor="trace-search-input" className="sr-only">
            Search another trace ID
          </label>
          <input
            id="trace-search-input"
            value={searchInput}
            onChange={(e) => setSearchInput(e.target.value)}
            placeholder="Enter trace ID..."
            className="w-48 rounded-lg border border-[#323846] bg-[#0A0B0D] px-2.5 py-1.5 font-mono text-[11px]"
          />
          <button
            type="submit"
            className="rounded-lg border border-[#323846] bg-[#1F242E] px-3 py-1.5 font-medium text-[#F3F5F8] hover:bg-[#262C38]"
          >
            Search Another Trace
          </button>
          {onBookmarkTrace && traceId && (
            <button
              type="button"
              onClick={() => onBookmarkTrace(traceId)}
              className="rounded-lg border border-blue-500/40 bg-blue-950/35 px-3 py-1.5 font-medium text-blue-200 hover:bg-blue-900/45"
            >
              Bookmark Trace
            </button>
          )}
        </form>
      </div>

      {recentTraces.length > 0 && onSelectTrace && (
        <div className="flex flex-wrap items-center gap-1.5">
          <span className="text-[11px] text-[#6E7788]">Recent Traces:</span>
          {recentTraces.slice(0, 6).map((tr) => (
            <button
              key={tr.trace_id}
              type="button"
              onClick={() => {
                setSearchInput(tr.trace_id);
                onSelectTrace(tr.trace_id);
              }}
              className={`rounded-full border px-2.5 py-0.5 font-mono text-[10px] ${
                tr.trace_id === traceId
                  ? "border-blue-500/50 bg-blue-950/40 text-blue-200"
                  : "border-[#323846] bg-[#0E1014] text-[#A0A8B8] hover:text-white"
              }`}
            >
              {tr.root_service} · {(tr.duration_us / 1000).toFixed(2)} ms
            </button>
          ))}
        </div>
      )}

      <div className="flex items-center justify-between text-[11px] text-[#A0A8B8]">
        <span className="rounded-md border border-[#323846] bg-[#0E1014] px-2.5 py-1 font-mono text-[#D5DCE6]">
          Trace {traceId}
        </span>
        {degraded && (
          <span className="rounded bg-amber-950/60 px-2 py-0.5 text-[10px] text-amber-300">
            Trace store paused — showing cached or empty view
          </span>
        )}
      </div>

      {spans.length === 0 ? (
        <div className="rounded-lg border border-dashed border-[#323846] bg-[#0E1014] p-8 text-center">
          <div className="text-sm font-medium text-[#D5DCE6]">No trace spans recorded</div>
          <p className="mt-1 text-[#6E7788]">
            Start the optional monitoring suite or select another trace identifier to inspect span
            timing.
          </p>
        </div>
      ) : (
        <div className="grid gap-3 lg:grid-cols-3">
          <div className="space-y-2 overflow-hidden lg:col-span-2">
            {spans.map((span, idx) => {
              const { offset, width } = clampWaterfallBar(span.offset_pct, span.width_pct);
              const depth = Math.min(4, Math.max(0, span.depth ?? 0));
              const isSelected = activeSpan?.span_id === span.span_id;
              return (
                <button
                  key={span.span_id}
                  type="button"
                  onClick={() => setSelectedSpanId(span.span_id)}
                  className={`grid w-full grid-cols-12 items-center gap-2 rounded-lg border px-3 py-2 text-left transition-colors ${
                    isSelected
                      ? "border-blue-500/50 bg-[#181D27]"
                      : "border-[#232730] bg-[#0E1014] hover:border-[#323846]"
                  }`}
                >
                  <div
                    className="col-span-4 truncate"
                    style={{ paddingLeft: `${depth * 10}px` }}
                  >
                    <span className="mr-1.5 font-mono text-[10px] text-[#6E7788]">{idx + 1}.</span>
                    <span className="font-semibold text-blue-300">{span.service}</span>{" "}
                    <span className="text-[#D5DCE6]">{span.operation}</span>
                  </div>
                  <div className="col-span-6 flex h-3 w-full overflow-hidden rounded bg-[#0A0B0D]">
                    <div style={{ width: `${offset}%` }} className="shrink-0" />
                    <div
                      data-testid={`span-bar-${span.span_id}`}
                      data-offset={offset.toFixed(1)}
                      data-width={width.toFixed(1)}
                      style={{ width: `${width}%` }}
                      className={`h-full rounded ${
                        span.status === "ERROR" ? "bg-rose-500" : "bg-blue-500"
                      }`}
                    />
                  </div>
                  <div className="col-span-2 text-right font-mono tabular-nums text-[#A0A8B8]">
                    {(span.duration_us / 1000).toFixed(2)} ms
                  </div>
                </button>
              );
            })}
          </div>

          <div className="rounded-lg border border-[#232730] bg-[#0E1014] p-3">
            <div className="mb-2 flex items-center justify-between">
              <span className="font-semibold text-[#F3F5F8]">Selected Span Details</span>
              <span className="rounded bg-emerald-950/60 px-1.5 py-0.5 font-mono text-[10px] text-emerald-300">
                SCRUBBED
              </span>
            </div>
            {activeSpan ? (
              <div className="space-y-2 text-[11px]">
                <div className="font-mono text-blue-300">
                  {activeSpan.service} · {activeSpan.operation}
                </div>
                <div className="text-[#A0A8B8]">
                  Duration: {(activeSpan.duration_us / 1000).toFixed(2)} ms · Status:{" "}
                  {activeSpan.status}
                </div>
                <pre className="max-h-48 overflow-auto rounded bg-[#0A0B0D] p-2 font-mono text-[#D5DCE6]">
                  {JSON.stringify(activeSpan.attributes ?? {}, null, 2)}
                </pre>
              </div>
            ) : (
              <p className="text-[#A0A8B8]">Click a span row to inspect its scrubbed attributes.</p>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
