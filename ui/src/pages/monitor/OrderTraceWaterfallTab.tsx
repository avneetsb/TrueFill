import type { MonitorTraceSpanRowDto } from "@/lib/api";

export interface OrderTraceWaterfallTabProps {
  traceId: string;
  spans: MonitorTraceSpanRowDto[];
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

export function OrderTraceWaterfallTab({ traceId, spans }: OrderTraceWaterfallTabProps) {
  return (
    <div
      className="space-y-3 rounded-xl border border-[#232730] bg-[#12151C] p-4 text-xs"
      data-testid="order-trace-waterfall"
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 className="text-sm font-semibold text-[#F3F5F8]">Order Trace Timeline</h3>
          <p className="text-[#A0A8B8]">
            End-to-end latency breakdown from market tick to risk guard and fill confirmation.
          </p>
        </div>
        <span className="rounded-md border border-[#323846] bg-[#0E1014] px-2.5 py-1 font-mono text-[11px] text-[#D5DCE6]">
          Trace {traceId}
        </span>
      </div>

      <div className="space-y-2 overflow-hidden">
        {spans.map((span) => {
          const { offset, width } = clampWaterfallBar(span.offset_pct, span.width_pct);
          return (
            <div
              key={span.span_id}
              className="grid grid-cols-12 items-center gap-2 rounded-lg border border-[#232730] bg-[#0E1014] px-3 py-2"
            >
              <div className="col-span-4 truncate">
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
            </div>
          );
        })}
      </div>
    </div>
  );
}
