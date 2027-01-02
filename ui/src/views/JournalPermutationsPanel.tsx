import { useState } from "react";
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
import { formatPaiseInr } from "@/lib/api";
import { LOSS_COLOR, PROFIT_COLOR } from "@/components/journal/journalFormatters";

export type JournalPeriodMode = "DAILY" | "WEEKLY" | "MONTHLY" | "YEARLY";
export type CalendarYearBasis = "FY" | "CALENDAR";
export type JournalAxis =
  | "BROKER"
  | "STRATEGY"
  | "SYMBOL"
  | "MOOD"
  | "TIME_OF_DAY"
  | "PLAYBOOK";

const AXIS_LABELS: Record<JournalAxis, string> = {
  BROKER: "Broker",
  STRATEGY: "Strategy",
  SYMBOL: "Symbol",
  MOOD: "Market Mood",
  TIME_OF_DAY: "Day & Hour",
  PLAYBOOK: "Playbook",
};

const GROUP_ROWS: Record<
  JournalAxis,
  Array<{ label: string; trades: number; netPnlPaise: number; winRate: string; dragPaise: number }>
> = {
  BROKER: [
    { label: "Zerodha · Stocks", trades: 42, netPnlPaise: 1_840_000, winRate: "64.3%", dragPaise: 42_000 },
    { label: "Dhan · F&O", trades: 58, netPnlPaise: 3_420_000, winRate: "60.3%", dragPaise: 91_000 },
    { label: "Fyers · Commodities", trades: 19, netPnlPaise: 780_000, winRate: "57.9%", dragPaise: 24_000 },
  ],
  STRATEGY: [
    { label: "NIFTY Opening Breakout", trades: 44, netPnlPaise: 2_650_000, winRate: "65.9%", dragPaise: 51_000 },
    { label: "BANKNIFTY Mean Reversion", trades: 39, netPnlPaise: 1_920_000, winRate: "59.0%", dragPaise: 62_000 },
  ],
  SYMBOL: [
    { label: "NIFTY (Same-Day Short)", trades: 31, netPnlPaise: 2_120_000, winRate: "67.7%", dragPaise: 35_000 },
    { label: "BANKNIFTY (Same-Day Long)", trades: 27, netPnlPaise: 1_300_000, winRate: "55.6%", dragPaise: 44_000 },
  ],
  MOOD: [
    { label: "Steady Uptrend", trades: 52, netPnlPaise: 3_910_000, winRate: "69.2%", dragPaise: 48_000 },
    { label: "Expiry Day Range", trades: 18, netPnlPaise: -240_000, winRate: "44.4%", dragPaise: 39_000 },
  ],
  TIME_OF_DAY: [
    { label: "Tuesday 09:30–11:00 IST", trades: 26, netPnlPaise: 1_750_000, winRate: "69.2%", dragPaise: 21_000 },
    { label: "Thursday 13:30–14:45 IST", trades: 21, netPnlPaise: 940_000, winRate: "57.1%", dragPaise: 32_000 },
  ],
  PLAYBOOK: [
    { label: "Opening Range Breakout", trades: 48, netPnlPaise: 2_980_000, winRate: "66.7%", dragPaise: 38_000 },
    { label: "VWAP Pullback", trades: 34, netPnlPaise: 1_510_000, winRate: "58.8%", dragPaise: 29_000 },
  ],
};

/**
 * Multi-axis Trade Journal rollup suite with plain-English copy and Okabe-Ito color tokens.
 */
