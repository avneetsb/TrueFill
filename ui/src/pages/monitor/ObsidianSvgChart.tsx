import type { MonitorMetricPointDto } from "@/lib/api";

export interface ObsidianSvgSeries {
  label: string;
  color: string;
  points: MonitorMetricPointDto[];
}

export interface ObsidianSvgChartProps {
  title: string;
  subtitle?: string;
  unit: string;
  points?: MonitorMetricPointDto[];
  series?: ObsidianSvgSeries[];
  strokeColor?: string;
  degraded?: boolean;
  loading?: boolean;
  heightPx?: number;
}

export function ObsidianSvgChart({
  title,
  subtitle,
  unit,
  points = [],
  series,
  strokeColor = "#3b82f6",
  degraded = false,
  loading = false,
  heightPx = 112,
}: ObsidianSvgChartProps) {
  const effectiveSeries: ObsidianSvgSeries[] =
    series && series.length > 0
      ? series.map((s) => ({ ...s, points: s.points.slice(-180) }))
      : [{ label: title, color: strokeColor, points: points.slice(-180) }];

  const allValues = effectiveSeries.flatMap((s) => s.points.map((p) => p.value));
  const hasData = allValues.length > 0;
  const width = 420;
  const height = 104;
  const padX = 8;
  const padY = 10;

  const minVal = hasData ? Math.min(...allValues) : 0;
  const maxVal = hasData ? Math.max(...allValues) : 1;
  const span = Math.max(maxVal - minVal, 1e-6);

  const primarySeries = effectiveSeries[effectiveSeries.length - 1];
  const latest =
    primarySeries && primarySeries.points.length > 0
      ? primarySeries.points[primarySeries.points.length - 1].value
      : 0;

  const toCoords = (pts: MonitorMetricPointDto[]) =>
    pts.map((p, idx) => {
      const x =
        pts.length <= 1 ? width / 2 : padX + (idx / (pts.length - 1)) * (width - padX * 2);
      const y = height - padY - ((p.value - minVal) / span) * (height - padY * 2);
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    });

  return (
    <div className="rounded-xl border border-[#232730] bg-[#12151C] p-4">
      <div className="mb-2.5 flex flex-wrap items-start justify-between gap-2 text-xs">
        <div>
          <div className="font-medium text-[#F3F5F8]">{title}</div>
          {subtitle && <div className="mt-0.5 text-[11px] text-[#6E7788]">{subtitle}</div>}
        </div>
        <div className="flex items-center gap-2">
          {degraded && (
            <span className="rounded border border-amber-500/30 bg-amber-950/60 px-1.5 py-0.5 text-[10px] font-medium text-amber-300">
              Cached
            </span>
          )}
          <span className="font-mono font-semibold tabular-nums text-[#F3F5F8]">
            {hasData ? `${latest.toFixed(1)} ${unit}` : `— ${unit}`}
          </span>
        </div>
      </div>

      {loading ? (
        <div
          style={{ height: `${heightPx}px` }}
          className="w-full animate-pulse rounded-lg border border-[#1C2029] bg-[#0B0D11]"
          data-testid="chart-skeleton"
        />
      ) : (
        <svg
          role="img"
          aria-label={`${title} trend chart`}
          viewBox={`0 0 ${width} ${height}`}
          style={{ height: `${heightPx}px` }}
          className="w-full overflow-visible rounded-lg bg-[#0B0D11]"
        >
          {[0.25, 0.5, 0.75].map((ratio) => (
            <line
              key={ratio}
              x1="0"
              y1={(height * ratio).toFixed(1)}
              x2={width}
              y2={(height * ratio).toFixed(1)}
              stroke="#1C2029"
              strokeWidth="1"
              strokeDasharray="3 4"
            />
          ))}
          {effectiveSeries.map((s) => {
            if (s.points.length === 0) return null;
            const coords = toCoords(s.points);
            const polyline = coords.join(" ");
            const area =
              effectiveSeries.length === 1 && coords.length >= 2
                ? `${padX},${height - 4} ${polyline} ${width - padX},${height - 4}`
                : "";
            return (
              <g key={s.label}>
                {area && <polygon points={area} fill={s.color} fillOpacity="0.14" />}
                <polyline
                  fill="none"
                  stroke={s.color}
                  strokeWidth="2"
                  strokeLinejoin="round"
                  strokeLinecap="round"
                  points={polyline}
                />
              </g>
            );
          })}
          {!hasData && (
            <text
              x={width / 2}
              y={height / 2 + 4}
              textAnchor="middle"
              fill="#6E7788"
              fontSize="11"
            >
              No samples yet for selected window
            </text>
          )}
        </svg>
      )}

      {effectiveSeries.length > 1 && (
        <div className="mt-2.5 flex flex-wrap items-center justify-between gap-2 text-[11px] text-[#A0A8B8]">
          <div className="flex flex-wrap items-center gap-3">
            {effectiveSeries.map((s) => {
              const sLast = s.points.length > 0 ? s.points[s.points.length - 1].value : null;
              return (
                <span key={s.label} className="inline-flex items-center gap-1.5 font-mono">
                  <span
                    className="h-2 w-2 rounded-full"
                    style={{ backgroundColor: s.color }}
                  />
                  <span className="text-[#A0A8B8]">{s.label}</span>
                  <span className="tabular-nums text-[#F3F5F8]">
                    {sLast !== null ? `${sLast.toFixed(1)} ${unit}` : "—"}
                  </span>
                </span>
              );
            })}
          </div>
          <span className="font-mono text-[10px] text-[#6E7788]">
            range {minVal.toFixed(1)}–{maxVal.toFixed(1)} {unit}
          </span>
        </div>
      )}
    </div>
  );
}
