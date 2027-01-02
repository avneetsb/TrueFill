import { Badge } from "@/components/ui/badge";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { formatBpsPct, formatPrice1e4, type SviSummaryDto } from "@/lib/api";

export interface VolatilitySmileSvgProps {
  svi: SviSummaryDto;
  showGexBars?: boolean;
  compact?: boolean;
  colorblind?: boolean;
}

export function VolatilitySmileSvg({
  svi,
  showGexBars = true,
  compact = false,
  colorblind = false,
}: VolatilitySmileSvgProps) {
  const width = 440;
  const height = compact ? 135 : 190;
  const padX = 48;
  const padY = 20;
  const innerW = width - padX * 2;
  const innerH = height - padY * 2;

  const pts = svi.points;
  if (pts.length === 0) {
    return null;
  }

  const minK = Math.min(...pts.map((p) => p.strike_1e4));
  const maxK = Math.max(...pts.map((p) => p.strike_1e4));
  const kSpan = Math.max(1, maxK - minK);
  const allIv = pts.flatMap((p) => [p.market_iv_bps, p.svi_iv_bps]);
  const minIv = Math.min(...allIv);
  const maxIv = Math.max(...allIv);
  const ivSpan = Math.max(50, maxIv - minIv);
  const maxAbsGex = Math.max(1, ...pts.map((p) => Math.abs(p.net_gex_paise)));

  const sx = (k: number) => padX + ((k - minK) / kSpan) * innerW;
  const sy = (iv: number) => padY + ((maxIv - iv) / ivSpan) * innerH;

  const curvePath = pts
    .map((p, idx) => `${idx === 0 ? "M" : "L"}${sx(p.strike_1e4).toFixed(1)},${sy(p.svi_iv_bps).toFixed(1)}`)
    .join(" ");

  const posBar = colorblind ? "rgba(56,189,248,0.28)" : "rgba(52,211,153,0.28)";
  const negBar = colorblind ? "rgba(251,146,60,0.32)" : "rgba(244,63,94,0.30)";

  return (
    <Card className="border-slate-800 bg-slate-950/70" data-testid="volatility-smile-card">
      <CardHeader className={compact ? "p-3 pb-1" : "p-4 pb-2"}>
        <div className="flex items-center justify-between gap-2">
          <div>
            <CardTitle className="text-sm font-medium text-slate-100">
              Volatility Smile {showGexBars ? "& Dealer Hedging" : ""}
            </CardTitle>
            <CardDescription className="text-xs text-slate-400">
              {svi.status_label} · 25-delta skew {formatBpsPct(svi.skew_25d_bps)}
            </CardDescription>
          </div>
          <Badge
            variant="outline"
            className={
              svi.arbitrage_free
                ? "border-emerald-500/40 bg-emerald-950/30 text-[10px] text-emerald-300"
                : "border-amber-500/40 bg-amber-950/30 text-[10px] text-amber-300"
            }
          >
            {svi.arbitrage_free ? "Clean Fit" : "Fallback"}
          </Badge>
        </div>
      </CardHeader>
      <CardContent className={compact ? "p-3 pt-0" : "p-4 pt-0"}>
        <svg
          viewBox={`0 0 ${width} ${height}`}
          className="w-full overflow-visible"
          role="img"
          aria-label="Implied volatility smile curve with optional dealer hedging exposure bars"
        >
          {showGexBars &&
            pts.map((p) => {
              const barH = (Math.abs(p.net_gex_paise) / maxAbsGex) * (innerH * 0.42);
              const x = sx(p.strike_1e4) - 4;
              const y = height - padY - barH;
              return (
                <rect
                  key={`gex-${p.strike_1e4}`}
                  x={x}
                  y={y}
                  width={8}
                  height={barH}
                  rx={1.5}
                  fill={p.net_gex_paise >= 0 ? posBar : negBar}
                />
              );
            })}
          <path d={curvePath} fill="none" stroke="#818cf8" strokeWidth={2.2} />
          {pts.map((p) => (
            <circle
              key={`iv-${p.strike_1e4}`}
              cx={sx(p.strike_1e4)}
              cy={sy(p.market_iv_bps)}
              r={2.5}
              fill="#e2e8f0"
            />
          ))}
          <text x={padX - 6} y={padY + 4} fontSize={9} textAnchor="end" fill="#94a3b8">
            {formatBpsPct(maxIv)}
          </text>
          <text x={padX - 6} y={height - padY} fontSize={9} textAnchor="end" fill="#94a3b8">
            {formatBpsPct(minIv)}
          </text>
          <text x={padX} y={height - 3} fontSize={9} fill="#94a3b8">
            {formatPrice1e4(minK)}
          </text>
          <text x={width - padX} y={height - 3} fontSize={9} textAnchor="end" fill="#94a3b8">
            {formatPrice1e4(maxK)}
          </text>
        </svg>
      </CardContent>
    </Card>
  );
}