export function JournalPermutationsPanel() {
  const [period, setPeriod] = useState<JournalPeriodMode>("MONTHLY");
  const [yearBasis, setYearBasis] = useState<CalendarYearBasis>("FY");
  const [axis, setAxis] = useState<JournalAxis>("BROKER");

  return (
    <div className="space-y-4" data-testid="journal-permutations-suite">
      <Card>
        <CardHeader>
          <CardTitle className="text-base">
            Trade Journal Rollups &amp; Breakdown Views
          </CardTitle>
          <CardDescription>
            Compare Daily, Weekly, Monthly, and Yearly (FY Apr–Mar or Calendar Jan–Dec) results
            across every view with exact integer rupees after fees.
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-4">
          <div className="flex flex-wrap items-center gap-2 text-xs">
            {(["DAILY", "WEEKLY", "MONTHLY", "YEARLY"] as const).map((p) => (
              <button
                key={p}
                type="button"
                onClick={() => setPeriod(p)}
                className={`rounded px-2.5 py-1 font-medium ${
                  period === p ? "bg-primary text-primary-foreground" : "border bg-background"
                }`}
              >
                {p}
              </button>
            ))}
            <span className="mx-1 text-muted-foreground">|</span>
            {(["FY", "CALENDAR"] as const).map((b) => (
              <button
                key={b}
                type="button"
                onClick={() => setYearBasis(b)}
                className={`rounded px-2.5 py-1 font-medium ${
                  yearBasis === b ? "bg-secondary font-semibold" : "border bg-background"
                }`}
              >
                {b === "FY" ? "FY (Apr–Mar)" : "Calendar (Jan–Dec)"}
              </button>
            ))}
          </div>

          <div className="flex flex-wrap items-center gap-1.5 text-xs">
            {(
              [
                ["BROKER", "By Broker"],
                ["STRATEGY", "By Strategy"],
                ["SYMBOL", "By Symbol"],
                ["MOOD", "By Market Mood"],
                ["TIME_OF_DAY", "Day & Hour Heatmap"],
                ["PLAYBOOK", "By Playbook"],
              ] as const
            ).map(([k, label]) => (
              <button
                key={k}
                type="button"
                onClick={() => setAxis(k)}
                className={`rounded px-2 py-1 ${
                  axis === k ? "bg-primary/15 font-semibold text-primary" : "border"
                }`}
              >
                {label}
              </button>
            ))}
          </div>

          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Group ({AXIS_LABELS[axis]})</TableHead>
                <TableHead>Trades</TableHead>
                <TableHead>Win Rate</TableHead>
                <TableHead>Fee &amp; Slippage Drag</TableHead>
                <TableHead>Net P&amp;L ({period} · {yearBasis})</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {GROUP_ROWS[axis].map((row) => (
                <TableRow key={row.label}>
                  <TableCell className="font-medium">{row.label}</TableCell>
                  <TableCell className="font-mono">{row.trades}</TableCell>
                  <TableCell className="font-mono">{row.winRate}</TableCell>
                  <TableCell className="font-mono text-muted-foreground">
                    {formatPaiseInr(row.dragPaise)}
                  </TableCell>
                  <TableCell
                    className="font-mono font-semibold"
                    style={{ color: row.netPnlPaise >= 0 ? PROFIT_COLOR : LOSS_COLOR }}
                  >
                    {formatPaiseInr(row.netPnlPaise)}
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </CardContent>
      </Card>

      <div className="grid gap-4 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle className="text-base">Timing Opportunities &amp; Assistant Lift</CardTitle>
            <CardDescription>
              Measures earlier vs later entry/exit rupee opportunity bounded by original stop-loss rules.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-2 text-xs">
            <div className="flex items-center justify-between rounded border px-3 py-2">
              <span>Entry 5 min Earlier vs Actual</span>
              <span className="font-mono" style={{ color: PROFIT_COLOR }}>
                {formatPaiseInr(18_500)}
              </span>
            </div>
            <div className="flex items-center justify-between rounded border px-3 py-2">
              <span>Exit 15 min Later (Stop-Out Bounded)</span>
              <span className="font-mono" style={{ color: LOSS_COLOR }}>
                {formatPaiseInr(-9_200)}
              </span>
            </div>
            <div className="flex items-center justify-between rounded border px-3 py-2">
              <span>Assistant Lift vs Rules-Only Baseline</span>
              <span className="font-mono font-semibold" style={{ color: PROFIT_COLOR }}>
                +{formatPaiseInr(642_000)}
              </span>
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle className="text-base">Learning Checks Over Time</CardTitle>
            <CardDescription>
              Every updated policy must outperform the current policy across every market mood before probation.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-2 text-xs">
            <div className="flex items-center justify-between rounded border px-3 py-2">
              <span>Confidence-Bound Reward vs Current</span>
              <Badge variant="success">+0.54% vs +0.41% (Pass)</Badge>
            </div>
            <div className="flex items-center justify-between rounded border px-3 py-2">
              <span>Prediction Calibration Error</span>
              <Badge variant="success">1.8% (Under 4% Limit)</Badge>
            </div>
            <div className="flex items-center justify-between rounded border px-3 py-2">
              <span>All Market Moods Safety Check</span>
              <Badge variant="success">5 / 5 Clean · 20-Day Paper Probation</Badge>
            </div>
          </CardContent>
        </Card>
      </div>
    </div>
  );
}
