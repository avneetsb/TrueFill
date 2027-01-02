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
import type { Top20QueueResponse } from "@/pages/strategy/types";

export interface Top20ConvictionQueuePanelProps {
  queue: Top20QueueResponse | null;
  colorblindPalette?: boolean;
}

function statusBadgeClasses(status: string, cb: boolean): string {
  if (status === "ALLOCATED") {
    return cb
      ? "border-sky-500/50 bg-sky-500/15 text-sky-300"
      : "border-emerald-500/50 bg-emerald-500/15 text-emerald-300";
  }
  if (status.includes("SKIP")) {
    return "border-amber-500/50 bg-amber-500/15 text-amber-300";
  }
  return "border-border bg-muted/40 text-muted-foreground";
}

export function Top20ConvictionQueuePanel({
  queue,
  colorblindPalette = false,
}: Top20ConvictionQueuePanelProps) {
  const rows = queue?.rows ?? [];

  return (
    <Card>
      <CardHeader className="pb-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <CardTitle className="text-base">Top-20 Priority Allocation Queue</CardTitle>
            <CardDescription>
              Capital goes strictly to the highest-conviction intraday setups across each broker segment.
            </CardDescription>
          </div>
          <div className="flex flex-wrap gap-2 text-xs">
            <Badge variant="outline">
              Floor: {formatBpsPct(queue?.conviction_floor_bps ?? 6_000)}
            </Badge>
            <Badge variant="outline">
              Qualified: {queue?.above_floor_count ?? rows.length} / {queue?.universe_total ?? 120}
            </Badge>
            <Badge variant="outline">{queue?.product_rule ?? "Intraday MIS only"}</Badge>
          </div>
        </div>
      </CardHeader>
      <CardContent>
        <div className="mb-3 grid grid-cols-1 gap-2 sm:grid-cols-3 text-xs">
          <div className="rounded-md border border-border/60 bg-muted/20 p-2.5">
            <span className="font-semibold">Dhan</span> · Index &amp; Stock F&amp;O only
          </div>
          <div className="rounded-md border border-border/60 bg-muted/20 p-2.5">
            <span className="font-semibold">Zerodha</span> · Cash Equities only
          </div>
          <div className="rounded-md border border-border/60 bg-muted/20 p-2.5">
            <span className="font-semibold">Fyers</span> · MCX Commodities only
          </div>
        </div>

        <div className="overflow-x-auto rounded-md border border-border/60">
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead className="w-14">Rank</TableHead>
                <TableHead>Broker</TableHead>
                <TableHead>Segment</TableHead>
                <TableHead>Symbol</TableHead>
                <TableHead>Strategy</TableHead>
                <TableHead className="text-right">Score</TableHead>
                <TableHead className="text-right">Est. Margin</TableHead>
                <TableHead>Status</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {rows.length === 0 ? (
                <TableRow>
                  <TableCell colSpan={8} className="text-center text-xs text-muted-foreground py-6">
                    No qualifying candidates in the Top-20 queue yet.
                  </TableCell>
                </TableRow>
              ) : (
                rows.map((row) => (
                  <TableRow key={`${row.rank}-${row.symbol}`}>
                    <TableCell className="font-mono text-xs tabular-nums">#{row.rank}</TableCell>
                    <TableCell className="font-medium text-xs">{row.broker}</TableCell>
                    <TableCell className="text-xs text-muted-foreground">{row.segment}</TableCell>
                    <TableCell className="font-mono text-xs">{row.symbol}</TableCell>
                    <TableCell className="text-xs text-muted-foreground">
                      {row.strategy_label ?? "Intraday Setup"}
                    </TableCell>
                    <TableCell className="text-right text-xs tabular-nums font-medium">
                      {formatBpsPct(row.conviction_bps)}
                    </TableCell>
                    <TableCell className="text-right text-xs tabular-nums">
                      {formatPaiseInr(row.est_margin_paise)}
                    </TableCell>
                    <TableCell>
                      <Badge
                        variant="outline"
                        className={`text-[10px] ${statusBadgeClasses(row.status, colorblindPalette)}`}
                      >
                        {row.status.replaceAll("_", " ")}
                      </Badge>
                    </TableCell>
                  </TableRow>
                ))
              )}
            </TableBody>
          </Table>
        </div>
      </CardContent>
    </Card>
  );
}
