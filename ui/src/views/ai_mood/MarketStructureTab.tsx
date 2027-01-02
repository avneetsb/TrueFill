import { Info, ShieldCheck } from "lucide-react";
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
import {
  formatPaiseInr,
  type CurrentRegimeResp,
  type RegimeAffinityMatrixResp,
  type RegimeAllocationsResp,
} from "./types";

function tagVariant(tag: string): "success" | "secondary" | "warning" | "destructive" {
  const t = tag.toLowerCase();
  if (t.includes("boost") || t.includes("active")) return "success";
  if (t.includes("muted") || t.includes("scaled")) return "warning";
  if (t.includes("block") || t.includes("drain") || t.includes("shock")) return "destructive";
  return "secondary";
}

function cardToneClass(tone: string): string {
  switch (tone) {
    case "profit":
      return "border-emerald-500/30";
    case "warn":
      return "border-amber-500/30";
    case "loss":
      return "border-rose-500/30";
    default:
      return "border-blue-500/30";
  }
}

/**
 * Paper `09.5` — Market Structure, Compatibility Matrix & Portfolio Correlation Cap.
 */
export function MarketStructureTab({
  regime,
  affinity,
  allocations,
}: {
  regime: CurrentRegimeResp;
  affinity: RegimeAffinityMatrixResp;
  allocations: RegimeAllocationsResp;
}) {
  return (
    <div className="space-y-5" data-testid="market-structure-tab">
      {/* 4 Market Structure KPI Cards */}
      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
        {regime.market_structure.map((c) => (
          <Card key={c.label} className={cardToneClass(c.tone)}>
            <CardHeader className="pb-2">
              <div className="flex items-center justify-between gap-2">
                <CardDescription className="text-[11px] font-medium uppercase tracking-wide">
                  {c.label}
                </CardDescription>
                <Badge variant={c.tone === "profit" ? "success" : c.tone === "warn" ? "warning" : c.tone === "loss" ? "destructive" : "secondary"}>
                  {c.badge}
                </Badge>
              </div>
              <CardTitle className="text-xl font-bold tracking-tight">{c.value}</CardTitle>
            </CardHeader>
            <CardContent className="pt-0 text-xs text-muted-foreground">{c.subtext}</CardContent>
          </Card>
        ))}
      </div>

      {/* Strategy × Market Mood Compatibility Matrix */}
      <Card>
        <CardHeader>
          <CardTitle className="text-base">Market Mood Compatibility Matrix</CardTitle>
          <CardDescription>
            Live multipliers applied automatically to the daily Top-20 intraday strategy queue.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Strategy Family</TableHead>
                <TableHead>Steady Trend</TableHead>
                <TableHead>Calm Range</TableHead>
                <TableHead>High Volatility</TableHead>
                <TableHead>Sharp Panic</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {affinity.compatibility_rows.map((row) => (
                <TableRow key={row.strategy_family}>
                  <TableCell className="font-medium">{row.strategy_family}</TableCell>
                  <TableCell>
                    <div className="flex items-center gap-2">
                      <span className="font-mono text-xs tabular-nums">{row.trend_mult.toFixed(2)}×</span>
                      <Badge variant={tagVariant(row.trend_tag)}>{row.trend_tag}</Badge>
                    </div>
                  </TableCell>
                  <TableCell>
                    <div className="flex items-center gap-2">
                      <span className="font-mono text-xs tabular-nums">{row.range_mult.toFixed(2)}×</span>
                      <Badge variant={tagVariant(row.range_tag)}>{row.range_tag}</Badge>
                    </div>
                  </TableCell>
                  <TableCell>
                    <div className="flex items-center gap-2">
                      <span className="font-mono text-xs tabular-nums">{row.high_vol_mult.toFixed(2)}×</span>
                      <Badge variant={tagVariant(row.high_vol_tag)}>{row.high_vol_tag}</Badge>
                    </div>
                  </TableCell>
                  <TableCell>
                    <div className="flex items-center gap-2">
                      <span className="font-mono text-xs tabular-nums">{row.panic_mult.toFixed(2)}×</span>
                      <Badge variant={tagVariant(row.panic_tag)}>{row.panic_tag}</Badge>
                    </div>
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </CardContent>
      </Card>

      {/* Portfolio Allocation & Correlation Cap */}
      <Card>
        <CardHeader>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <CardTitle className="text-base">Portfolio Allocation &amp; Correlation Guard</CardTitle>
              <CardDescription>
                Prevents overlapping bets so live capital stays balanced across market moods.
              </CardDescription>
            </div>
            <div className="flex flex-wrap items-center gap-2 text-xs">
              <Badge variant={allocations.max_pairwise_corr <= allocations.corr_cap ? "success" : "warning"}>
                Max Overlap {allocations.max_pairwise_corr.toFixed(2)} / {allocations.corr_cap.toFixed(2)} Cap
              </Badge>
              <Badge variant="outline">
                Annualized Risk {allocations.portfolio_ann_vol_pct.toFixed(1)}% / {allocations.target_ann_vol_pct.toFixed(0)}% Target
              </Badge>
            </div>
          </div>
        </CardHeader>
        <CardContent className="space-y-4">
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Strategy Sleeve</TableHead>
                <TableHead>Directive</TableHead>
                <TableHead>Cluster</TableHead>
                <TableHead className="text-right">Share</TableHead>
                <TableHead className="text-right">Daily Budget</TableHead>
                <TableHead>Reason</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {allocations.allocations.map((item) => (
                <TableRow key={item.strategy_id}>
                  <TableCell className="font-medium">{item.strategy_label}</TableCell>
                  <TableCell>
                    <Badge variant={tagVariant(item.directive)}>{item.directive}</Badge>
                  </TableCell>
                  <TableCell className="text-xs text-muted-foreground">{item.cluster_id}</TableCell>
                  <TableCell className="text-right font-mono text-xs tabular-nums">
                    {item.weight_pct.toFixed(1)}%
                  </TableCell>
                  <TableCell className="text-right font-mono text-xs tabular-nums">
                    {formatPaiseInr(item.capital_budget_paise)}
                  </TableCell>
                  <TableCell className="text-xs text-muted-foreground">{item.reason}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>

          {/* Underserved Opportunities */}
          {affinity.underserved_regimes.length > 0 && (
            <div className="rounded-lg border bg-muted/30 p-3 space-y-2">
              <div className="flex items-center gap-2 text-xs font-semibold">
                <ShieldCheck className="h-3.5 w-3.5 text-primary" />
                Underserved Market Moods Guiding Overnight Discovery
              </div>
              <div className="grid gap-2 sm:grid-cols-3">
                {affinity.underserved_regimes.map((u) => (
                  <div key={u.mood_label} className="rounded-md border bg-card px-3 py-2 text-xs">
                    <p className="font-medium">{u.mood_label}</p>
                    <p className="text-[11px] text-muted-foreground">
                      Occurs {Math.round(u.frequency * 100)}% of days · Coverage {Math.round(u.coverage * 100)}% · Gap{" "}
                      <span className="font-mono font-semibold text-foreground">
                        {Math.round(u.gap_score * 100)}
                      </span>
                    </p>
                  </div>
                ))}
              </div>
            </div>
          )}

          {/* Plain-English Explainer */}
          <div className="flex items-start gap-2.5 rounded-lg border border-blue-500/30 bg-blue-500/5 px-3.5 py-2.5 text-xs">
            <Info className="mt-0.5 h-4 w-4 shrink-0 text-blue-400" />
            <p className="text-muted-foreground">
              <span className="font-medium text-foreground">Automatic Protection: </span>
              All multipliers use only past confirmed prices and never force extra leverage. If market conditions
              move outside historical bounds, position weights automatically scale down to 25% or less.
            </p>
          </div>
        </CardContent>
      </Card>
    </div>
  );
}
