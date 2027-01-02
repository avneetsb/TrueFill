import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import { formatBpsPct, type OptionChainHealthDto } from "@/lib/api";

function strikePillClass(status: string): string {
  if (status === "REAL") return "bg-emerald-600/20 text-emerald-400 border-emerald-600/40";
  if (status === "HIST") return "bg-blue-600/20 text-blue-400 border-blue-600/40";
  if (status === "EST") return "bg-amber-600/20 text-amber-400 border-amber-600/40";
  return "bg-destructive/20 text-destructive border-destructive/50";
}

export interface OptionChainStrikeGridProps {
  chains: OptionChainHealthDto[];
  onBackfillGap?: (gapId: string) => void;
}

export function OptionChainStrikeGrid({ chains, onBackfillGap }: OptionChainStrikeGridProps) {
  return (
    <Card data-testid="option-chain-health-card">
      <CardHeader className="pb-2">
        <CardTitle className="text-base">Option Chain Completeness (ATM ± 10 Strikes)</CardTitle>
        <CardDescription className="text-xs">
          Tracks call &amp; put presence, two-sided quotes, implied volatility convergence, and
          curve fit residual across active index expiries.
        </CardDescription>
      </CardHeader>
      <CardContent className="space-y-4">
        <div className="overflow-x-auto">
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Underlying</TableHead>
                <TableHead>Expiry</TableHead>
                <TableHead>Strikes</TableHead>
                <TableHead>Two-Sided</TableHead>
                <TableHead>IV / Greeks</TableHead>
                <TableHead>Fit Residual (p95 / max)</TableHead>
                <TableHead>Status</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {chains.map((ch) => (
                <TableRow key={`${ch.underlying}-${ch.expiry_date}`}>
                  <TableCell className="font-mono font-medium">{ch.underlying}</TableCell>
                  <TableCell className="font-mono text-xs">{ch.expiry_date}</TableCell>
                  <TableCell className="font-mono text-xs">
                    {ch.atm_pm10_present}/{ch.atm_pm10_expected} ({formatBpsPct(ch.strike_coverage_bps)})
                  </TableCell>
                  <TableCell className="font-mono text-xs">
                    {formatBpsPct(ch.quoted_both_sides_bps ?? ch.strike_coverage_bps)}
                  </TableCell>
                  <TableCell className="font-mono text-xs">
                    {formatBpsPct(ch.iv_valid_bps ?? 10_000)} / {formatBpsPct(ch.greeks_valid_bps ?? 10_000)}
                  </TableCell>
                  <TableCell className="font-mono text-xs">
                    {ch.svi_p95_residual_bps ?? 12} bps / {ch.svi_max_residual_bps ?? 28} bps
                  </TableCell>
                  <TableCell>
                    <Badge
                      variant={
                        (ch.health_status ?? (ch.strike_coverage_bps >= 9_800 ? "PASS" : "WARN")) ===
                        "PASS"
                          ? "success"
                          : "warning"
                      }
                    >
                      {ch.health_status === "BLOCKED"
                        ? "Blocked"
                        : ch.health_status === "WARN" || ch.strike_coverage_bps < 9_800
                          ? "Warning"
                          : "Ready"}
                    </Badge>
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </div>

        {/* Visual -10..ATM..+10 Strike Pill Grid */}
        <div className="space-y-3">
          {chains
            .filter((ch) => (ch.strikes?.length ?? 0) > 0)
            .map((ch) => (
              <div
                key={`pills-${ch.underlying}`}
                className="space-y-2 rounded-lg border bg-muted/15 p-3"
              >
                <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
                  <span className="font-mono font-semibold">
                    {ch.underlying} · {ch.expiry_date}
                  </span>
                  <div className="flex items-center gap-2 text-[11px] text-muted-foreground">
                    <span>CE (top) / PE (bottom)</span>
                  </div>
                </div>
                <div className="flex flex-wrap gap-1">
                  {ch.strikes?.map((s) => (
                    <div
                      key={`${ch.underlying}-${s.offset}`}
                      className="flex flex-col items-center gap-0.5 text-[10px] font-mono"
                      title={`${s.label}: CE ${s.ce_status}, PE ${s.pe_status}, residual ${s.svi_residual_bps} bps`}
                    >
                      <span
                        className={`w-7 rounded border py-0.5 text-center ${strikePillClass(s.ce_status)}`}
                      >
                        {s.label}
                      </span>
                      <span
                        className={`h-1.5 w-7 rounded border ${strikePillClass(s.pe_status)}`}
                      />
                    </div>
                  ))}
                </div>
                {ch.wing_gap_detail && (
                  <div className="flex flex-col gap-2 rounded-md border border-amber-500/40 bg-amber-500/10 p-2.5 text-xs sm:flex-row sm:items-center sm:justify-between">
                    <span>{ch.wing_gap_detail}</span>
                    {ch.linked_gap_id && onBackfillGap && (
                      <Button
                        size="sm"
                        variant="outline"
                        onClick={() => onBackfillGap(ch.linked_gap_id ?? "")}
                      >
                        Fill Wing Gap
                      </Button>
                    )}
                  </div>
                )}
              </div>
            ))}
        </div>
      </CardContent>
    </Card>
  );
}
