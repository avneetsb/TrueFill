import { Badge } from "@/components/ui/badge";
import { Card, CardContent } from "@/components/ui/card";
import {
  formatBpsPct,
  formatIndianLakhsCr,
  formatPrice1e4,
  formatSignedBpsPct,
  type OptionChainKpisDto,
} from "@/lib/api";

export interface OptionChainKpiStripProps {
  kpis: OptionChainKpisDto;
  stale?: boolean;
  colorblind?: boolean;
}

export function OptionChainKpiStrip({
  kpis,
  stale = false,
  colorblind = false,
}: OptionChainKpiStripProps) {
  const posText = colorblind ? "text-sky-300" : "text-emerald-400";
  const negText = colorblind ? "text-orange-300" : "text-rose-400";
  const spotUp = kpis.spot_change_bps >= 0;
  const dimClass = stale ? "opacity-60 transition-opacity" : "transition-opacity";

  return (
    <div
      data-testid="option-chain-kpi-strip"
      className={`grid grid-cols-2 gap-2 md:grid-cols-3 lg:grid-cols-5 ${dimClass}`}
    >
      <Card className="border-slate-800 bg-slate-950/70">
        <CardContent className="p-3">
          <div className="flex items-center justify-between text-[11px] uppercase tracking-wider text-slate-400">
            <span>Spot Price</span>
            {stale && (
              <Badge variant="outline" className="border-amber-500/40 px-1.5 py-0 text-[10px] text-amber-300">
                Paused
              </Badge>
            )}
          </div>
          <div className="mt-1 font-mono text-lg font-semibold tabular-nums text-slate-100">
            ₹{formatPrice1e4(kpis.spot_1e4)}
          </div>
          <div className={`mt-0.5 font-mono text-xs tabular-nums ${spotUp ? posText : negText}`}>
            {formatSignedBpsPct(kpis.spot_change_bps)} vs prev close
          </div>
        </CardContent>
      </Card>

      <Card className="border-slate-800 bg-slate-950/70">
        <CardContent className="p-3">
          <div className="text-[11px] uppercase tracking-wider text-slate-400">ATM Implied Vol</div>
          <div className="mt-1 font-mono text-lg font-semibold tabular-nums text-slate-100">
            {formatBpsPct(kpis.atm_iv_bps)}
          </div>
          <div className="mt-0.5 flex items-center gap-2 font-mono text-xs tabular-nums text-slate-400">
            <span className={kpis.atm_iv_delta_bps >= 0 ? "text-amber-300" : posText}>
              {formatSignedBpsPct(kpis.atm_iv_delta_bps)}
            </span>
            <span>IV Rank {kpis.iv_rank_pct}%</span>
          </div>
        </CardContent>
      </Card>

      <Card className="border-slate-800 bg-slate-950/70">
        <CardContent className="p-3">
          <div className="text-[11px] uppercase tracking-wider text-slate-400">Put / Call Ratio</div>
          <div className="mt-1 font-mono text-lg font-semibold tabular-nums text-slate-100">
            {formatBpsPct(kpis.pcr_oi_bps).replace("%", "")}x
          </div>
          <div className="mt-0.5 truncate text-xs text-slate-400" title={kpis.pcr_label}>
            {kpis.pcr_label} · PE {formatIndianLakhsCr(kpis.total_put_oi)}
          </div>
        </CardContent>
      </Card>

      <Card className="border-slate-800 bg-slate-950/70">
        <CardContent className="p-3">
          <div className="text-[11px] uppercase tracking-wider text-slate-400">Max Pain</div>
          <div className="mt-1 font-mono text-lg font-semibold tabular-nums text-slate-100">
            ₹{formatPrice1e4(kpis.max_pain_1e4)}
          </div>
          <div className="mt-0.5 flex items-center gap-1.5 text-xs text-slate-400">
            <Badge
              variant="outline"
              className={
                kpis.pin_risk_score_bps >= 7_500
                  ? "border-rose-500/50 bg-rose-950/40 px-1.5 py-0 text-[10px] text-rose-200"
                  : kpis.pin_risk_score_bps >= 5_000
                    ? "border-amber-500/50 bg-amber-950/40 px-1.5 py-0 text-[10px] text-amber-200"
                    : "border-slate-700 px-1.5 py-0 text-[10px] text-slate-300"
              }
            >
              {kpis.pin_risk_label}
            </Badge>
          </div>
        </CardContent>
      </Card>

      <Card className="border-slate-800 bg-slate-950/70 col-span-2 md:col-span-1">
        <CardContent className="p-3">
          <div className="text-[11px] uppercase tracking-wider text-slate-400">Expected Move</div>
          <div className="mt-1 font-mono text-lg font-semibold tabular-nums text-slate-100">
            ±₹{formatPrice1e4(kpis.expected_move_1e4)}
          </div>
          <div className="mt-0.5 font-mono text-xs tabular-nums text-slate-400">
            {formatPrice1e4(kpis.expected_low_1e4)} – {formatPrice1e4(kpis.expected_high_1e4)}
          </div>
        </CardContent>
      </Card>
    </div>
  );
}
