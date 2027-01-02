import { useMemo, useState } from "react";
import { RefreshCw, TriangleAlert } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  formatPaiseInr,
  type StressMatrixCellDto,
  type StressMatrixDto,
} from "@/lib/api";

export interface StressMatrixHeatmapProps {
  stress: StressMatrixDto;
  brokerSlug: string;
  onChangeBroker: (slug: string) => void;
  loading?: boolean;
  error?: string | null;
  onRetry?: () => void;
}

function fmtShockPct(bps: number): string {
  const pct = bps / 100;
  const sign = pct > 0 ? "+" : "";
  return `${sign}${pct.toFixed(0)}%`;
}

function cellTone(pnlPaise: number, maxAbs: number): string {
  if (maxAbs <= 0) return "bg-[#14171E] text-[#D1D5DB]";
  const intensity = Math.min(1, Math.abs(pnlPaise) / maxAbs);
  if (pnlPaise >= 0) {
    if (intensity > 0.65) return "bg-emerald-700/70 text-emerald-50";
    if (intensity > 0.3) return "bg-emerald-900/60 text-emerald-100";
    return "bg-emerald-950/50 text-emerald-200";
  }
  if (intensity > 0.65) return "bg-rose-700/75 text-rose-50";
  if (intensity > 0.3) return "bg-rose-900/65 text-rose-100";
  return "bg-rose-950/55 text-rose-200";
}

/**
 * Interactive 5×7 Spot × Volatility Stress Matrix heatmap with cell inspection callout
 * and server-computed net portfolio Greeks.
 */
