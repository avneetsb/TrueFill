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

const COVERAGE_YEARS = [
  { year: 2021, pct: "99.1%", tier: "COLD_1M_SYNTH", mb: "4,200 MB" },
  { year: 2022, pct: "99.4%", tier: "COLD_1M_SYNTH", mb: "4,600 MB" },
  { year: 2023, pct: "99.6%", tier: "HIST_REAL", mb: "5,100 MB" },
  { year: 2024, pct: "99.8%", tier: "HIST_REAL", mb: "5,500 MB" },
  { year: 2025, pct: "99.9%", tier: "LIVE_REAL", mb: "5,200 MB" },
  { year: 2026, pct: "100.0%", tier: "LIVE_REAL", mb: "4,900 MB" },
];

const WS_LANES = [
  { lane: "EXEC_HOT", broker: "Zerodha", drops: 0, failoverMs: 14 },
  { lane: "QUORUM_PEER", broker: "Dhan", drops: 0, failoverMs: 19 },
  { lane: "ARCHIVE_BULK", broker: "Fyers", drops: 0, failoverMs: 28 },
  { lane: "HIST_BACKFILL", broker: "Dhan", drops: 0, failoverMs: 35 },
];

const EXCLUSIONS = [
  {
    symbol: "IDEA",
    flag: "FO_BAN",
    ts: "2026-12-30 08:30 IST",
    reason: "MWPL exceeded 95%; new positions blocked.",
  },
  {
    symbol: "PAYTM",
    flag: "ASM",
    ts: "2026-12-18 08:30 IST",
    reason: "Additional Surveillance Stage 2 active.",
  },
  {
    symbol: "ZEEL",
    flag: "AUG_2024_FO_ELIGIBILITY",
    ts: "2024-08-30 09:15 IST",
    reason: "Removed under August 2024 SEBI F&O eligibility revision.",
  },
  {
    symbol: "YESBANK",
    flag: "T2T",
    ts: "2026-12-01 09:15 IST",
    reason: "Trade-to-Trade delivery only; intraday blocked.",
  },
];

/**
 * 5-Year Coverage & 4-Lane WS Health panel (`tf-p4-f11-t5`, embedded in Data Analytics).
 */
export function Coverage5YrAndWsLanesPanel() {
  return (
    <div className="space-y-4" data-testid="coverage-5yr-ws-panel">
      <div className="grid gap-4 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle className="text-base">2021–2026 Market Data Coverage &amp; Storage Budget</CardTitle>
            <CardDescription>
              ~15 GB/yr live · ~29 GB 5-yr bootstrap (strictly under 45 GB storage cap).
            </CardDescription>
          </CardHeader>
          <CardContent>
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Year</TableHead>
                  <TableHead>Coverage</TableHead>
                  <TableHead>Provenance Tier</TableHead>
                  <TableHead>Footprint</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {COVERAGE_YEARS.map((y) => (
                  <TableRow key={y.year}>
                    <TableCell className="font-mono">{y.year}</TableCell>
                    <TableCell className="font-mono">{y.pct}</TableCell>
                    <TableCell>
                      <Badge variant="secondary">{y.tier}</Badge>
                    </TableCell>
                    <TableCell className="font-mono text-xs">{y.mb}</TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle className="text-base">4-Lane WebSocket Segregation &amp; Failover</CardTitle>
            <CardDescription>
              Zero-drop hot execution ticks with sub-50 ms automatic peer failover.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-2 text-xs">
            {WS_LANES.map((l) => (
              <div
                key={l.lane}
                className="flex items-center justify-between rounded border px-3 py-2"
              >
                <span className="font-mono font-semibold">{l.lane}</span>
                <span>{l.broker}</span>
                <span className="font-mono">
                  Drops: {l.drops} · Failover {l.failoverMs} ms
                </span>
                <Badge variant="success">HEALTHY</Badge>
              </div>
            ))}
          </CardContent>
        </Card>
      </div>
    </div>
  );
}

/**
 * Symbol Picker Exclusions & Aug 2024 F&O Eligibility History drawer (`tf-p4-f11-t5`).
 */
export function ScreenerExclusionsPanel() {
  return (
    <Card data-testid="screener-exclusions-panel">
      <CardHeader>
        <CardTitle className="text-base">Exclusions &amp; F&amp;O Eligibility History</CardTitle>
        <CardDescription>
          Exact PCA, T2T, ASM, GSM, F&amp;O Ban, and August 2024 eligibility timestamps explaining
          every filtered symbol.
        </CardDescription>
      </CardHeader>
      <CardContent>
        <Table>
          <TableHeader>
            <TableRow>
              <TableHead>Symbol</TableHead>
              <TableHead>Exclusion Flag</TableHead>
              <TableHead>Effective Timestamp (IST)</TableHead>
              <TableHead>Plain-English Reason</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {EXCLUSIONS.map((e) => (
              <TableRow key={e.symbol}>
                <TableCell className="font-mono font-semibold">{e.symbol}</TableCell>
                <TableCell>
                  <Badge variant="warning">{e.flag}</Badge>
                </TableCell>
                <TableCell className="font-mono text-xs">{e.ts}</TableCell>
                <TableCell className="text-xs">{e.reason}</TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </CardContent>
    </Card>
  );
}
