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
import { formatBpsPct, formatPaiseCompactInr, formatPaiseInr } from "@/lib/api";
import {
  LOSS_COLOR,
  PROFIT_COLOR,
  formatSignedPaise,
  humanBroker,
  pnlColor,
} from "./journalFormatters";

export interface RollupRowView {
  period_key: string;
  group_by_val: string;
  trade_count: number;
  win_rate_bps: number;
  gross_pnl_paise: number;
  total_fees_paise: number;
  total_slippage_paise: number;
  net_pnl_paise: number;
}

export interface MonthlyMatrixCell {
  month: string;
  net_paise: number;
  win_rate_bps: number;
  note: string;
}

export interface JournalPeriodViewsProps {
  period: "daily" | "weekly" | "monthly" | "yearly";
  calendarMode: "fy" | "cal";
  rollups: RollupRowView[];
  monthlyMatrix: MonthlyMatrixCell[];
  itemizedWaterfall: Array<{ label: string; paise: number }>;
  storageFooter: string;
}

/**
 * Covers Paper screens 08.1 (Overview), 08.5 (Daily), 08.6 (Weekly), and 08.7 (Monthly / FY / Calendar).
 */
export function JournalPeriodViews({
  period,
  calendarMode,
  rollups,
  monthlyMatrix,
  itemizedWaterfall,
  storageFooter,
}: JournalPeriodViewsProps) {
  const maxAbs = itemizedWaterfall.reduce((m, r) => Math.max(m, Math.abs(r.paise)), 1);

  return (
    <div className="space-y-4" data-testid="journal-period-views">
      <div className="grid gap-4 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle className="text-base">
              {period === "daily"
                ? "Daily Trading Results"
                : period === "weekly"
                  ? "Weekly Summary"
                  : period === "monthly"
                    ? "Monthly Summary"
                    : calendarMode === "fy"
                      ? "Financial Year Summary (Apr–Mar)"
                      : "Calendar Year Summary (Jan–Dec)"}
            </CardTitle>
            <CardDescription>
              Gross profit, exact fees, slippage, and settled net profit in rupees.
            </CardDescription>
          </CardHeader>
          <CardContent>
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Period</TableHead>
                  <TableHead>Group</TableHead>
                  <TableHead>Trades</TableHead>
                  <TableHead>Win Rate</TableHead>
                  <TableHead>Fees</TableHead>
                  <TableHead className="text-right">Net Profit</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {rollups.map((r) => (
                  <TableRow key={`${r.period_key}-${r.group_by_val}`}>
                    <TableCell className="font-mono text-xs">{r.period_key}</TableCell>
                    <TableCell className="text-xs">{humanBroker(r.group_by_val)}</TableCell>
                    <TableCell className="font-mono text-xs">{r.trade_count}</TableCell>
                    <TableCell className="font-mono text-xs">
                      {formatBpsPct(r.win_rate_bps)}
                    </TableCell>
                    <TableCell className="font-mono text-xs text-muted-foreground">
                      {formatPaiseInr(r.total_fees_paise)}
                    </TableCell>
                    <TableCell
                      className="text-right font-mono text-xs font-semibold"
                      style={{ color: pnlColor(r.net_pnl_paise) }}
                    >
                      {formatSignedPaise(r.net_pnl_paise)}
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle className="text-base">Where Every Rupee Went</CardTitle>
            <CardDescription>
              Aggregate fee and slippage breakdown from gross profit to net take-home.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-2">
            {itemizedWaterfall.map((item) => {
              const pct = Math.min(100, Math.max(4, Math.round((Math.abs(item.paise) * 100) / maxAbs)));
              return (
                <div key={item.label} className="space-y-1">
                  <div className="flex items-center justify-between text-xs">
                    <span>{item.label}</span>
                    <span className="font-mono font-medium" style={{ color: pnlColor(item.paise) }}>
                      {formatSignedPaise(item.paise)}
                    </span>
                  </div>
                  <div className="h-2 w-full overflow-hidden rounded-full bg-muted">
                    <div
                      className="h-full rounded-full"
                      style={{
                        width: `${pct}%`,
                        backgroundColor: item.paise >= 0 ? PROFIT_COLOR : LOSS_COLOR,
                      }}
                    />
                  </div>
                </div>
              );
            })}
          </CardContent>
        </Card>
      </div>

      <Card>
        <CardHeader>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <CardTitle className="text-base">
                Month-by-Month Matrix ({calendarMode === "fy" ? "Apr–Mar" : "Jan–Dec"})
              </CardTitle>
              <CardDescription>
                Quick scan of winning months, win rate, and key market context.
              </CardDescription>
            </div>
            <Badge variant="outline" className="text-[11px]">
              {storageFooter}
            </Badge>
          </div>
        </CardHeader>
        <CardContent>
          <div className="grid gap-2.5 sm:grid-cols-2 md:grid-cols-5">
            {monthlyMatrix.map((m) => (
              <div key={m.month} className="rounded-lg border p-3">
                <div className="text-[11px] font-medium text-muted-foreground">{m.month}</div>
                <div
                  className="mt-1 font-mono text-sm font-semibold"
                  style={{ color: pnlColor(m.net_paise) }}
                >
                  {formatPaiseCompactInr(m.net_paise)}
                </div>
                <div className="mt-0.5 text-[11px] text-muted-foreground">
                  {formatBpsPct(m.win_rate_bps)} win · {m.note}
                </div>
              </div>
            ))}
          </div>
        </CardContent>
      </Card>
    </div>
  );
}
