import { useMemo } from "react";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";
import { formatBpsPct } from "@/lib/api";
import type {
  DiscoveryCoverageCell,
  DiscoveryScatterPoint,
  FunnelStageItem,
} from "@/pages/strategy/types";

export interface ScreeningFunnelAndChartsProps {
  funnel: FunnelStageItem[];
  scatterPoints: DiscoveryScatterPoint[];
  coverageCells: DiscoveryCoverageCell[];
  colorblindPalette?: boolean;
  onSelectStrategy?: (strategyId: string) => void;
  onOpenCoverageMap?: () => void;
}

function pointColor(status: string, cb: boolean): string {
  if (cb) {
    if (status === "SHADOW") return "#0072B2";
    if (status === "PASS") return "#009E73";
    return "#D55E00";
  }
  if (status === "SHADOW") return "#38bdf8";
  if (status === "PASS") return "#10b981";
  return "#f43f5e";
}

function cellClasses(status: string, cb: boolean): string {
  if (cb) {
    switch (status) {
      case "WINNER_FOUND":
        return "border-sky-500/60 bg-sky-500/20 text-sky-200";
      case "EXPLORING":
        return "border-amber-500/60 bg-amber-500/20 text-amber-200";
      case "EXHAUSTED_DEAD":
        return "border-orange-500/60 bg-orange-500/20 text-orange-200";
      case "RETIRED_ONLY":
        return "border-purple-500/60 bg-purple-500/20 text-purple-200";
      default:
        return "border-border bg-muted/30 text-muted-foreground";
    }
  }
  switch (status) {
    case "WINNER_FOUND":
      return "border-emerald-500/60 bg-emerald-500/15 text-emerald-200";
    case "EXPLORING":
      return "border-sky-500/60 bg-sky-500/15 text-sky-200";
    case "EXHAUSTED_DEAD":
      return "border-rose-500/60 bg-rose-500/15 text-rose-200";
    case "RETIRED_ONLY":
      return "border-amber-500/60 bg-amber-500/15 text-amber-200";
    default:
      return "border-border bg-muted/30 text-muted-foreground";
  }
}

