import { useState } from "react";
import { Award, CheckCircle2, PauseOctagon, ShieldCheck, XCircle } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";

export interface DossierMachineCheck {
  name: string;
  passed: boolean;
  observed: string;
  required: string;
}

export interface StrategyBrokerCell {
  strategy_id: string;
  strategy_name: string;
  broker_label: "Dhan F&O" | "Zerodha EQ" | "Fyers MCX";
  stage: string;
  cert_hash_short: string | null;
  cert_expires_in_days: number | null;
  cash_headroom_pct: string;
  machine_checks_passed: boolean;
  checks: DossierMachineCheck[];
}

export interface LifecycleMatrixViewProps {
  initialCells?: StrategyBrokerCell[];
  initialSelectedIndex?: number | null;
  onNotify?: (msg: string) => void;
}

const DEFAULT_CELLS: StrategyBrokerCell[] = [
  {
    strategy_id: "strat-01",
    strategy_name: "Nifty Trend Rider",
    broker_label: "Dhan F&O",
    stage: "PAPER_SHADOW",
    cert_hash_short: "7a4f9c2e1b8d",
    cert_expires_in_days: 14,
    cash_headroom_pct: "38.40%",
    machine_checks_passed: true,
    checks: [
      { name: "Deflated Sharpe Ratio", passed: true, observed: "0.97", required: ">= 0.95" },
      { name: "Overfit Probability (PBO)", passed: true, observed: "0.06", required: "<= 0.10" },
      { name: "Shadow Trading Days", passed: true, observed: "14 days", required: ">= 10 days" },
      { name: "Shadow Trades Completed", passed: true, observed: "42 trades", required: ">= 30" },
      { name: "Portfolio Correlation", passed: true, observed: "0.41", required: "<= 0.65" },
      { name: "Live Cash Headroom", passed: true, observed: "38.40%", required: ">= 20.00%" },
      { name: "4 Artifact Hashes Bound", passed: true, observed: "Verified", required: "Exact Match" },
      { name: "Chaos Verification Scorecard", passed: true, observed: "20/20 PASS", required: "PASS" },
    ],
  },
  {
    strategy_id: "strat-02",
    strategy_name: "Equity Mean Reversion",
    broker_label: "Zerodha EQ",
    stage: "CANDIDATE",
    cert_hash_short: null,
    cert_expires_in_days: null,
    cash_headroom_pct: "14.20%",
    machine_checks_passed: false,
    checks: [
      { name: "Deflated Sharpe Ratio", passed: true, observed: "0.96", required: ">= 0.95" },
      { name: "Live Cash Headroom", passed: false, observed: "14.20%", required: ">= 20.00%" },
    ],
  },
  {
    strategy_id: "strat-03",
    strategy_name: "Crude Intraday Momentum",
    broker_label: "Fyers MCX",
    stage: "MICRO_LIVE",
    cert_hash_short: "9f10b4c8e2a1",
    cert_expires_in_days: 9,
    cash_headroom_pct: "44.10%",
    machine_checks_passed: true,
    checks: [
      { name: "Chaos Verification Scorecard", passed: true, observed: "20/20 PASS", required: "PASS" },
    ],
  },
];

/**
 * View 9: Plain-English **Live Promotions** (`/lifecycle`, shortcut `g 9`, `tf-p2-f10-t4`).
 *
 * Displays the `(Strategy × 3 Brokers)` 9-stage matrix (`Dhan F&O`, `Zerodha EQ`, `Fyers MCX`),
 * cert expiry countdowns & 283-byte cert hash badges, slide-over Promotion Dossier drawer
 * physically disabling Approve whenever `machine_checks_passed === false`, phone-code +
 * `X-Idempotency-Key` Approve, and zero-TOTP `DRAIN_ONLY` / `RETIRED` brake button.
 */
