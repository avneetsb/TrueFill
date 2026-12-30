import { useCallback, useEffect, useState } from "react";
import { BarChart3, CheckCircle2, Download, Play, RefreshCw, ShieldAlert } from "lucide-react";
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
  formatStorageBytes,
  type AnalyticsGapDto,
  type CoverageSummaryDto,
  type FeedQualityDto,
  type OptionChainHealthDto,
  type ReadinessGatesResponseDto,
  type StorageHealthDto,
  type StorageTieringBreakdownDto,
  type WsLaneHealthRowDto,
} from "@/lib/api";

export interface DataAnalyticsInitialData {
  readiness?: ReadinessGatesResponseDto;
  coverage?: CoverageSummaryDto;
  gaps?: AnalyticsGapDto[];
  optionHealth?: OptionChainHealthDto[];
  feedQuality?: FeedQualityDto[];
  storageHealth?: StorageHealthDto;
  wsLaneHealth?: WsLaneHealthRowDto[];
  tiering?: StorageTieringBreakdownDto;
}

export interface DataAnalyticsProps {
  initialData?: DataAnalyticsInitialData;
  onError?: (msg: string) => void;
  onNotify?: (msg: string) => void;
}

function verdictBadgeVariant(verdict: string): "success" | "warning" | "destructive" {
  if (verdict === "PASS") return "success";
  if (verdict === "WARN") return "warning";
  return "destructive";
}

function verdictDisplayLabel(verdict: string): string {
  if (verdict === "PASS") return "Ready";
  if (verdict === "WARN") return "Warning";
  return "Blocked (Fail-Closed)";
}

function ratioPct(used: number, cap: number): number {
  if (cap <= 0) return 0;
  return Math.min(100, Number((BigInt(Math.max(0, Math.trunc(used))) * 100n) / BigInt(cap)));
}

