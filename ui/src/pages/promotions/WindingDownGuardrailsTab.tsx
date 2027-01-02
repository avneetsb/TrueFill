import { AlertTriangle, Clock, PauseOctagon, ShieldAlert } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import type { GovMatrixCellDto } from "@/lib/api";
import { cellKey, formatBpsPct, formatPaiseToInr, plainStageLabel } from "./types";

interface WindingDownGuardrailsTabProps {
  cells: GovMatrixCellDto[];
  onBrake: (cell: GovMatrixCellDto, targetStage: "DRAIN_ONLY" | "RETIRED") => void;
}

function EquityCurveSvg({ points }: { points: number[] }) {
  const safePoints = points.length >= 2 ? points : [0, 0];
  const min = Math.min(...safePoints);
  const max = Math.max(...safePoints);
  const span = Math.max(max - min, 1);
  const width = 320;
  const height = 84;
  const coords = safePoints
    .map((val, idx) => {
      const x = (idx / (safePoints.length - 1)) * width;
      const y = height - 8 - ((val - min) / span) * (height - 16);
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(" ");

  return (
    <svg
      viewBox={`0 0 ${width} ${height}`}
      className="h-20 w-full rounded-md border border-border/50 bg-background/60 p-1"
      aria-label="Last 30 closed trades equity curve"
    >
      <polyline
        fill="none"
        stroke="#f59e0b"
        strokeWidth="2"
        strokeLinejoin="round"
        points={coords}
      />
    </svg>
  );
}

/**
 * Paper `10.2` — Watchlist & Winding Down Guardrails with 30-trade equity curve and 2×2 trip cards.
 */
export function WindingDownGuardrailsTab({
  cells,
  onBrake,
}: WindingDownGuardrailsTabProps) {
  if (cells.length === 0) {
    return (
      <Card className="border-dashed border-border/70">
        <CardContent className="flex flex-col items-center justify-center py-10 text-center">
          <ShieldAlert className="h-8 w-8 text-emerald-400/80" />
          <p className="mt-2 text-sm font-medium">All live strategies are inside safety limits</p>
          <p className="mt-1 text-xs text-muted-foreground">
            Any strategy hitting a dip, cost drift, or losing streak moves here automatically and
            halves capital to protect your account.
          </p>
        </CardContent>
      </Card>
    );
  }

  return (
    <div className="space-y-4">
      {cells.map((cell) => {
        const elapsed = cell.wind_down_elapsed_secs ?? 0;
        const deadline = Math.max(cell.wind_down_deadline_secs, 1);
        const remaining = Math.max(deadline - elapsed, 0);
        const minsLeft = Math.ceil(remaining / 60);
        const pctElapsed = Math.min(100, Math.round((elapsed / deadline) * 100));

        return (
          <Card key={cellKey(cell)} className="border-amber-500/40 bg-card/85">
            <CardHeader className="pb-2">
              <div className="flex flex-wrap items-start justify-between gap-2">
                <div>
                  <div className="flex items-center gap-2">
                    <CardTitle className="text-base">{cell.strategy_name}</CardTitle>
                    <Badge variant={cell.stage === "DRAIN_ONLY" ? "destructive" : "secondary"}>
                      {plainStageLabel(cell.stage)}
                    </Badge>
                    {cell.stage === "PROBATION" ? (
                      <Badge variant="outline" className="text-amber-300">
                        Auto-Halved (50% Cap)
                      </Badge>
                    ) : null}
                  </div>
                  <CardDescription>
                    {cell.broker_label} · Cap {formatPaiseToInr(cell.capital_cap_paise)} ·{" "}
                    {cell.open_positions_count} open position(s)
                  </CardDescription>
                </div>
                <div className="flex items-center gap-2">
                  {cell.stage !== "DRAIN_ONLY" ? (
                    <Button
                      variant="destructive"
                      size="sm"
                      onClick={() => onBrake(cell, "DRAIN_ONLY")}
                    >
                      <PauseOctagon className="mr-1.5 h-3.5 w-3.5" />
                      Wind Down Now
                    </Button>
                  ) : null}
                  <Button
                    variant="outline"
                    size="sm"
                    onClick={() => onBrake(cell, "RETIRED")}
                  >
                    Retire Strategy
                  </Button>
                </div>
              </div>
            </CardHeader>

            <CardContent className="space-y-3">
              {cell.stage === "DRAIN_ONLY" ? (
                <div className="space-y-1 rounded-md border border-red-500/30 bg-red-500/10 p-2.5 text-xs">
                  <div className="flex items-center justify-between text-red-200">
                    <span className="flex items-center gap-1.5 font-medium">
                      <Clock className="h-3.5 w-3.5" />
                      New entries blocked — winding down safely
                    </span>
                    <span className="tabular-nums">{minsLeft} min left</span>
                  </div>
                  <div className="h-1.5 w-full overflow-hidden rounded-full bg-red-950/60">
                    <div
                      className="h-full rounded-full bg-red-500"
                      style={{ width: `${pctElapsed}%` }}
                    />
                  </div>
                </div>
              ) : null}

              <EquityCurveSvg points={cell.equity_curve_30_paise} />

              <div className="grid grid-cols-2 gap-2 md:grid-cols-4">
                <div className="rounded-md border border-border/60 bg-background/60 p-2.5 text-xs">
                  <div className="text-muted-foreground">Drift Score</div>
                  <div className="mt-0.5 text-sm font-semibold tabular-nums">
                    {(cell.cusum_s_t_milli / 1000).toFixed(2)}
                  </div>
                </div>
                <div className="rounded-md border border-border/60 bg-background/60 p-2.5 text-xs">
                  <div className="text-muted-foreground">Fill Cost Drift</div>
                  <div className="mt-0.5 text-sm font-semibold tabular-nums">
                    {cell.slippage_drift_bps} bps
                  </div>
                </div>
                <div className="rounded-md border border-border/60 bg-background/60 p-2.5 text-xs">
                  <div className="text-muted-foreground">Losing Streak</div>
                  <div className="mt-0.5 text-sm font-semibold tabular-nums">
                    {cell.losing_streak} trades
                  </div>
                </div>
                <div className="rounded-md border border-border/60 bg-background/60 p-2.5 text-xs">
                  <div className="text-muted-foreground">Dip From Peak</div>
                  <div className="mt-0.5 flex items-center gap-1 text-sm font-semibold tabular-nums text-amber-300">
                    <AlertTriangle className="h-3.5 w-3.5" />
                    {formatBpsPct(cell.dip_from_peak_bps)}
                  </div>
                </div>
              </div>
            </CardContent>
          </Card>
        );
      })}
    </div>
  );
}
