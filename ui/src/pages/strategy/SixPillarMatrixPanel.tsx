import { CheckCircle2, ShieldCheck, XCircle } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import { formatBpsPct, formatPaiseInr } from "@/lib/api";
import type { SixPillarMatrix } from "@/pages/strategy/types";

export interface SixPillarMatrixPanelProps {
  matrix: SixPillarMatrix;
  colorblindPalette?: boolean;
}

export function SixPillarMatrixPanel({
  matrix,
  colorblindPalette = false,
}: SixPillarMatrixPanelProps) {
  return (
    <div className="space-y-4">
      <Card>
        <CardHeader className="pb-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <CardTitle className="text-base inline-flex items-center gap-2">
                <ShieldCheck className="h-4 w-4 text-emerald-400" />
                6-Pillar Anti-Overfitting Scorecard
              </CardTitle>
              <CardDescription>
                Evaluated on {matrix.reference_strategy_title} with{" "}
                {matrix.bootstrap_resamples.toLocaleString("en-IN")} losing-streak replays.
              </CardDescription>
            </div>
            <Badge
              variant="outline"
              className={
                matrix.all_passed
                  ? colorblindPalette
                    ? "border-sky-500/50 text-sky-300"
                    : "border-emerald-500/50 text-emerald-400"
                  : "border-rose-500/50 text-rose-400"
              }
            >
              {matrix.all_passed ? "All 6 Pillars Passed" : "Blocked by Safety Gate"}
            </Badge>
          </div>
        </CardHeader>
        <CardContent>
          <div className="grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-3">
            {matrix.pillars.map((p) => (
              <div
                key={p.pillar}
                className="rounded-lg border border-border/70 bg-muted/20 p-3 flex flex-col justify-between gap-2"
              >
                <div className="flex items-start justify-between gap-2">
                  <div>
                    <div className="text-[11px] uppercase tracking-wide text-muted-foreground">
                      Pillar {p.pillar}
                    </div>
                    <div className="text-sm font-semibold">{p.name}</div>
                  </div>
                  {p.passed ? (
                    <CheckCircle2
                      className={`h-4 w-4 shrink-0 ${
                        colorblindPalette ? "text-sky-400" : "text-emerald-400"
                      }`}
                    />
                  ) : (
                    <XCircle className="h-4 w-4 shrink-0 text-rose-400" />
                  )}
                </div>
                <p className="text-xs text-muted-foreground">{p.plain_description}</p>
                <div className="flex items-center justify-between text-xs pt-1 border-t border-border/50">
                  <span className="font-semibold tabular-nums">{p.observed_label}</span>
                  <span className="text-muted-foreground">Bar: {p.threshold_label}</span>
                </div>
              </div>
            ))}
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="text-base">Execution Cost &amp; Delay Stress Matrix</CardTitle>
          <CardDescription>
            Tests how net profit holds up when spreads widen, broker replies slow down, and partial fills occur.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <div className="overflow-x-auto rounded-md border border-border/60">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Cost Multiplier</TableHead>
                  <TableHead className="text-right">Extra Delay</TableHead>
                  <TableHead className="text-right">Risk-Adjusted</TableHead>
                  <TableHead className="text-right">Net P&amp;L</TableHead>
                  <TableHead className="text-right">Worst Dip</TableHead>
                  <TableHead className="text-right">Fill Ratio</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {matrix.stress_tiers.map((tier) => (
                  <TableRow key={tier.multiplier_label}>
                    <TableCell className="font-medium text-xs">{tier.multiplier_label} costs</TableCell>
                    <TableCell className="text-right text-xs tabular-nums">+{tier.rtt_ms} ms</TableCell>
                    <TableCell className="text-right text-xs tabular-nums">
                      {(tier.sharpe_bps / 10_000).toFixed(2)}
                    </TableCell>
                    <TableCell className="text-right text-xs tabular-nums">
                      {formatPaiseInr(tier.net_pnl_paise)}
                    </TableCell>
                    <TableCell className="text-right text-xs tabular-nums">
                      {formatBpsPct(tier.max_dd_bps)}
                    </TableCell>
                    <TableCell className="text-right text-xs tabular-nums">
                      {formatBpsPct(tier.fill_ratio_bps)}
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </div>
        </CardContent>
      </Card>
    </div>
  );
}
