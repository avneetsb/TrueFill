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

const TOP20_ROWS = [
  {
    rank: 1,
    broker: "Zerodha",
    symbol: "NIFTY26DEC24500CE",
    mood: "Calm Trend",
    marginPaise: 24_000_000,
    badge: "+2% Expiry ELM",
    status: "ALLOCATED",
  },
  {
    rank: 2,
    broker: "Dhan",
    symbol: "BANKNIFTY26DEC52000PE",
    mood: "Range Calm",
    marginPaise: 18_500_000,
    badge: "0 Calendar Benefit",
    status: "ALLOCATED",
  },
  {
    rank: 3,
    broker: "Fyers",
    symbol: "GOLDM26FEB",
    mood: "Quiet Drift",
    marginPaise: 12_000_000,
    badge: "MCX Tender Buffer",
    status: "ALLOCATED",
  },
  {
    rank: 4,
    broker: "Zerodha",
    symbol: "RELIANCE-EQ",
    mood: "Steady Trend",
    marginPaise: 0,
    badge: "20% EQ Floor",
    status: "SKIPPED_MARGIN",
  },
];

const CONTIGUOUS_WINDOWS = [
  { range: "2021-01-01 to 2024-07-22", summary: "Pre-Budget 2024 STCG 15% / LTCG 10%" },
  { range: "2024-07-23 to 2024-11-19", summary: "Budget 2024 rates + Oct 2024 True-to-Label flat fees" },
  { range: "2024-11-20 to 2025-08-31", summary: "Single weekly index +2% expiry ELM + multi-lot coexistence" },
  { range: "2025-09-01 to OPEN", summary: "NSE Tuesday / BSE Thursday expiry shift + Budget 2026 STT/CTT" },
];

const GOVERNOR_ROWS = [
  { broker: "Dhan", rps: "2.4 / 10.0", strikes: "0 / 3 (80% Brake)", otr: "4.8 : 1 (Cap 35:1)" },
  { broker: "Zerodha", rps: "3.1 / 10.0", strikes: "0 / 3 (80% Brake)", otr: "6.2 : 1 (Cap 35:1)" },
  { broker: "Fyers", rps: "1.5 / 10.0", strikes: "0 / 3 (80% Brake)", otr: "3.1 : 1 (Cap 35:1)" },
];

/**
 * Top-20 Conviction Queue, 08:45 IST Pre-Market Risk Sheet, Contiguous Windows &
 * Rate-Limit Governor, and Autonomous 5-Year Rules Ledger (`tf-p4-f11-t4`).
 */
export function RiskTop20RulesView() {
  return (
    <div className="space-y-6" data-testid="risk-top20-rules-view">
      {/* 1. Top-20 Conviction Queue */}
      <Card>
        <CardHeader>
          <CardTitle className="text-base">Top-20 Conviction Queue (Automated Only — Intraday MIS)</CardTitle>
          <CardDescription>
            Decreasing-conviction capital allocation per broker with live statutory short-margin badges.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Rank</TableHead>
                <TableHead>Broker</TableHead>
                <TableHead>Symbol</TableHead>
                <TableHead>Market Mood</TableHead>
                <TableHead>Allocated Margin</TableHead>
                <TableHead>Short-Margin Rule</TableHead>
                <TableHead>Outcome</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {TOP20_ROWS.map((r) => (
                <TableRow key={r.rank}>
                  <TableCell className="font-mono font-bold">#{r.rank}</TableCell>
                  <TableCell>{r.broker}</TableCell>
                  <TableCell className="font-mono text-xs">{r.symbol}</TableCell>
                  <TableCell className="text-xs">{r.mood}</TableCell>
                  <TableCell className="font-mono text-xs">{formatPaiseInr(r.marginPaise)}</TableCell>
                  <TableCell>
                    <Badge variant="secondary">{r.badge}</Badge>
                  </TableCell>
                  <TableCell>
                    <Badge variant={r.status === "ALLOCATED" ? "success" : "warning"}>
                      {r.status}
                    </Badge>
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </CardContent>
      </Card>

      {/* 2. 08:45 IST Pre-Market Risk Sheet */}
      <div className="grid gap-4 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle className="text-base">08:45 IST Pre-Market Risk Sheet</CardTitle>
            <CardDescription>
              Live 50:50 cash-vs-collateral split, deployable rupees, and fail-closed broker isolation.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-2 text-xs">
            <div className="flex items-center justify-between rounded border px-3 py-2">
              <span>Zerodha · Cash 60% / Collateral 40%</span>
              <span className="font-mono">
                Deployable {formatPaiseInr(200_000_000)} · Cap {formatPaiseInr(5_000_000)}
              </span>
            </div>
            <div className="flex items-center justify-between rounded border px-3 py-2">
              <span>Dhan · Cash 60% / Collateral 40%</span>
              <span className="font-mono">
                Deployable {formatPaiseInr(160_000_000)} · Cap {formatPaiseInr(4_000_000)}
              </span>
            </div>
            <div className="flex items-center justify-between rounded border px-3 py-2">
              <span>Fyers · Cash 65% / Collateral 35%</span>
              <span className="font-mono">
                Deployable {formatPaiseInr(80_000_000)} · Cap {formatPaiseInr(2_000_000)}
              </span>
            </div>
          </CardContent>
        </Card>

        {/* 3. Rate-Limit Governor & OTR 35:1 */}
        <Card>
          <CardHeader>
            <CardTitle className="text-base">Rate-Limit Governor &amp; OTR 35:1 Headroom</CardTitle>
            <CardDescription>
              Unified &lt; 10 req/s ceiling, 80% 3-strike meter, and OTR brake across Backtest, ML,
              Paper &amp; Live.
            </CardDescription>
          </CardHeader>
          <CardContent>
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Broker</TableHead>
                  <TableHead>Rate Usage</TableHead>
                  <TableHead>3-Strike Meter</TableHead>
                  <TableHead>OTR Headroom</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {GOVERNOR_ROWS.map((g) => (
                  <TableRow key={g.broker}>
                    <TableCell>{g.broker}</TableCell>
                    <TableCell className="font-mono text-xs">{g.rps}</TableCell>
                    <TableCell className="font-mono text-xs">{g.strikes}</TableCell>
                    <TableCell className="font-mono text-xs">{g.otr}</TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </CardContent>
        </Card>
      </div>

      {/* 4. Contiguous Trading Windows & Autonomous 5-Year Rules Ledger (18 Watchers) */}
      <Card>
        <CardHeader>
          <CardTitle className="text-base">
            Autonomous 5-Year Rules Ledger (18 Circular Watchers · 0 Gap Days)
          </CardTitle>
          <CardDescription>
            Gap-free 2021–2026 Indian market rules timeline with SHA-256 staged review diffs
            requiring 6-Digit Phone Code approval.
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-2 text-xs">
          {CONTIGUOUS_WINDOWS.map((w) => (
            <div
              key={w.range}
              className="flex flex-wrap items-center justify-between gap-2 rounded border px-3 py-2"
            >
              <span className="font-mono font-semibold">{w.range}</span>
              <span>{w.summary}</span>
              <Badge variant="success">Gap-Free</Badge>
            </div>
          ))}
          <div className="flex flex-wrap items-center justify-between gap-2 rounded border border-amber-500/40 bg-amber-500/10 px-3 py-2">
            <span>
              <strong>STAGED_REVIEW:</strong> Budget 2026 Options/Futures STT schedule verification
              (SHA-256 sealed)
            </span>
            <Badge variant="warning">Awaiting 6-Digit Phone Code Approval</Badge>
          </div>
        </CardContent>
      </Card>
    </div>
  );
}
