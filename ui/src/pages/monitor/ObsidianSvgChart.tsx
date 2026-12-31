import type { MonitorMetricPointDto } from "@/lib/api";

export interface ObsidianSvgChartProps {
  title: string;
  unit: string;
  points: MonitorMetricPointDto[];
  strokeColor?: string;
  degraded?: boolean;
}

export function ObsidianSvgChart({
  title,
  unit,
  points,
  strokeColor = "#3b82f6",
  degraded = false,
}: ObsidianSvgChartProps) {
  const safePoints = points.slice(-180);
  const width = 320;
  const height = 84;
  const values = safePoints.map((p) => p.value);
  const minVal = values.length > 0 ? Math.min(...values) : 0;
  const maxVal = values.length > 0 ? Math.max(...values) : 1;
  const span = Math.max(maxVal - minVal, 1e-6);

  const coords = safePoints.map((p, idx) => {
    const x =
      safePoints.length <= 1 ? width / 2 : (idx / (safePoints.length - 1)) * (width - 8) + 4;
    const y = height - 8 - ((p.value - minVal) / span) * (height - 16);
    return `${x.toFixed(1)},${y.toFixed(1)}`;
  });

  const latest = values.length > 0 ? values[values.length - 1] : 0;
  const polyline = coords.join(" ");
  const area =
    coords.length >= 2 ? `4,${height - 4} ${polyline} ${width - 4},${height - 4}` : "";

  return (
    <div className="rounded-xl border border-[#232730] bg-[#12151C] p-3.5">
      <div className="mb-2 flex items-center justify-between gap-2 text-xs">
        <span className="font-medium text-[#D5DCE6]">{title}</span>
        <div className="flex items-center gap-2">
          {degraded && (
            <span className="rounded bg-amber-950/60 px-1.5 py-0.5 text-[10px] text-amber-300">
              Cached
            </span>
          )}
          <span className="font-mono font-semibold tabular-nums text-[#F3F5F8]">
            {latest.toFixed(1)} {unit}
          </span>
        </div>
      </div>
      <svg
        role="img"
        aria-label={`${title} trend chart`}
        viewBox={`0 0 ${width} ${height}`}
        className="h-20 w-full overflow-visible rounded-lg bg-[#0B0D11]"
      >
        <line x1="0" y1={height / 2} x2={width} y2={height / 2} stroke="#1C2029" strokeWidth="1" />
        {area && <polygon points={area} fill={strokeColor} fillOpacity="0.14" />}
        {polyline && (
          <polyline
            fill="none"
            stroke={strokeColor}
            strokeWidth="2"
            strokeLinejoin="round"
            strokeLinecap="round"
            points={polyline}
          />
        )}
      </svg>
    </div>
  );
}
