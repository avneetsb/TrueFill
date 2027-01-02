import { Card, CardContent } from "@/components/ui/card";
import { formatPaiseInr, formatPrice1e4, type DealerGexSummaryDto } from "@/lib/api";

export interface DealerHedgingBarProps {
  gex: DealerGexSummaryDto;
  colorblind?: boolean;
}

export function DealerHedgingBar({ gex, colorblind = false }: DealerHedgingBarProps) {
  const longPct = Math.max(0, Math.min(100, gex.long_gamma_pct));
  const shortPct = 100 - longPct;
  const longColor = colorblind ? "bg-sky-500" : "bg-emerald-500";
  const shortColor = colorblind ? "bg-orange-500" : "bg-rose-500";

  return (
    <Card className="border-slate-800 bg-slate-950/70" data-testid="dealer-hedging-bar">
      <CardContent className="space-y-2 p-3">
        <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
          <span className="font-medium text-slate-200">{gex.hedging_pressure_label}</span>
          <span className="font-mono tabular-nums text-slate-400">
            Net {formatPaiseInr(gex.total_net_gex_paise)}
          </span>
        </div>
        <div className="flex h-2.5 w-full overflow-hidden rounded-full bg-slate-900">
          <div className={longColor} style={{ width: `${longPct}%` }} />
          <div className={shortColor} style={{ width: `${shortPct}%` }} />
        </div>
        <div className="flex flex-wrap justify-between gap-2 font-mono text-[11px] tabular-nums text-slate-400">
          <span>Long Cushion: {longPct}%</span>
          {gex.put_wall_strike_1e4 != null && (
            <span>Put Wall ₹{formatPrice1e4(gex.put_wall_strike_1e4)}</span>
          )}
          {gex.zero_gamma_flip_1e4 != null && (
            <span>Flip Level ₹{formatPrice1e4(gex.zero_gamma_flip_1e4)}</span>
          )}
          {gex.call_wall_strike_1e4 != null && (
            <span>Call Wall ₹{formatPrice1e4(gex.call_wall_strike_1e4)}</span>
          )}
          <span>Short Pressure: {shortPct}%</span>
        </div>
      </CardContent>
    </Card>
  );
}
