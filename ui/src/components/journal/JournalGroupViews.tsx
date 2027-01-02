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
import { formatSignedPaise, humanRegime, humanStrategy, pnlColor } from "./journalFormatters";

export interface BrokerScorecardView {
  broker: string;
  segment: string;
  live_funds_paise: number;
  trades: number;
  conviction_bps: number;
  fees_paise: number;
  slip_bps: number;
  rate_limit: string;
  tax_bucket: string;
}

export interface SymbolBreakdownView {
  symbol: string;
  broker: string;
  long_paise: number;
  short_paise: number;
  slip_bps: number;
  short_margin: string;
  total_paise: number;
}

export interface MoodBreakdownView {
  mood: string;
  trades: number;
  win_rate_bps: number;
  net_paise: number;
}

export interface StrategyRowView {
  strategy_id: string;
  trade_count: number;
  win_rate_bps: number;
  net_pnl_paise: number;
  total_fees_paise: number;
  total_slippage_paise: number;
}

export interface JournalGroupViewsProps {
  brokers: BrokerScorecardView[];
  symbols: SymbolBreakdownView[];
  moods: MoodBreakdownView[];
  strategies: StrategyRowView[];
}

/**
 * Covers Paper screens 08.8 (By Broker), 08.9 (By Strategy), 08.10 (By Symbol & Direction),
 * and 08.15 (By Market Mood & Hour).
 */
export function JournalGroupViews({
  brokers,
  symbols,
  moods,
  strategies,
}: JournalGroupViewsProps) {
  return (
    <div className="space-y-4" data-testid="journal-group-views">
      <div className="grid gap-3 md:grid-cols-3">
        {brokers.map((b) => (
          <Card key={b.broker}>
            <CardHeader className="pb-2">
              <div className="flex items-center justify-between">
                <CardTitle className="text-sm font-semibold">{b.broker}</CardTitle>
                <Badge variant="outline">{b.segment}</Badge>
              </div>
              <CardDescription>{b.tax_bucket}</CardDescription>
            </CardHeader>
            <CardContent className="space-y-1.5 text-xs">
              <div className="flex justify-between">
                <span className="text-muted-foreground">Live Funds</span>
                <span className="font-mono font-medium">
                  {formatPaiseCompactInr(b.live_funds_paise)}
                </span>
              </div>
              <div className="flex justify-between">
                <span className="text-muted-foreground">Trades / Confidence</span>
                <span className="font-mono">
                  {b.trades} · {formatBpsPct(b.conviction_bps)}
                </span>
              </div>
              <div className="flex justify-between">
                <span className="text-muted-foreground">Fees / Slippage</span>
                <span className="font-mono">
                  {formatPaiseCompactInr(b.fees_paise)} · {formatBpsPct(b.slip_bps)}
                </span>
              </div>
              <div className="flex justify-between">
                <span className="text-muted-foreground">Rate Cap Usage</span>
                <span className="font-mono">{b.rate_limit}</span>
              </div>
            </CardContent>
          </Card>
        ))}
      </div>

      <div className="grid gap-4 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle className="text-base">By Strategy</CardTitle>
            <CardDescription>Net profit after fees and slippage per automated playbook.</CardDescription>
          </CardHeader>
          <CardContent>
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Strategy</TableHead>
                  <TableHead>Trades</TableHead>
                  <TableHead>Win Rate</TableHead>
                  <TableHead>Fees</TableHead>
                  <TableHead className="text-right">Net Profit</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {strategies.map((s) => (
                  <TableRow key={s.strategy_id}>
                    <TableCell className="text-xs font-medium">
                      {humanStrategy(s.strategy_id)}
                    </TableCell>
                    <TableCell className="font-mono text-xs">{s.trade_count}</TableCell>
                    <TableCell className="font-mono text-xs">
                      {formatBpsPct(s.win_rate_bps)}
                    </TableCell>
                    <TableCell className="font-mono text-xs text-muted-foreground">
                      {formatPaiseInr(s.total_fees_paise)}
                    </TableCell>
                    <TableCell
                      className="text-right font-mono text-xs font-semibold"
                      style={{ color: pnlColor(s.net_pnl_paise) }}
                    >
                      {formatSignedPaise(s.net_pnl_paise)}
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle className="text-base">By Market Mood</CardTitle>
            <CardDescription>Performance grouped by prevailing intraday market condition.</CardDescription>
          </CardHeader>
          <CardContent>
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Market Mood</TableHead>
                  <TableHead>Trades</TableHead>
                  <TableHead>Win Rate</TableHead>
                  <TableHead className="text-right">Net Profit</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {moods.map((m) => (
                  <TableRow key={m.mood}>
                    <TableCell className="text-xs font-medium">{humanRegime(m.mood)}</TableCell>
                    <TableCell className="font-mono text-xs">{m.trades}</TableCell>
                    <TableCell className="font-mono text-xs">
                      {formatBpsPct(m.win_rate_bps)}
                    </TableCell>
                    <TableCell
                      className="text-right font-mono text-xs font-semibold"
                      style={{ color: pnlColor(m.net_paise) }}
                    >
                      {formatSignedPaise(m.net_paise, true)}
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </CardContent>
        </Card>
      </div>

      <Card>
        <CardHeader>
          <CardTitle className="text-base">By Symbol &amp; Direction (Same-Day Only)</CardTitle>
          <CardDescription>Long vs short intraday split, slippage, and margin cushion rules.</CardDescription>
        </CardHeader>
        <CardContent>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Symbol</TableHead>
                <TableHead>Broker</TableHead>
                <TableHead>Long P&amp;L</TableHead>
                <TableHead>Short P&amp;L</TableHead>
                <TableHead>Margin Rule</TableHead>
                <TableHead className="text-right">Total</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {symbols.map((s) => (
                <TableRow key={s.symbol}>
                  <TableCell className="font-mono text-xs font-semibold">{s.symbol}</TableCell>
                  <TableCell className="text-xs">{s.broker}</TableCell>
                  <TableCell className="font-mono text-xs" style={{ color: pnlColor(s.long_paise) }}>
                    {formatSignedPaise(s.long_paise, true)}
                  </TableCell>
                  <TableCell className="font-mono text-xs" style={{ color: pnlColor(s.short_paise) }}>
                    {formatSignedPaise(s.short_paise, true)}
                  </TableCell>
                  <TableCell className="text-[11px] text-muted-foreground">{s.short_margin}</TableCell>
                  <TableCell
                    className="text-right font-mono text-xs font-semibold"
                    style={{ color: pnlColor(s.total_paise) }}
                  >
                    {formatSignedPaise(s.total_paise, true)}
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </CardContent>
      </Card>
    </div>
  );
}