export function DataAnalytics({ initialData, onError, onNotify }: DataAnalyticsProps) {
  const [readiness, setReadiness] = useState<ReadinessGatesResponseDto | null>(
    initialData?.readiness ?? null,
  );
  const [coverage, setCoverage] = useState<CoverageSummaryDto | null>(
    initialData?.coverage ?? null,
  );
  const [gaps, setGaps] = useState<AnalyticsGapDto[]>(initialData?.gaps ?? []);
  const [optionHealth, setOptionHealth] = useState<OptionChainHealthDto[]>(
    initialData?.optionHealth ?? [],
  );
  const [feedQuality, setFeedQuality] = useState<FeedQualityDto[]>(
    initialData?.feedQuality ?? [],
  );
  const [storageHealth, setStorageHealth] = useState<StorageHealthDto | null>(
    initialData?.storageHealth ?? null,
  );
  const [wsLaneHealth, setWsLaneHealth] = useState<WsLaneHealthRowDto[]>(
    initialData?.wsLaneHealth ?? [],
  );
  const [tiering, setTiering] = useState<StorageTieringBreakdownDto | null>(
    initialData?.tiering ?? null,
  );
  const [loading, setLoading] = useState(false);
  const [recomputing, setRecomputing] = useState(false);
  const [exportPreview, setExportPreview] = useState<string | null>(null);
  const [localError, setLocalError] = useState<string | null>(null);

  const loadAll = useCallback(async () => {
    setLoading(true);
    setLocalError(null);
    try {
      const [rRes, cRes, gRes, oRes, fRes, sRes, wRes, tRes] = await Promise.all([
        api.analyticsReadiness(),
        api.analyticsCoverageSummary(),
        api.analyticsGaps(),
        api.analyticsOptionChainHealth(),
        api.analyticsFeedQuality(),
        api.analyticsStorageHealth(),
        api.analyticsWsLaneHealth(),
        api.storageTieringBreakdown(),
      ]);
      setReadiness(rRes);
      setCoverage(cRes);
      setGaps(gRes);
      setOptionHealth(oRes);
      setFeedQuality(fRes);
      setStorageHealth(sRes);
      setWsLaneHealth(wRes);
      setTiering(tRes);
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Could not load data analytics";
      setLocalError(msg);
      onError?.(msg);
    } finally {
      setLoading(false);
    }
  }, [onError]);

  useEffect(() => {
    if (initialData === undefined) {
      void loadAll();
    }
  }, [initialData, loadAll]);

  const handleRecompute = async () => {
    setRecomputing(true);
    setLocalError(null);
    try {
      const snap = await api.recomputeAnalyticsReadiness();
      setReadiness(snap);
      onNotify?.("Four-stage data readiness gates recomputed.");
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Readiness recompute failed";
      setLocalError(msg);
      onError?.(msg);
    } finally {
      setRecomputing(false);
    }
  };

  const handleBackfill = async (gapId: string) => {
    setLocalError(null);
    try {
      await api.triggerGapBackfill(gapId);
      onNotify?.("Historical backfill job queued.");
      await loadAll();
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Could not start historical backfill";
      setLocalError(msg);
      onError?.(msg);
    }
  };

  const handleExport = async (format: "json" | "csv") => {
    setLocalError(null);
    try {
      const rep = await api.exportAnalyticsReport(format);
      setExportPreview(`${rep.filename}\n${rep.content}`);
      onNotify?.(`Generated ${rep.filename}.`);
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Report export failed";
      setLocalError(msg);
      onError?.(msg);
    }
  };

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="flex items-center gap-2 text-lg font-semibold tracking-tight">
            <BarChart3 className="h-5 w-5" />
            Data Analytics &amp; 4-Stage Readiness Gates
          </h2>
          <p className="text-sm text-muted-foreground">
            Fail-closed data readiness verdicts, historical coverage calendar, one-click gap
            backfill, option chain completeness, feed numeric health, and annual storage budget.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Button variant="outline" size="sm" onClick={() => void loadAll()} disabled={loading}>
            <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
            Refresh
          </Button>
          <Button size="sm" onClick={() => void handleRecompute()} disabled={recomputing}>
            <CheckCircle2 className="h-3.5 w-3.5" />
            {recomputing ? "Checking..." : "Recompute Readiness"}
          </Button>
          <Button variant="outline" size="sm" onClick={() => void handleExport("csv")}>
            <Download className="h-3.5 w-3.5" />
            Export CSV
          </Button>
        </div>
      </div>

      {localError && (
        <Alert variant="destructive">
          <AlertTitle>Data Analytics Notice</AlertTitle>
          <AlertDescription>{localError}</AlertDescription>
        </Alert>
      )}

      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        {(readiness?.stages ?? []).map((stage) => (
          <Card key={stage.stage} data-stage={stage.stage} data-verdict={stage.verdict}>
            <CardHeader className="pb-2">
              <div className="flex items-center justify-between gap-2">
                <CardTitle className="text-sm font-semibold">{stage.label}</CardTitle>
                <Badge variant={verdictBadgeVariant(stage.verdict)}>
                  {verdictDisplayLabel(stage.verdict)}
                </Badge>
              </div>
              <CardDescription className="tabular-nums">
                Coverage: {formatBpsPct(stage.coverage_bps)}
              </CardDescription>
            </CardHeader>
            <CardContent className="text-xs text-muted-foreground">
              {stage.blocking_reasons.length === 0 ? (
                <span>All automated checks passed.</span>
              ) : (
                <ul className="list-disc space-y-1 pl-4">
                  {stage.blocking_reasons.map((r, i) => (
                    <li key={i}>{r}</li>
                  ))}
                </ul>
              )}
            </CardContent>
          </Card>
        ))}
      </div>

      {coverage && (
        <Card>
          <CardHeader>
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <CardTitle className="text-base">Coverage Calendar Heatmap</CardTitle>
                <CardDescription>
                  Overall {formatBpsPct(coverage.overall_coverage_bps)} across{" "}
                  {coverage.total_symbols_tracked} symbols · Metadata-only scan overhead{" "}
                  {formatBpsPct(coverage.footer_scan_bytes_pct_bps)}.
                </CardDescription>
              </div>
              <Badge variant={coverage.open_actionable_gaps === 0 ? "success" : "warning"}>
                {coverage.open_actionable_gaps} Open Gap(s)
              </Badge>
            </div>
          </CardHeader>
          <CardContent>
            <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
              {coverage.calendar_days.map((day) => (
                <div key={day.trade_date} className="rounded-md border p-3 text-xs">
                  <div className="flex items-center justify-between">
                    <span className="font-mono font-medium">{day.trade_date}</span>
                    <Badge variant={day.coverage_bps >= 9_900 ? "success" : "warning"}>
                      {formatBpsPct(day.coverage_bps)}
                    </Badge>
                  </div>
                  <div className="mt-2 space-y-0.5 text-muted-foreground tabular-nums">
                    <div>Live ticks: {day.live_real_rows.toLocaleString("en-IN")}</div>
                    <div>Historical fills: {day.hist_real_rows.toLocaleString("en-IN")}</div>
                    <div>Compressed: {formatStorageBytes(day.bytes_compressed)}</div>
                  </div>
                </div>
              ))}
            </div>
          </CardContent>
        </Card>
      )}

      <div className="grid gap-6 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2 text-base">
              <ShieldAlert className="h-4 w-4" />
              Detected Data Gaps &amp; One-Click Backfill
            </CardTitle>
            <CardDescription>
              Exchange holidays are marked exempt automatically; actionable broker drops can be
              backfilled idempotently in one click.
            </CardDescription>
          </CardHeader>
          <CardContent>
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Date</TableHead>
                  <TableHead>Symbol</TableHead>
                  <TableHead>Type</TableHead>
                  <TableHead>Status</TableHead>
                  <TableHead className="text-right">Action</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {gaps.map((g) => (
                  <TableRow key={g.gap_id}>
                    <TableCell className="font-mono text-xs">{g.trade_date}</TableCell>
                    <TableCell className="font-mono text-xs">{g.canonical_id}</TableCell>
                    <TableCell className="text-xs">{g.gap_class}</TableCell>
                    <TableCell>
                      <Badge
                        variant={
                          g.holiday_exempt || g.status === "RESOLVED"
                            ? "secondary"
                            : g.status === "BACKFILL_QUEUED"
                              ? "warning"
                              : "destructive"
                        }
                      >
                        {g.status}
                      </Badge>
                    </TableCell>
                    <TableCell className="text-right">
                      {!g.holiday_exempt && g.status === "OPEN" ? (
                        <Button
                          size="sm"
                          variant="outline"
                          onClick={() => void handleBackfill(g.gap_id)}
                        >
                          <Play className="h-3.5 w-3.5" />
                          Backfill
                        </Button>
                      ) : (
                        <span className="text-xs text-muted-foreground">
                          {g.holiday_exempt ? "Holiday Exempt" : "Queued"}
                        </span>
                      )}
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle className="text-base">Option Chain ATM ± 10 Completeness</CardTitle>
            <CardDescription>
              Daily verification of surrounding Call/Put strike coverage, open interest, and quote
              integrity.
            </CardDescription>
          </CardHeader>
          <CardContent>
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Underlying</TableHead>
                  <TableHead>Expiry</TableHead>
                  <TableHead className="text-right">Strikes</TableHead>
                  <TableHead className="text-right">Coverage</TableHead>
                  <TableHead className="text-right">Crossed</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {optionHealth.map((row) => (
                  <TableRow key={`${row.underlying}-${row.expiry_date}`}>
                    <TableCell className="font-medium">{row.underlying}</TableCell>
                    <TableCell className="font-mono text-xs">{row.expiry_date}</TableCell>
                    <TableCell className="tabular-nums text-right">
                      {row.atm_pm10_present} / {row.atm_pm10_expected}
                    </TableCell>
                    <TableCell className="tabular-nums text-right">
                      {formatBpsPct(row.strike_coverage_bps)}
                    </TableCell>
                    <TableCell className="tabular-nums text-right">
                      {row.crossed_book_count}
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </CardContent>
        </Card>
      </div>

      <div className="grid gap-6 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle className="text-base">Feed Quality &amp; WebSocket Lane Health</CardTitle>
            <CardDescription>
              Broker decode latency, sequence integrity, and isolated execution lane zero-drop
              health.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-4">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Broker</TableHead>
                  <TableHead>Segment</TableHead>
                  <TableHead className="text-right">p50 / p99</TableHead>
                  <TableHead className="text-right">Seq Gaps</TableHead>
                  <TableHead className="text-right">Clips</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {feedQuality.map((fq) => (
                  <TableRow key={`${fq.broker_name}-${fq.segment}`}>
                    <TableCell className="font-medium">{fq.broker_name}</TableCell>
                    <TableCell className="text-xs">{fq.segment}</TableCell>
                    <TableCell className="tabular-nums text-right">
                      {fq.decode_p50_us} / {fq.decode_p99_us} µs
                    </TableCell>
                    <TableCell className="tabular-nums text-right">{fq.seq_gap_count}</TableCell>
                    <TableCell className="tabular-nums text-right">
                      {fq.float16_sat_count + fq.outlier_clamp_count}
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>

            {wsLaneHealth.length > 0 && (
              <div className="grid gap-2 sm:grid-cols-2">
                {wsLaneHealth.map((lane) => (
                  <div
                    key={`${lane.broker_name}-${lane.lane}`}
                    className="rounded-md border p-2.5 text-xs"
                  >
                    <div className="flex items-center justify-between font-medium">
                      <span>
                        {lane.broker_name} · {lane.lane}
                      </span>
                      <Badge variant={lane.drop_count === 0 ? "success" : "destructive"}>
                        {lane.drop_count} drops
                      </Badge>
                    </div>
                    <div className="mt-1 text-muted-foreground tabular-nums">
                      Shed: {lane.shed_count} · Failovers: {lane.failover_count} (max{" "}
                      {lane.max_failover_ms} ms)
                    </div>
                  </div>
                ))}
              </div>
            )}
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle className="text-base">Annual Storage Budget &amp; Tiering</CardTitle>
            <CardDescription>
              Projected annual compressed footprint vs 14.50 GB/yr target, 45.00 GB host cap, and
              under-100 MB/yr database metadata ceiling.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-4">
            {storageHealth && (
              <div className="space-y-3 text-xs">
                <div>
                  <div className="mb-1 flex justify-between">
                    <span>Annual Market Archive</span>
                    <span className="tabular-nums font-medium">
                      {formatStorageBytes(storageHealth.total_live_annual_bytes)} /{" "}
                      {formatStorageBytes(storageHealth.target_annual_bytes)}
                    </span>
                  </div>
                  <Progress
                    value={ratioPct(
                      storageHealth.total_live_annual_bytes,
                      storageHealth.host_cap_bytes,
                    )}
                    aria-label="Annual market archive vs 45 GB cap"
                  />
                </div>
                <div>
                  <div className="mb-1 flex justify-between">
                    <span>Database Metadata &amp; Statutory Tax Ledger</span>
                    <span className="tabular-nums font-medium">
                      {formatStorageBytes(storageHealth.pg_metadata_bytes)} /{" "}
                      {formatStorageBytes(storageHealth.pg_metadata_target_bytes)}
                    </span>
                  </div>
                  <Progress
                    value={ratioPct(
                      storageHealth.pg_metadata_bytes,
                      storageHealth.pg_metadata_target_bytes,
                    )}
                    aria-label="Database metadata budget"
                  />
                </div>
              </div>
            )}

            {tiering && (
              <div className="space-y-1.5 text-xs">
                {tiering.buckets.map((b) => (
                  <div
                    key={b.tier_name}
                    className="flex items-center justify-between rounded border px-2.5 py-1.5"
                  >
                    <div>
                      <div className="font-medium">{b.tier_name}</div>
                      <div className="text-[11px] text-muted-foreground">
                        {b.compression} · {b.retention_policy}
                      </div>
                    </div>
                    <span className="tabular-nums font-medium">
                      {formatStorageBytes(b.bytes_used)}
                    </span>
                  </div>
                ))}
              </div>
            )}
          </CardContent>
        </Card>
      </div>

      {exportPreview && (
        <Card>
          <CardHeader>
            <CardTitle className="text-sm">Exported Audit Report Preview</CardTitle>
          </CardHeader>
          <CardContent>
            <pre className="max-h-60 overflow-auto rounded-md border bg-muted p-3 font-mono text-xs">
              {exportPreview}
            </pre>
          </CardContent>
        </Card>
      )}
    </div>
  );
}