export function LifecycleMatrixView({
  initialCells = DEFAULT_CELLS,
  initialSelectedIndex = 0,
  onNotify,
}: LifecycleMatrixViewProps) {
  const [cells, setCells] = useState<StrategyBrokerCell[]>(initialCells);
  const [selectedIdx, setSelectedIdx] = useState<number | null>(initialSelectedIndex);
  const [totpCode, setTotpCode] = useState("");

  const active = selectedIdx !== null ? cells[selectedIdx] ?? null : null;

  const handleApprove = (cell: StrategyBrokerCell) => {
    if (!cell.machine_checks_passed) return;
    if (totpCode.trim().length < 6) {
      onNotify?.("Enter your 6-digit phone verification code to mint a live certificate.");
      return;
    }
    setCells((prev) =>
      prev.map((c) =>
        c.strategy_id === cell.strategy_id && c.broker_label === cell.broker_label
          ? { ...c, stage: "MICRO_LIVE", cert_expires_in_days: 30 }
          : c,
      ),
    );
    onNotify?.(`Promoted ${cell.strategy_name} on ${cell.broker_label} to MICRO_LIVE.`);
  };

  const handleBrake = (cell: StrategyBrokerCell, targetStage: "DRAIN_ONLY" | "RETIRED") => {
    // Zero phone code required to apply a safety brake (DRAIN_ONLY / RETIRED)!
    setCells((prev) =>
      prev.map((c) =>
        c.strategy_id === cell.strategy_id && c.broker_label === cell.broker_label
          ? { ...c, stage: targetStage }
          : c,
      ),
    );
    onNotify?.(`Safety brake applied: ${cell.strategy_name} set to ${targetStage}.`);
  };

  return (
    <div className="grid gap-6 lg:grid-cols-3" data-testid="lifecycle-matrix-view">
      <Card className="lg:col-span-2">
        <CardHeader>
          <CardTitle className="flex items-center gap-2">
            <Award className="h-5 w-5 text-emerald-500" />
            Live Promotions Matrix (Strategy × 3 Brokers)
          </CardTitle>
          <CardDescription>
            Each strategy is certified independently per broker account (Dhan F&amp;O, Zerodha EQ,
            Fyers MCX) with cryptographic expiry and live cash headroom checks.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Strategy</TableHead>
                <TableHead>Broker Venue</TableHead>
                <TableHead>Stage</TableHead>
                <TableHead>Cert Hash / Expiry</TableHead>
                <TableHead>Cash Headroom</TableHead>
                <TableHead>Dossier</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {cells.map((cell, idx) => (
                <TableRow key={`${cell.strategy_id}-${cell.broker_label}`}>
                  <TableCell className="font-medium">{cell.strategy_name}</TableCell>
                  <TableCell>{cell.broker_label}</TableCell>
                  <TableCell>
                    <Badge
                      variant={
                        cell.stage === "MICRO_LIVE" || cell.stage === "FULL_LIVE"
                          ? "success"
                          : cell.stage === "DRAIN_ONLY" || cell.stage === "RETIRED"
                            ? "destructive"
                            : "secondary"
                      }
                    >
                      {cell.stage}
                    </Badge>
                  </TableCell>
                  <TableCell className="font-mono text-xs">
                    {cell.cert_hash_short
                      ? `${cell.cert_hash_short} (${cell.cert_expires_in_days ?? 0}d left)`
                      : "Uncertified"}
                  </TableCell>
                  <TableCell className="font-mono text-xs">{cell.cash_headroom_pct}</TableCell>
                  <TableCell>
                    <Button size="sm" variant="outline" onClick={() => setSelectedIdx(idx)}>
                      Inspect
                    </Button>
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </CardContent>
      </Card>

      <Card data-testid="promotion-dossier-drawer">
        <CardHeader>
          <CardTitle className="flex items-center gap-2 text-base">
            <ShieldCheck className="h-4 w-4 text-emerald-500" />
            Promotion Dossier
          </CardTitle>
          <CardDescription>
            {active
              ? `${active.strategy_name} · ${active.broker_label}`
              : "Select a strategy row to inspect prerequisite checks."}
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-4">
          {active && (
            <>
              <div className="space-y-2">
                {active.checks.map((chk) => (
                  <div
                    key={chk.name}
                    className="flex items-center justify-between rounded border px-2.5 py-1.5 text-xs"
                  >
                    <span className="flex items-center gap-1.5">
                      {chk.passed ? (
                        <CheckCircle2 className="h-3.5 w-3.5 text-emerald-500" />
                      ) : (
                        <XCircle className="h-3.5 w-3.5 text-rose-500" />
                      )}
                      {chk.name}
                    </span>
                    <span className="font-mono text-muted-foreground">
                      {chk.observed} ({chk.required})
                    </span>
                  </div>
                ))}
              </div>

              <div className="space-y-2 border-t pt-3">
                <Input
                  value={totpCode}
                  onChange={(e) => setTotpCode(e.target.value)}
                  placeholder="6-digit phone code for Approve"
                  maxLength={6}
                  className="font-mono text-xs"
                />
                <Button
                  data-testid="approve-promotion-btn"
                  disabled={!active.machine_checks_passed}
                  onClick={() => handleApprove(active)}
                  className="w-full"
                >
                  {active.machine_checks_passed
                    ? "Approve Live Promotion (Phone Code)"
                    : "Approve Disabled — Machine Checks Incomplete"}
                </Button>
                <div className="grid grid-cols-2 gap-2">
                  <Button
                    variant="destructive"
                    size="sm"
                    onClick={() => handleBrake(active, "DRAIN_ONLY")}
                  >
                    <PauseOctagon className="h-3.5 w-3.5" />
                    Drain Only
                  </Button>
                  <Button
                    variant="outline"
                    size="sm"
                    onClick={() => handleBrake(active, "RETIRED")}
                  >
                    Retire Now
                  </Button>
                </div>
              </div>
            </>
          )}
        </CardContent>
      </Card>
    </div>
  );
}
