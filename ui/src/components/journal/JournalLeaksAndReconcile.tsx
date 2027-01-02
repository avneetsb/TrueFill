import { AlertTriangle, RefreshCw, ShieldCheck } from "lucide-react";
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
import { formatPaiseCompactInr, formatPaiseInr } from "@/lib/api";
import { formatSignedPaise, pnlColor } from "./journalFormatters";

export interface JournalLeaksData {
  timing_leaks_paise: number;
  timing_leaks_count: number;
  if_followed_plan_paise: number;
  slippage_spikes_count: number;
  max_statement_diff_paise: number;
  open_mcx_count: number;
  plan_bridge: Array<{ label: string; paise: number }>;
  statement_diffs: Array<{
    broker: string;
    symbol: string;
    trade_id: string;
    truefill_net_paise: number;
    broker_note_net_paise: number;
    diff_paise: number;
    likely_cause: string;
  }>;
  exceptions: Array<{
    kind: string;
    title: string;
    score: string;
    delta_paise: number;
    detail: string;
  }>;
}

export interface JournalLeaksAndReconcileProps {
  data: JournalLeaksData;
  onResync?: () => void;
  onInspectDiff?: (tradeId: string) => void;
}

/**
 * Covers Paper screen 08.2 (Leaks, Exceptions & Broker Contract-Note Reconciliation).
 */
export function JournalLeaksAndReconcile({
  data,
  onResync,
  onInspectDiff,
}: JournalLeaksAndReconcileProps) {
  return (
    <div className="space-y-4" data-testid="journal-leaks-reconcile">
      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
        <Card>
          <CardContent className="p-3.5">
            <div className="text-[11px] text-muted-foreground">Timing Leaks Cost</div>
            <div
              className="mt-1 font-mono text-lg font-semibold"
              style={{ color: "var(--color-loss)" }}
            >
              −{formatPaiseCompactInr(data.timing_leaks_paise)}
            </div>
            <div className="text-[11px] text-muted-foreground">
              {data.timing_leaks_count} flagged trades
            </div>
          </CardContent>
        </Card>
        <Card>
          <CardContent className="p-3.5">
            <div className="text-[11px] text-muted-foreground">If Followed Plan</div>
            <div
              className="mt-1 font-mono text-lg font-semibold"
              style={{ color: "var(--color-profit)" }}
            >
              {formatPaiseCompactInr(data.if_followed_plan_paise)}
            </div>
            <div className="text-[11px] text-muted-foreground">Estimated disciplined result</div>
          </CardContent>
        </Card>
        <Card>
          <CardContent className="p-3.5">
            <div className="text-[11px] text-muted-foreground">Largest Statement Diff</div>
            <div className="mt-1 font-mono text-lg font-semibold">
              {formatPaiseInr(data.max_statement_diff_paise)}
            </div>
            <div className="text-[11px] text-muted-foreground">
              Diffs over ₹1.00 highlighted for review
            </div>
          </CardContent>
        </Card>
        <Card>
          <CardContent className="p-3.5">
            <div className="text-[11px] text-muted-foreground">Evening Commodities Open</div>
            <div className="mt-1 font-mono text-lg font-semibold">{data.open_mcx_count}</div>
            <div className="text-[11px] text-muted-foreground">
              {data.slippage_spikes_count} slippage spike alert
            </div>
          </CardContent>
        </Card>
      </div>

      <Card>
        <CardHeader>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <CardTitle className="flex items-center gap-2 text-base">
                <ShieldCheck className="h-4 w-4" />
                Broker Contract-Note Check
              </CardTitle>
              <CardDescription>
                Line-by-line comparison between TrueFill integer ledger and broker statements.
              </CardDescription>
            </div>
            <Button size="sm" variant="outline" onClick={onResync}>
              <RefreshCw className="mr-1.5 h-3.5 w-3.5" /> Re-check Statements
            </Button>
          </div>
        </CardHeader>
        <CardContent>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Trade</TableHead>
                <TableHead>Broker</TableHead>
                <TableHead>TrueFill Net</TableHead>
                <TableHead>Statement Net</TableHead>
                <TableHead>Difference</TableHead>
                <TableHead>Likely Cause</TableHead>
                <TableHead className="text-right">Action</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {data.statement_diffs.map((d) => (
                <TableRow key={d.trade_id}>
                  <TableCell className="font-mono text-xs font-medium">
                    {d.trade_id} · {d.symbol}
                  </TableCell>
                  <TableCell className="text-xs">{d.broker}</TableCell>
                  <TableCell className="font-mono text-xs">
                    {formatPaiseInr(d.truefill_net_paise)}
                  </TableCell>
                  <TableCell className="font-mono text-xs">
                    {formatPaiseInr(d.broker_note_net_paise)}
                  </TableCell>
                  <TableCell>
                    <Badge variant={Math.abs(d.diff_paise) > 100 ? "warning" : "success"}>
                      {formatPaiseInr(d.diff_paise)}
                    </Badge>
                  </TableCell>
                  <TableCell className="text-xs text-muted-foreground">{d.likely_cause}</TableCell>
                  <TableCell className="text-right">
                    <Button size="sm" variant="ghost" onClick={() => onInspectDiff?.(d.trade_id)}>
                      Inspect
                    </Button>
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </CardContent>
      </Card>

      <div className="grid gap-3 md:grid-cols-3">
        {data.exceptions.map((ex) => (
          <Card key={ex.title}>
            <CardHeader className="pb-2">
              <div className="flex items-center justify-between gap-2">
                <CardTitle className="flex items-center gap-1.5 text-sm">
                  <AlertTriangle className="h-4 w-4 text-amber-400" />
                  {ex.title}
                </CardTitle>
              </div>
              <CardDescription>{ex.score}</CardDescription>
            </CardHeader>
            <CardContent className="space-y-2 text-xs">
              <div className="font-mono font-semibold" style={{ color: pnlColor(ex.delta_paise) }}>
                {formatSignedPaise(ex.delta_paise)}
              </div>
              <p className="text-muted-foreground">{ex.detail}</p>
            </CardContent>
          </Card>
        ))}
      </div>
    </div>
  );
}
