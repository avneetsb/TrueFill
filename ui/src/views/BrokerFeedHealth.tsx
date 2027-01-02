import { useCallback, useEffect, useState } from "react";
import { AlertTriangle, ExternalLink, KeyRound, RefreshCw, ShieldCheck, Wifi } from "lucide-react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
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
  formatPaiseInr,
  type BrokerHealthDto,
  type ReconciliationDiffDto,
} from "@/lib/api";

export const STALE_FEED_THRESHOLD_MS = 3_000;

export interface BrokerFeedHealthProps {
  initialBrokers?: BrokerHealthDto[];
  initialDiffs?: ReconciliationDiffDto[];
  onError?: (msg: string) => void;
  onNotify?: (msg: string) => void;
}

export function isBrokerFeedStale(heartbeatAgeMs: number): boolean {
  return heartbeatAgeMs > STALE_FEED_THRESHOLD_MS;
}

export function BrokerFeedHealth({
  initialBrokers,
  initialDiffs,
  onError,
  onNotify,
}: BrokerFeedHealthProps) {
  const [brokers, setBrokers] = useState<BrokerHealthDto[]>(initialBrokers ?? []);
  const [diffs, setDiffs] = useState<ReconciliationDiffDto[]>(initialDiffs ?? []);
  const [loading, setLoading] = useState(false);
  const [activeAuthBroker, setActiveAuthBroker] = useState<BrokerHealthDto | null>(null);
  const [requestToken, setRequestToken] = useState("");
  const [phoneCode, setPhoneCode] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [localError, setLocalError] = useState<string | null>(null);

  const loadData = useCallback(async () => {
    setLoading(true);
    setLocalError(null);
    try {
      const [bRes, dRes] = await Promise.all([
        api.brokersHealth(),
        api.brokerReconciliationDiffs(),
      ]);
      setBrokers(bRes);
      setDiffs(dRes);
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Could not load broker health";
      setLocalError(msg);
      onError?.(msg);
    } finally {
      setLoading(false);
    }
  }, [onError]);

  useEffect(() => {
    if (initialBrokers === undefined) {
      void loadData();
    }
  }, [initialBrokers, loadData]);

  const handleManualAuthSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!activeAuthBroker) return;
    setSubmitting(true);
    setLocalError(null);
    const tokenCopy = requestToken;
    const codeCopy = phoneCode;
    // Clear sensitive inputs immediately before network completion.
    setRequestToken("");
    setPhoneCode("");
    try {
      const res = await api.completeBrokerManualAuth(
        activeAuthBroker.broker_id,
        tokenCopy,
        codeCopy,
      );
      setActiveAuthBroker(null);
      onNotify?.(`${res.broker_name} session is now connected.`);
      await loadData();
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Manual broker sign-in failed";
      setLocalError(msg);
      onError?.(msg);
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-lg font-semibold tracking-tight">Broker Feed Health &amp; Cash</h2>
          <p className="text-sm text-muted-foreground">
            Live status, available funds, feed latency, and manual sign-in recovery across all
            three segment-locked Indian brokers.
          </p>
        </div>
        <Button variant="outline" size="sm" onClick={() => void loadData()} disabled={loading}>
          <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
          Refresh Feeds
        </Button>
      </div>

      {localError && (
        <Alert variant="destructive">
          <AlertTitle>Connection Notice</AlertTitle>
          <AlertDescription>{localError}</AlertDescription>
        </Alert>
      )}

      <div className="grid gap-4 md:grid-cols-3">
        {brokers.map((b) => {
          const needsManualAuth = b.status === "MANUAL_AUTH_REQUIRED";
          const isUnconfigured = b.status === "UNCONFIGURED" || b.status === "WIPED";
          const isConnected = b.status === "CONNECTED";
          const stale = !isUnconfigured && isBrokerFeedStale(b.heartbeat_age_ms);
          const badgeVariant = isUnconfigured
            ? "secondary"
            : needsManualAuth || !isConnected
              ? "warning"
              : "success";
          const badgeLabel = isUnconfigured
            ? "UNCONFIGURED"
            : needsManualAuth
              ? "MANUAL AUTH REQUIRED"
              : isConnected
                ? "Connected"
                : b.status;
          return (
            <Card
              key={b.broker_id}
              data-broker-id={b.broker_id}
              className="border-[var(--color-border-subtle)]"
            >
              <CardHeader className="pb-3">
                <div className="flex items-start justify-between gap-2">
                  <div>
                    <CardTitle className="flex items-center gap-2 text-base">
                      <span
                        aria-label={
                          isUnconfigured
                            ? "Unconfigured indicator"
                            : stale
                              ? "Stale feed indicator"
                              : "Live feed indicator"
                        }
                        className={`inline-block h-2.5 w-2.5 rounded-full ${
                          isUnconfigured
                            ? "bg-muted-foreground/50"
                            : needsManualAuth || stale || !isConnected
                              ? "bg-[var(--color-warn)]"
                              : "bg-[var(--color-profit)]"
                        }`}
                      />
                      {b.broker_name}
                    </CardTitle>
                    <CardDescription>{b.segment}</CardDescription>
                  </div>
                  <Badge variant={badgeVariant}>{badgeLabel}</Badge>
                </div>
              </CardHeader>
              <CardContent className="space-y-3 text-sm">
                {stale && (
                  <div className="flex items-center gap-2 rounded-md border border-[var(--color-warn-border)] bg-[var(--color-warn-tint)] px-2.5 py-1.5 text-xs text-[var(--color-warn-text)]">
                    <AlertTriangle className="h-3.5 w-3.5 shrink-0" />
                    <span>
                      Feed stale ({b.heartbeat_age_ms} ms since last heartbeat — threshold 3,000 ms)
                    </span>
                  </div>
                )}

                <div className="grid grid-cols-2 gap-2 rounded-md border p-2.5">
                  <div>
                    <div className="text-xs text-muted-foreground">Available Cash</div>
                    <div className="tabular-nums font-medium">
                      {formatPaiseInr(b.available_cash_paise)}
                    </div>
                  </div>
                  <div>
                    <div className="text-xs text-muted-foreground">Collateral</div>
                    <div className="tabular-nums font-medium">
                      {formatPaiseInr(b.collateral_paise)}
                    </div>
                  </div>
                  <div>
                    <div className="text-xs text-muted-foreground">Used Margin</div>
                    <div className="tabular-nums text-muted-foreground">
                      {formatPaiseInr(b.utilized_margin_paise)}
                    </div>
                  </div>
                  <div>
                    <div className="text-xs text-muted-foreground">p95 Latency / Sockets</div>
                    <div className="tabular-nums flex items-center gap-1">
                      <Wifi className="h-3 w-3 text-muted-foreground" />
                      {b.p95_latency_us} µs · {b.active_sockets}
                    </div>
                  </div>
                </div>

                {needsManualAuth && (
                  <div className="flex flex-wrap gap-2 pt-1">
                    {b.manual_auth_url && (
                      <Button asChild size="sm" variant="outline">
                        <a href={b.manual_auth_url} target="_blank" rel="noreferrer">
                          <ExternalLink className="h-3.5 w-3.5" />
                          Open Broker Sign-In
                        </a>
                      </Button>
                    )}
                    <Button
                      size="sm"
                      onClick={() => {
                        setActiveAuthBroker(b);
                        setRequestToken("");
                        setPhoneCode("");
                      }}
                    >
                      <KeyRound className="h-3.5 w-3.5" />
                      Complete Manual Sign-In
                    </Button>
                  </div>
                )}
              </CardContent>
            </Card>
          );
        })}
      </div>

      {activeAuthBroker && (
        <Card className="border-[var(--color-warn-border)]">
          <CardHeader>
            <CardTitle className="flex items-center gap-2 text-base">
              <ShieldCheck className="h-4 w-4" />
              Complete Manual Sign-In — {activeAuthBroker.broker_name}
            </CardTitle>
            <CardDescription>
              Paste the one-time redirect token from your browser and confirm with your 6-Digit
              Phone Code (Authenticator App). Tokens are never stored in browser storage.
            </CardDescription>
          </CardHeader>
          <CardContent>
            <form onSubmit={(e) => void handleManualAuthSubmit(e)} className="grid gap-4 md:grid-cols-2">
              <div className="space-y-1.5">
                <Label htmlFor="manual-request-token">One-Time Redirect Token</Label>
                <Input
                  id="manual-request-token"
                  type="password"
                  value={requestToken}
                  onChange={(e) => setRequestToken(e.target.value)}
                  placeholder="Paste broker redirect token"
                  autoComplete="off"
                  required
                />
              </div>
              <div className="space-y-1.5">
                <Label htmlFor="manual-phone-code">6-Digit Phone Code (Authenticator App)</Label>
                <Input
                  id="manual-phone-code"
                  type="text"
                  inputMode="numeric"
                  pattern="[0-9]{6}"
                  maxLength={6}
                  value={phoneCode}
                  onChange={(e) => setPhoneCode(e.target.value)}
                  placeholder="123456"
                  autoComplete="one-time-code"
                  required
                />
              </div>
              <div className="flex gap-2 md:col-span-2">
                <Button type="submit" disabled={submitting}>
                  {submitting ? "Verifying..." : "Connect Broker Session"}
                </Button>
                <Button
                  type="button"
                  variant="ghost"
                  onClick={() => {
                    setActiveAuthBroker(null);
                    setRequestToken("");
                    setPhoneCode("");
                  }}
                >
                  Cancel
                </Button>
              </div>
            </form>
          </CardContent>
        </Card>
      )}

      <Card>
        <CardHeader>
          <CardTitle className="text-base">Broker Account Reconciliation Diffs</CardTitle>
          <CardDescription>
            Automated comparison of expected vs broker-reported positions, orders, cash, and
            margins.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Broker</TableHead>
                <TableHead>Check Type</TableHead>
                <TableHead>Symbol</TableHead>
                <TableHead className="text-right">Expected</TableHead>
                <TableHead className="text-right">Reported</TableHead>
                <TableHead>Status</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {diffs.map((d) => (
                <TableRow key={d.diff_id}>
                  <TableCell className="font-medium">{d.broker_name}</TableCell>
                  <TableCell className="text-xs">{d.kind}</TableCell>
                  <TableCell className="font-mono text-xs">{d.symbol}</TableCell>
                  <TableCell className="tabular-nums text-right">
                    {formatPaiseInr(d.expected_value_paise)}
                  </TableCell>
                  <TableCell className="tabular-nums text-right">
                    {formatPaiseInr(d.observed_value_paise)}
                  </TableCell>
                  <TableCell>
                    <Badge variant={d.status === "RECONCILED" ? "success" : "warning"}>
                      {d.status}
                    </Badge>
                  </TableCell>
                </TableRow>
              ))}
              {diffs.length === 0 && (
                <TableRow>
                  <TableCell colSpan={6} className="text-center text-sm text-muted-foreground">
                    All broker balances and positions match with zero discrepancies.
                  </TableCell>
                </TableRow>
              )}
            </TableBody>
          </Table>
        </CardContent>
      </Card>
    </div>
  );
}