export function StressMatrixHeatmap({
  stress,
  brokerSlug,
  onChangeBroker,
  loading = false,
  error = null,
  onRetry,
}: StressMatrixHeatmapProps) {
  const [selectedCoord, setSelectedCoord] = useState<{
    spotBps: number;
    volBps: number;
  } | null>(null);

  const maxAbsPnl = useMemo(() => {
    let max = 0;
    for (const c of stress.cells) {
      const a = Math.abs(c.pnl_paise);
      if (a > max) max = a;
    }
    return max || 1;
  }, [stress.cells]);

  const cellMap = useMemo(() => {
    const map = new Map<string, StressMatrixCellDto>();
    for (const c of stress.cells) {
      map.set(`${c.vol_bps}:${c.spot_bps}`, c);
    }
    return map;
  }, [stress.cells]);

  const activeCell = useMemo(() => {
    if (selectedCoord) {
      return cellMap.get(`${selectedCoord.volBps}:${selectedCoord.spotBps}`) ?? null;
    }
    return (
      stress.cells.find((c) => c.spot_bps === -500 && c.vol_bps === 2000) ??
      stress.cells[0] ??
      null
    );
  }, [cellMap, selectedCoord, stress.cells]);

  return (
    <section
      className="rounded-xl border border-[#232730] bg-[#0E1014] p-4"
      data-testid="stress-matrix-heatmap"
    >
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <div className="flex items-center gap-2">
            <h2 className="text-sm font-semibold text-[#F3F5F8]">
              Crash &amp; Volatility Stress Grid (5 × 7)
            </h2>
            <Badge variant={stress.buffer_holds ? "success" : "destructive"}>
              {stress.buffer_holds ? "Safety Buffer Holds" : "Buffer Exceeded"}
            </Badge>
            {stress.stale_iv_flag && (
              <Badge variant="warning" className="gap-1">
                <TriangleAlert className="h-3 w-3" />
                Fallback Vol Used
              </Badge>
            )}
          </div>
          <p className="mt-0.5 text-xs text-[#8B93A7]">
            Simulated profit or loss if the market gaps up/down and fear jumps suddenly.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          {[
            { id: "combined", label: "All Brokers" },
            { id: "dhan", label: "Dhan · F&O" },
            { id: "zerodha", label: "Zerodha · EQ" },
            { id: "fyers", label: "Fyers · MCX" },
          ].map((opt) => (
            <button
              key={opt.id}
              type="button"
              onClick={() => onChangeBroker(opt.id)}
              className={`rounded-md border px-2.5 py-1 text-[11px] font-medium transition-colors ${
                brokerSlug === opt.id
                  ? "border-emerald-500/60 bg-emerald-950/40 text-emerald-200"
                  : "border-[#232730] bg-[#14171E] text-[#A0A8B8] hover:text-[#F3F5F8]"
              }`}
            >
              {opt.label}
            </button>
          ))}
        </div>
      </div>

      {error && (
        <div className="mt-3 flex items-center justify-between gap-2 rounded-lg border border-rose-500/40 bg-rose-950/30 px-3 py-2 text-xs text-rose-200">
          <span>Could not refresh stress grid: {error}</span>
          {onRetry && (
            <Button size="sm" variant="outline" onClick={onRetry} className="h-7 gap-1 text-xs">
              <RefreshCw className="h-3 w-3" /> Retry
            </Button>
          )}
        </div>
      )}

      <div className={`mt-4 overflow-x-auto ${loading ? "opacity-60" : ""}`}>
        <table className="w-full min-w-[600px] border-separate border-spacing-1 text-xs">
          <thead>
            <tr>
              <th className="w-20 px-2 py-1 text-left text-[10px] font-medium uppercase tracking-wide text-[#8B93A7]">
                Vol \ Spot
              </th>
              {stress.spot_shocks_bps.map((spot) => (
                <th
                  key={spot}
                  className="px-2 py-1 text-center font-mono text-[11px] font-semibold tabular-nums text-[#A0A8B8]"
                >
                  {fmtShockPct(spot)}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {stress.vol_shocks_bps.map((vol) => (
              <tr key={vol}>
                <td className="px-2 py-1 font-mono text-[11px] font-semibold tabular-nums text-[#A0A8B8]">
                  IV {fmtShockPct(vol)}
                </td>
                {stress.spot_shocks_bps.map((spot) => {
                  const cell = cellMap.get(`${vol}:${spot}`);
                  const isSelected =
                    activeCell?.spot_bps === spot && activeCell?.vol_bps === vol;
                  return (
                    <td key={`${vol}:${spot}`} className="p-0">
                      <button
                        type="button"
                        onClick={() => setSelectedCoord({ spotBps: spot, volBps: vol })}
                        className={[
                          "w-full rounded-md px-2 py-2.5 text-center font-mono text-[11px] font-semibold tabular-nums transition-all",
                          cell
                            ? cellTone(cell.pnl_paise, maxAbsPnl)
                            : "bg-[#14171E] text-[#8B93A7]",
                          isSelected ? "ring-2 ring-sky-400" : "hover:brightness-110",
                        ].join(" ")}
                      >
                        {cell ? formatPaiseInr(cell.pnl_paise) : "—"}
                      </button>
                    </td>
                  );
                })}
              </tr>
            ))}
          </tbody>
        </table>
      </div>

      <div className="mt-4 grid gap-3 lg:grid-cols-2">
        <div className="rounded-lg border border-[#1C2029] bg-[#14171E] p-3">
          <div className="text-[10px] font-medium uppercase tracking-wide text-[#8B93A7]">
            Selected Scenario Callout
          </div>
          {activeCell ? (
            <div className="mt-1.5 flex flex-wrap items-center justify-between gap-2">
              <div>
                <div className="text-xs font-semibold text-[#F3F5F8]">
                  Spot {fmtShockPct(activeCell.spot_bps)} · Volatility{" "}
                  {fmtShockPct(activeCell.vol_bps)}
                </div>
                <div className="mt-0.5 text-[11px] text-[#8B93A7]">
                  Cash cushion remaining:{" "}
                  <span className="font-mono tabular-nums text-[#D1D5DB]">
                    {formatPaiseInr(activeCell.cash_left_paise)}
                  </span>
                </div>
              </div>
              <div className="text-right">
                <div
                  className={`font-mono text-base font-bold tabular-nums ${
                    activeCell.pnl_paise >= 0 ? "text-emerald-400" : "text-rose-400"
                  }`}
                >
                  {formatPaiseInr(activeCell.pnl_paise)}
                </div>
                <Badge
                  variant={activeCell.inside_buffer ? "success" : "destructive"}
                  className="text-[10px]"
                >
                  {activeCell.inside_buffer ? "Inside safety buffer" : "Exceeds buffer"}
                </Badge>
              </div>
            </div>
          ) : (
            <p className="mt-1 text-xs text-[#8B93A7]">{stress.highlight_callout.note}</p>
          )}
        </div>

        <div className="rounded-lg border border-[#1C2029] bg-[#14171E] p-3">
          <div className="flex items-center justify-between">
            <span className="text-[10px] font-medium uppercase tracking-wide text-[#8B93A7]">
              Net Portfolio Sensitivity (Rupees)
            </span>
            <span className="text-[11px] text-[#8B93A7]">
              Worst tail:{" "}
              <span className="font-mono font-semibold tabular-nums text-rose-300">
                {formatPaiseInr(stress.worst_tail_loss_paise)}
              </span>
            </span>
          </div>
          <div className="mt-2 grid grid-cols-4 gap-2 text-xs">
            {[
              { label: "Delta / 1%", value: stress.net_delta_paise },
              { label: "Gamma", value: stress.net_gamma_paise },
              { label: "Vega / 1% IV", value: stress.net_vega_paise },
              { label: "Theta / day", value: stress.net_theta_paise },
            ].map((g) => (
              <div key={g.label} className="rounded border border-[#232730] bg-[#0E1014] px-2 py-1.5">
                <div className="text-[10px] text-[#8B93A7]">{g.label}</div>
                <div className="mt-0.5 font-mono text-[11px] font-semibold tabular-nums text-[#F3F5F8]">
                  {formatPaiseInr(g.value)}
                </div>
              </div>
            ))}
          </div>
        </div>
      </div>
    </section>
  );
}
