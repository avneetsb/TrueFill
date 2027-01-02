import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { formatPaiseInr, formatPrice1e4, type PayoffPointDto } from "@/lib/api";

export interface PayoffCurveSvgProps {
  title: string;
  subtitle?: string;
  points: PayoffPointDto[];
  spot1e4: number;
  maxProfitPaise?: number | null;
  maxLossPaise?: number | null;
  maxProfitUnlimited?: boolean;
  maxLossUnlimited?: boolean;
  breakevens1e4?: number[];
  compact?: boolean;
  colorblind?: boolean;
}

export function PayoffCurveSvg({
  title,
  subtitle,
  points,
  spot1e4,
  maxProfitPaise,
  maxLossPaise,
  maxProfitUnlimited = false,
  maxLossUnlimited = false,
  breakevens1e4 = [],
  compact = false,
  colorblind = false,
}: PayoffCurveSvgProps) {
  const width = 420;
  const height = compact ? 130 : 185;
  const padX = 36;
  const padY = 18;
  const innerW = width - padX * 2;
  const innerH = height - padY * 2;

  if (points.length === 0) {
    return (
      <Card className="border-slate-800 bg-slate-950/70">
        <CardHeader className="pb-2">
          <CardTitle className="text-sm">{title}</CardTitle>
        </CardHeader>
        <CardContent className="text-xs text-slate-400">
          Add legs to inspect a read-only expiry payoff curve.
        </CardContent>
      </Card>
    );
  }

  const minSpot = Math.min(...points.map((p) => p.spot_1e4));
  const maxSpot = Math.max(...points.map((p) => p.spot_1e4));
  const spotSpan = Math.max(1, maxSpot - minSpot);
  const allPnl = points.flatMap((p) => [p.expiry_pnl_paise, p.t0_pnl_paise, 0]);
  const minPnl = Math.min(...allPnl);
  const maxPnl = Math.max(...allPnl);
  const pnlSpan = Math.max(1, maxPnl - minPnl);

  const sx = (s: number) => padX + ((s - minSpot) / spotSpan) * innerW;
  const sy = (v: number) => padY + ((maxPnl - v) / pnlSpan) * innerH;
  const zeroY = sy(0);
  const spotX = Math.max(padX, Math.min(width - padX, sx(spot1e4)));

  const expPath = points
    .map((p, idx) => `${idx === 0 ? "M" : "L"}${sx(p.spot_1e4).toFixed(1)},${sy(p.expiry_pnl_paise).toFixed(1)}`)
    .join(" ");
  const t0Path = points
    .map((p, idx) => `${idx === 0 ? "M" : "L"}${sx(p.spot_1e4).toFixed(1)},${sy(p.t0_pnl_paise).toFixed(1)}`)
    .join(" ");

  const profitStroke = colorblind ? "#38bdf8" : "#34d399";
  const t0Stroke = "#f59e0b";

  return (
    <Card className="border-slate-800 bg-slate-950/70" data-testid="payoff-curve-card">
      <CardHeader className={compact ? "p-3 pb-1" : "p-4 pb-2"}>
        <div className="flex items-center justify-between gap-2">
          <div>
            <CardTitle className="text-sm font-medium text-slate-100">{title}</CardTitle>
            {subtitle && (
              <CardDescription className="text-xs text-slate-400">{subtitle}</CardDescription>
            )}
          </div>
          <span className="rounded border border-slate-700 bg-slate-900 px-2 py-0.5 text-[10px] font-medium uppercase tracking-wide text-slate-300">
            Read-Only Preview
          </span>
        </div>
      </CardHeader>
      <CardContent className={compact ? "p-3 pt-0" : "p-4 pt-0"}>
        <svg
          viewBox={`0 0 ${width} ${height}`}
          className="w-full overflow-visible"
          role="img"
          aria-label="Read-only expiry and current-day payoff curve"
        >
          <line x1={padX} y1={zeroY} x2={width - padX} y2={zeroY} stroke="#475569" strokeDasharray="3 3" />
          <line x1={spotX} y1={padY} x2={spotX} y2={height - padY} stroke="#94a3b8" strokeDasharray="2 4" />
          <path d={t0Path} fill="none" stroke={t0Stroke} strokeWidth={1.6} strokeDasharray="4 3" />
          <path d={expPath} fill="none" stroke={profitStroke} strokeWidth={2.2} />
          {breakevens1e4.map((be) => {
            const bx = sx(be);
            if (bx < padX || bx > width - padX) return null;
            return <circle key={be} cx={bx} cy={zeroY} r={3.5} fill="#fbbf24" stroke="#0f172a" />;
          })}
          <text x={spotX} y={padY - 5} fontSize={9} textAnchor="middle" fill="#cbd5e1">
            Spot {formatPrice1e4(spot1e4)}
          </text>
          <text x={padX} y={height - 3} fontSize={9} fill="#94a3b8">
            {formatPrice1e4(minSpot)}
          </text>
          <text x={width - padX} y={height - 3} fontSize={9} textAnchor="end" fill="#94a3b8">
            {formatPrice1e4(maxSpot)}
          </text>
        </svg>

        <div className="mt-2 grid grid-cols-3 gap-2 text-xs">
          <div>
            <div className="text-[10px] uppercase tracking-wider text-slate-400">Max Profit</div>
            <div className={`font-mono tabular-nums ${colorblind ? "text-sky-300" : "text-emerald-400"}`}>
              {maxProfitUnlimited
                ? "Unlimited"
                : maxProfitPaise != null
                  ? formatPaiseInr(maxProfitPaise)
                  : "—"}
            </div>
          </div>
          <div>
            <div className="text-[10px] uppercase tracking-wider text-slate-400">Max Loss</div>
            <div className={`font-mono tabular-nums ${colorblind ? "text-orange-300" : "text-rose-400"}`}>
              {maxLossUnlimited
                ? "Unlimited"
                : maxLossPaise != null
                  ? formatPaiseInr(maxLossPaise)
                  : "—"}
            </div>
          </div>
          <div>
            <div className="text-[10px] uppercase tracking-wider text-slate-400">Breakeven</div>
            <div className="font-mono tabular-nums text-slate-200">
              {breakevens1e4.length > 0
                ? breakevens1e4.slice(0, 2).map((b) => formatPrice1e4(b)).join(" / ")
                : "—"}
            </div>
          </div>
        </div>
      </CardContent>
    </Card>
  );
}
