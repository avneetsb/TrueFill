import { useState } from "react";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import {
  formatBpsPct,
  type BrokerProvenanceMixDto,
  type CoverageDayCellDto,
  type SymbolCalendarCellDto,
  type SymbolCalendarRowDto,
} from "@/lib/api";

function cellColor(cell: SymbolCalendarCellDto): string {
  if (cell.dominant_source === "HOLIDAY") return "var(--tf-border, #334155)";
  if (cell.coverage_bps >= 9_950 && cell.dominant_source === "LIVE_REAL") {
    return "var(--tf-pos, #16a34a)";
  }
  if (cell.coverage_bps >= 9_900) return "var(--tf-info, #2563eb)";
  if (cell.coverage_bps >= 9_800) return "var(--tf-warn, #d97706)";
  return "var(--tf-neg, #dc2626)";
}

export interface CoverageHeatmapAndMixProps {
  calendarDays: CoverageDayCellDto[];
  matrix: SymbolCalendarRowDto[];
  provenanceByBroker: BrokerProvenanceMixDto[];
  onSelectSymbol?: (instrumentKey: number, symbol: string) => void;
}

export function CoverageHeatmapAndMix({
  calendarDays,
  matrix,
  provenanceByBroker,
  onSelectSymbol,
}: CoverageHeatmapAndMixProps) {
  const [hovered, setHovered] = useState<{
    symbol: string;
    broker: string;
    cell: SymbolCalendarCellDto;
  } | null>(null);

  return (
    <div className="grid gap-4 xl:grid-cols-3">
      {/* 12 x 24 Interactive Coverage Calendar Heatmap */}
      <Card className="xl:col-span-2" data-testid="coverage-heatmap-card">
        <CardHeader className="pb-2">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <CardTitle className="text-base">Symbol Coverage Calendar (24 Trading Days)</CardTitle>
              <CardDescription className="text-xs">
                Hover any square for daily quote totals and gap details; click a symbol to inspect.
              </CardDescription>
            </div>
            <div className="flex flex-wrap items-center gap-2 text-[11px] text-muted-foreground">
              <span className="inline-flex items-center gap-1">
                <span className="h-2.5 w-2.5 rounded-sm bg-emerald-600" /> Live
              </span>
              <span className="inline-flex items-center gap-1">
                <span className="h-2.5 w-2.5 rounded-sm bg-blue-600" /> History Fill
              </span>
              <span className="inline-flex items-center gap-1">
                <span className="h-2.5 w-2.5 rounded-sm bg-amber-600" /> Minor Drop
              </span>
              <span className="inline-flex items-center gap-1">
                <span className="h-2.5 w-2.5 rounded-sm bg-slate-600" /> Holiday
              </span>
            </div>
          </div>
        </CardHeader>
        <CardContent className="space-y-3 overflow-x-auto">
          {matrix.length > 0 ? (
            <div className="min-w-[600px]">
              <svg
                viewBox={`0 0 640 ${matrix.length * 22 + 24}`}
                className="w-full"
                role="img"
                aria-label="12 by 24 symbol coverage calendar heatmap"
              >
                {matrix.map((row, rIdx) => {
                  const y = rIdx * 22 + 6;
                  return (
                    <g key={row.symbol}>
                      <text
                        x={4}
                        y={y + 12}
                        fontSize={10}
                        fill="currentColor"
                        className="cursor-pointer fill-foreground font-mono"
                        onClick={() => onSelectSymbol?.(row.instrument_key, row.symbol)}
                      >
                        {row.symbol}
                      </text>
                      {row.cells.map((cell, cIdx) => (
                        <rect
                          key={`${row.symbol}-${cell.trade_date}`}
                          x={96 + cIdx * 22}
                          y={y}
                          width={18}
                          height={16}
                          rx={3}
                          fill={cellColor(cell)}
                          fillOpacity={cell.dominant_source === "HOLIDAY" ? 0.35 : 0.88}
                          className="cursor-pointer transition-opacity hover:opacity-100"
                          onMouseEnter={() =>
                            setHovered({ symbol: row.symbol, broker: row.broker_name, cell })
                          }
                          onMouseLeave={() => setHovered(null)}
                          onClick={() => onSelectSymbol?.(row.instrument_key, row.symbol)}
                        />
                      ))}
                    </g>
                  );
                })}
              </svg>
            </div>
          ) : (
            <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
              {calendarDays.map((d) => (
                <div key={d.trade_date} className="rounded-md border p-2 text-xs">
                  <p className="font-mono text-muted-foreground">{d.trade_date}</p>
                  <p className="font-mono text-sm font-semibold">{formatBpsPct(d.coverage_bps)}</p>
                </div>
              ))}
            </div>
          )}

          {hovered && (
            <div
              className="rounded-md border bg-muted/40 px-3 py-2 text-xs"
              data-testid="heatmap-tooltip"
            >
              <span className="font-mono font-semibold">{hovered.symbol}</span> ({hovered.broker}) ·{" "}
              <span className="font-mono">{hovered.cell.trade_date}</span> ·{" "}
              <span className="font-mono">{formatBpsPct(hovered.cell.coverage_bps)}</span> ·{" "}
              {hovered.cell.status_label} · {hovered.cell.total_quotes.toLocaleString()} quotes
              {hovered.cell.gap_secs > 0 ? ` · ${hovered.cell.gap_secs}s missing` : ""}
            </div>
          )}
        </CardContent>
      </Card>

      {/* Data Source Quality Mix Stacked Horizontal Bars */}
      <Card data-testid="provenance-mix-card">
        <CardHeader className="pb-2">
          <CardTitle className="text-base">Data Source Quality Mix</CardTitle>
          <CardDescription className="text-xs">
            Exact share of live quotes, historical fills, estimates, and missing intervals per broker.
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-4">
          {provenanceByBroker.length === 0 ? (
            <p className="text-xs text-muted-foreground">No broker quality breakdown loaded yet.</p>
          ) : (
            provenanceByBroker.map((b) => {
              const livePct = b.live_real_bps / 100;
              const histPct = b.hist_real_bps / 100;
              const synthPct = b.backfill_synth_bps / 100;
              const fullSynthPct = b.full_synth_bps / 100;
              const missPct = b.missing_bps / 100;
              return (
                <div key={b.broker_name} className="space-y-1.5 text-xs">
                  <div className="flex items-center justify-between">
                    <span className="font-medium">
                      {b.broker_name}{" "}
                      <span className="text-muted-foreground">({b.segment})</span>
                    </span>
                    <span className="font-mono font-medium">
                      {formatBpsPct(b.live_real_bps)} live
                    </span>
                  </div>
                  <div className="flex h-3 w-full overflow-hidden rounded-full bg-muted">
                    <div
                      style={{ width: `${livePct}%`, backgroundColor: "var(--tf-pos, #16a34a)" }}
                      title={`Live real: ${formatBpsPct(b.live_real_bps)}`}
                    />
                    <div
                      style={{ width: `${histPct}%`, backgroundColor: "var(--tf-info, #2563eb)" }}
                      title={`Historical fill: ${formatBpsPct(b.hist_real_bps)}`}
                    />
                    <div
                      style={{ width: `${synthPct}%`, backgroundColor: "var(--tf-warn, #d97706)" }}
                      title={`Backfill estimate: ${formatBpsPct(b.backfill_synth_bps)}`}
                    />
                    <div
                      style={{ width: `${fullSynthPct}%`, backgroundColor: "#7c3aed" }}
                      title={`Estimated: ${formatBpsPct(b.full_synth_bps)}`}
                    />
                    <div
                      style={{ width: `${missPct}%`, backgroundColor: "var(--tf-neg, #dc2626)" }}
                      title={`Missing: ${formatBpsPct(b.missing_bps)}`}
                    />
                  </div>
                  <div className="flex flex-wrap gap-x-3 gap-y-0.5 text-[11px] text-muted-foreground">
                    <span>Live {formatBpsPct(b.live_real_bps)}</span>
                    <span>Hist {formatBpsPct(b.hist_real_bps)}</span>
                    <span>Est {formatBpsPct(b.backfill_synth_bps + b.full_synth_bps)}</span>
                    {b.missing_bps > 0 && (
                      <span className="text-destructive">Missing {formatBpsPct(b.missing_bps)}</span>
                    )}
                  </div>
                </div>
              );
            })
          )}
        </CardContent>
      </Card>
    </div>
  );
}