export function ScreeningFunnelAndCharts({
  funnel,
  scatterPoints,
  coverageCells,
  colorblindPalette = false,
  onSelectStrategy,
  onOpenCoverageMap,
}: ScreeningFunnelAndChartsProps) {
  const maxFunnel = Math.max(1, ...funnel.map((f) => f.count));

  const maxDd = Math.max(800, ...scatterPoints.map((p) => p.max_dd_bps));
  const maxRet = Math.max(1200, ...scatterPoints.map((p) => p.return_bps));

  const groupedRows = useMemo(() => {
    const map = new Map<string, DiscoveryCoverageCell[]>();
    for (const c of coverageCells) {
      const list = map.get(c.segment_label) ?? [];
      list.push(c);
      map.set(c.segment_label, list);
    }
    return Array.from(map.entries());
  }, [coverageCells]);

  return (
    <div className="space-y-4">
      <Card>
        <CardHeader className="pb-3">
          <CardTitle className="text-base">5-Stage Screening Funnel</CardTitle>
          <CardDescription>
            Every idea tested overnight passes strict checks before it is ever allowed near paper trading.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <div className="grid grid-cols-1 gap-3 md:grid-cols-5">
            {funnel.map((stage, idx) => {
              const pct = Math.max(6, Math.round((stage.count / maxFunnel) * 100));
              const isFinal = idx === funnel.length - 1;
              return (
                <div
                  key={stage.label}
                  className="rounded-lg border border-border/70 bg-card/60 p-3 flex flex-col justify-between gap-2"
                >
                  <div className="flex items-center justify-between gap-1">
                    <span className="text-xs font-medium text-muted-foreground">
                      {idx + 1}. {stage.label}
                    </span>
                    {isFinal ? (
                      <Badge variant="outline" className="border-emerald-500/50 text-emerald-400 text-[10px]">
                        Ready
                      </Badge>
                    ) : null}
                  </div>
                  <div className="text-2xl font-semibold tabular-nums">{stage.count.toLocaleString("en-IN")}</div>
                  <div className="h-2 w-full overflow-hidden rounded-full bg-muted">
                    <div
                      className={
                        isFinal
                          ? colorblindPalette
                            ? "h-full rounded-full bg-sky-500"
                            : "h-full rounded-full bg-emerald-500"
                          : "h-full rounded-full bg-primary/70"
                      }
                      style={{ width: `${pct}%` }}
                    />
                  </div>
                  <p className="text-[11px] leading-snug text-muted-foreground">
                    {stage.dropped > 0 ? `Dropped ${stage.dropped}: ` : ""}
                    {stage.drop_reason}
                  </p>
                </div>
              );
            })}
          </div>
        </CardContent>
      </Card>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <Card>
          <CardHeader className="pb-2">
            <CardTitle className="text-base">Return vs. Worst Dip</CardTitle>
            <CardDescription>
              Higher and further left is better. Click any passing dot to inspect its rules.
            </CardDescription>
          </CardHeader>
          <CardContent>
            <div className="w-full overflow-x-auto">
              <svg
                viewBox="0 0 420 220"
                className="w-full min-w-[300px] h-52"
                role="img"
                aria-label="Strategy return versus maximum drawdown scatter chart"
              >
                <line x1="46" y1="184" x2="400" y2="184" stroke="currentColor" strokeOpacity="0.2" />
                <line x1="46" y1="20" x2="46" y2="184" stroke="currentColor" strokeOpacity="0.2" />
                <text x="220" y="210" textAnchor="middle" fill="currentColor" fillOpacity="0.6" fontSize="10">
                  Worst Historical Dip (%)
                </text>
                <text
                  x="14"
                  y="102"
                  textAnchor="middle"
                  fill="currentColor"
                  fillOpacity="0.6"
                  fontSize="10"
                  transform="rotate(-90 14 102)"
                >
                  Annualized Return (%)
                </text>
                {scatterPoints.map((pt) => {
                  const cx = 56 + (pt.max_dd_bps / maxDd) * 324;
                  const cy = 176 - (pt.return_bps / maxRet) * 144;
                  const fill = pointColor(pt.status, colorblindPalette);
                  const clickable = Boolean(pt.strategy_id && onSelectStrategy);
                  return (
                    <g
                      key={pt.label}
                      className={clickable ? "cursor-pointer" : ""}
                      onClick={() => {
                        if (pt.strategy_id && onSelectStrategy) {
                          onSelectStrategy(pt.strategy_id);
                        }
                      }}
                    >
                      <circle cx={cx} cy={cy} r={pt.status === "FAIL" ? 5 : 7} fill={fill} fillOpacity="0.9" />
                      {pt.status !== "FAIL" ? (
                        <text
                          x={cx + 9}
                          y={cy + 3}
                          fill="currentColor"
                          fillOpacity="0.85"
                          fontSize="9"
                        >
                          {pt.label}
                        </text>
                      ) : null}
                      <title>
                        {`${pt.label} (${pt.broker}) · Return ${formatBpsPct(pt.return_bps)} · Worst dip ${formatBpsPct(pt.max_dd_bps)}`}
                      </title>
                    </g>
                  );
                })}
              </svg>
            </div>
            <div className="mt-2 flex flex-wrap gap-3 text-xs text-muted-foreground">
              <span className="inline-flex items-center gap-1.5">
                <span
                  className="h-2.5 w-2.5 rounded-full"
                  style={{ backgroundColor: pointColor("SHADOW", colorblindPalette) }}
                />
                In Paper Trading
              </span>
              <span className="inline-flex items-center gap-1.5">
                <span
                  className="h-2.5 w-2.5 rounded-full"
                  style={{ backgroundColor: pointColor("PASS", colorblindPalette) }}
                />
                Paper-Ready Winner
              </span>
              <span className="inline-flex items-center gap-1.5">
                <span
                  className="h-2.5 w-2.5 rounded-full"
                  style={{ backgroundColor: pointColor("FAIL", colorblindPalette) }}
                />
                Filtered Out
              </span>
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-2">
            <div className="flex items-center justify-between gap-2">
              <div>
                <CardTitle className="text-base">Market Coverage Map</CardTitle>
                <CardDescription>
                  Shows which broker segments and rule styles have been explored so effort is never wasted.
                </CardDescription>
              </div>
              {onOpenCoverageMap ? (
                <button
                  type="button"
                  onClick={onOpenCoverageMap}
                  className="text-xs font-medium text-primary hover:underline shrink-0"
                >
                  Open full map
                </button>
              ) : null}
            </div>
          </CardHeader>
          <CardContent>
            <div className="space-y-2 overflow-x-auto">
              {groupedRows.map(([segmentLabel, rowCells]) => (
                <div key={segmentLabel} className="grid grid-cols-[120px_1fr] items-center gap-2 min-w-[360px]">
                  <div className="text-xs font-medium text-muted-foreground truncate">{segmentLabel}</div>
                  <div className="grid grid-cols-5 gap-1.5">
                    {rowCells.map((cell) => (
                      <button
                        type="button"
                        key={`${cell.segment_label}-${cell.family_label}`}
                        onClick={onOpenCoverageMap}
                        className={`rounded border px-1.5 py-1.5 text-left transition hover:opacity-90 ${cellClasses(
                          cell.status,
                          colorblindPalette,
                        )}`}
                        title={`${cell.segment_label} · ${cell.family_label}: ${cell.summary} (${cell.trials} checks)`}
                      >
                        <div className="text-[10px] font-medium truncate">{cell.family_label}</div>
                        <div className="text-[10px] opacity-80 tabular-nums">{cell.trials}</div>
                      </button>
                    ))}
                  </div>
                </div>
              ))}
            </div>
          </CardContent>
        </Card>
      </div>
    </div>
  );
}
