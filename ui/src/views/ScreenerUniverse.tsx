import { useCallback, useEffect, useState } from "react";
import { Lock, Pin, PinOff, Play, RefreshCw } from "lucide-react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Progress } from "@/components/ui/progress";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import {
  api,
  formatBpsPct,
  type ScreenerScoresDto,
  type ScreenerUniverseDto,
} from "@/lib/api";

export interface ScreenerUniverseProps {
  initialUniverse?: ScreenerUniverseDto;
  initialScores?: ScreenerScoresDto;
  onError?: (msg: string) => void;
  onNotify?: (msg: string) => void;
}

function pinLabel(reason: string): string {
  switch (reason) {
    case "OPEN_POS":
      return "Open Position";
    case "LIVE_CERT":
      return "Live Certified";
    case "SHADOW_SLOT":
      return "Shadow Test";
    case "OPERATOR_PIN":
      return "Pinned by You";
    default:
      return "Auto-Ranked";
  }
}

function tierDisplayName(tier: string): string {
  switch (tier) {
    case "TIER_A_FULL_L5":
      return "Tier A · Full 5-Level";
    case "TIER_B_1S_L1":
      return "Tier B · 1s Top-of-Book";
    case "TIER_C_1M_BARS":
      return "Tier C · 1-Min Bars";
    default:
      return tier;
  }
}

function pctBar(used: number, cap: number): number {
  if (cap <= 0) return 0;
  return Math.min(100, Math.floor((used * 100) / cap));
}

