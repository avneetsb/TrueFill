import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { formatPaiseInr, type ThetaDecayPointDto } from "@/lib/api";

export interface ThetaDecaySvgProps {
  points: ThetaDecayPointDto[];
}

export function ThetaDecaySvg({ points }: ThetaDecaySvgProps) {
  if (points.length === 0) return null;
  const width = 360;
  const height = 100;
  const padX = 24;
  const padY = 14;
  const innerW = width - padX * 2;
  const innerH = height - padY * 2;
  const maxVal = Math.max(1, ...points.map((p) => p.remaining_time_value_paise));
  const path = points
    .map((p, idx) => {
      const x = padX + (idx / Math.max(1, points.length - 1)) * innerW;
      const y = padY + ((maxVal - p.remaining_time_value_paise) / maxVal) * innerH;
      return `${idx === 0 ? "M" : "L"}${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(" ");

  return (
    <Card className="border-slate-800 bg-slate-950/70" data-testid="theta-decay-card">
      <CardHeader className="p-3 pb-1">
        <CardTitle className="text-xs font-medium uppercase tracking-wider text-slate-400">
          Time-Value Decay Curve (ATM Straddle / Lot)
        </CardTitle>
      </CardHeader>
      <CardContent className="p-3 pt-0">
        <svg viewBox={`0 0 ${width} ${height}`} className="h-[110px] w-full" role="img" aria-label="Time decay curve">
          <path d={path} fill="none" stroke="#f59e0b" strokeWidth={2} />
          {points.map((p, idx) => {
            const x = padX + (idx / Math.max(1, points.length - 1)) * innerW;
            const y = padY + ((maxVal - p.remaining_time_value_paise) / maxVal) * innerH;
            return (
              <g key={p.date_label}>
                <circle cx={x} cy={y} r={2.8} fill="#fbbf24" />
                <text x={x} y={height - 2} fontSize={8.5} textAnchor="middle" fill="#94a3b8">
                  {p.date_label}
                </text>
              </g>
            );
          })}
        </svg>
        <div className="mt-1 flex justify-between font-mono text-[11px] tabular-nums text-slate-400">
          <span>Start {formatPaiseInr(points[0]?.remaining_time_value_paise ?? 0)}</span>
          <span>Daily Burn {formatPaiseInr(points[0]?.theta_per_day_paise ?? 0)}/day</span>
        </div>
      </CardContent>
    </Card>
  );
}