export function ScreenerUniverse({
  initialUniverse,
  initialScores,
  onError,
  onNotify,
}: ScreenerUniverseProps) {
  const [universe, setUniverse] = useState<ScreenerUniverseDto | null>(initialUniverse ?? null);
  const [scores, setScores] = useState<ScreenerScoresDto | null>(initialScores ?? null);
  const [loading, setLoading] = useState(false);
  const [running, setRunning] = useState(false);
  const [localError, setLocalError] = useState<string | null>(null);

  const loadData = useCallback(async () => {
    setLoading(true);
    setLocalError(null);
    try {
      const [uRes, sRes] = await Promise.all([api.screenerUniverse(), api.screenerScores()]);
      setUniverse(uRes);
      setScores(sRes);
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Could not load symbol picker";
      setLocalError(msg);
      onError?.(msg);
    } finally {
      setLoading(false);
    }
  }, [onError]);

  useEffect(() => {
    if (initialUniverse === undefined) {
      void loadData();
    }
  }, [initialUniverse, loadData]);

  const handleRerun = async () => {
    setRunning(true);
    setLocalError(null);
    try {
      const ack = await api.triggerScreenerRun();
      onNotify?.(`Symbol ranking refreshed across ${ack.evaluated_symbols} symbols.`);
      await loadData();
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Symbol ranking rerun failed";
      setLocalError(msg);
      onError?.(msg);
    } finally {
      setRunning(false);
    }
  };

  const handleTogglePin = async (
    canonicalId: string,
    instrumentKey: number,
    currentlyPinned: boolean,
  ) => {
    setLocalError(null);
    try {
      if (currentlyPinned) {
        await api.unpinScreenerSymbol(instrumentKey);
        onNotify?.(`Removed personal pin from ${canonicalId}.`);
      } else {
        await api.pinScreenerSymbol(canonicalId, "Pinned from Symbol Picker");
        onNotify?.(`Pinned ${canonicalId} into Tier A.`);
      }
      await loadData();
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Could not update symbol pin";
      setLocalError(msg);
      onError?.(msg);
    }
  };

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-lg font-semibold tracking-tight">Symbol Picker</h2>
          <p className="text-sm text-muted-foreground">
            Manage your active market-data slots across Tier A (12 full-depth symbols: 4 Dhan
            F&amp;O, 5 Zerodha Equities, 3 Fyers MCX), Tier B (30), and Tier C.
          </p>
        </div>
        <div className="flex items-center gap-2">
          <Button variant="outline" size="sm" onClick={() => void loadData()} disabled={loading}>
            <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
            Refresh
          </Button>
          <Button size="sm" onClick={() => void handleRerun()} disabled={running}>
            <Play className="h-3.5 w-3.5" />
            {running ? "Scoring..." : "Run Ranking Now"}
          </Button>
        </div>
      </div>

      {localError && (
        <Alert variant="destructive">
          <AlertTitle>Symbol Picker Notice</AlertTitle>
          <AlertDescription>{localError}</AlertDescription>
        </Alert>
      )}

      {universe && (
        <div className="grid gap-4 md:grid-cols-3">
          <Card>
            <CardHeader className="pb-2">
              <CardDescription>Tier A · Full 5-Level Depth</CardDescription>
              <CardTitle className="tabular-nums text-xl">
                {universe.tier_a_used} / {universe.tier_a_cap}
              </CardTitle>
            </CardHeader>
            <CardContent>
              <Progress
                value={pctBar(universe.tier_a_used, universe.tier_a_cap)}
                aria-label="Tier A budget usage"
              />
            </CardContent>
          </Card>

          <Card>
            <CardHeader className="pb-2">
              <CardDescription>Tier B · 1-Second Top-of-Book</CardDescription>
              <CardTitle className="tabular-nums text-xl">
                {universe.tier_b_used} / {universe.tier_b_cap}
              </CardTitle>
            </CardHeader>
            <CardContent>
              <Progress
                value={pctBar(universe.tier_b_used, universe.tier_b_cap)}
                aria-label="Tier B budget usage"
              />
            </CardContent>
          </Card>

          <Card>
            <CardHeader className="pb-2">
              <CardDescription>Tier C · 1-Minute Bars</CardDescription>
              <CardTitle className="tabular-nums text-xl">
                {universe.tier_c_used} / {universe.tier_c_cap}
              </CardTitle>
            </CardHeader>
            <CardContent>
              <Progress
                value={pctBar(universe.tier_c_used, universe.tier_c_cap)}
                aria-label="Tier C budget usage"
              />
            </CardContent>
          </Card>
        </div>
      )}

      <Card>
        <CardHeader>
          <CardTitle className="text-base">Active Universe Members &amp; Pin Protection</CardTitle>
          <CardDescription>
            Symbols locked by an open position, active live certificate, or shadow slot cannot be
            unpinned until those positions close.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Symbol</TableHead>
                <TableHead>Broker Feed</TableHead>
                <TableHead>Tier</TableHead>
                <TableHead className="text-right">Score</TableHead>
                <TableHead className="text-right">Dwell Days</TableHead>
                <TableHead>Pin Status</TableHead>
                <TableHead className="text-right">Pin Control</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {(universe?.members ?? []).map((m) => {
                const isOperatorPin = m.pin_reason === "OPERATOR_PIN";
                return (
                  <TableRow key={m.instrument_key} data-pin-reason={m.pin_reason}>
                    <TableCell className="font-mono text-xs font-medium">
                      {m.canonical_id}
                    </TableCell>
                    <TableCell className="text-xs">{m.broker_segment}</TableCell>
                    <TableCell>
                      <Badge variant={m.tier === "TIER_A_FULL_L5" ? "default" : "secondary"}>
                        {tierDisplayName(m.tier)}
                      </Badge>
                    </TableCell>
                    <TableCell className="tabular-nums text-right">
                      {formatBpsPct(m.composite_score_bps)}
                    </TableCell>
                    <TableCell className="tabular-nums text-right">{m.dwell_days}d</TableCell>
                    <TableCell>
                      <Badge
                        variant={
                          m.system_protected
                            ? "warning"
                            : isOperatorPin
                              ? "success"
                              : "secondary"
                        }
                      >
                        {m.system_protected && <Lock className="mr-1 inline h-3 w-3" />}
                        {pinLabel(m.pin_reason)}
                      </Badge>
                    </TableCell>
                    <TableCell className="text-right">
                      {m.system_protected ? (
                        <span className="text-xs text-muted-foreground">System Locked</span>
                      ) : (
                        <Button
                          size="sm"
                          variant="outline"
                          onClick={() =>
                            void handleTogglePin(m.canonical_id, m.instrument_key, isOperatorPin)
                          }
                        >
                          {isOperatorPin ? (
                            <>
                              <PinOff className="h-3.5 w-3.5" /> Unpin
                            </>
                          ) : (
                            <>
                              <Pin className="h-3.5 w-3.5" /> Pin
                            </>
                          )}
                        </Button>
                      )}
                    </TableCell>
                  </TableRow>
                );
              })}
            </TableBody>
          </Table>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle className="text-base">Seven-Factor Score Breakdown (Basis Points)</CardTitle>
          <CardDescription>
            Exact integer scoring factors evaluated without floating-point rounding.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Symbol</TableHead>
                <TableHead className="text-right">Composite</TableHead>
                <TableHead className="text-right">Liquidity</TableHead>
                <TableHead className="text-right">Spread</TableHead>
                <TableHead className="text-right">Depth</TableHead>
                <TableHead className="text-right">Volatility</TableHead>
                <TableHead className="text-right">Option OI</TableHead>
                <TableHead className="text-right">Margin</TableHead>
                <TableHead className="text-right">Signal</TableHead>
                <TableHead>Eligibility</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {(scores?.scores ?? []).map((row) => (
                <TableRow key={row.instrument_key}>
                  <TableCell className="font-mono text-xs">{row.canonical_id}</TableCell>
                  <TableCell className="tabular-nums text-right font-semibold">
                    {formatBpsPct(row.composite_score_bps)}
                  </TableCell>
                  <TableCell className="tabular-nums text-right">
                    {row.factors.liquidity_turnover_bps}
                  </TableCell>
                  <TableCell className="tabular-nums text-right">
                    {row.factors.spread_tightness_bps}
                  </TableCell>
                  <TableCell className="tabular-nums text-right">
                    {row.factors.top5_depth_resilience_bps}
                  </TableCell>
                  <TableCell className="tabular-nums text-right">
                    {row.factors.realized_vol_range_bps}
                  </TableCell>
                  <TableCell className="tabular-nums text-right">
                    {row.factors.option_oi_density_bps}
                  </TableCell>
                  <TableCell className="tabular-nums text-right">
                    {row.factors.margin_efficiency_bps}
                  </TableCell>
                  <TableCell className="tabular-nums text-right">
                    {row.factors.edge_probe_bps}
                  </TableCell>
                  <TableCell>
                    {row.disqualifier_reason ? (
                      <Badge variant="destructive">Excluded</Badge>
                    ) : (
                      <Badge variant="success">Eligible</Badge>
                    )}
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
