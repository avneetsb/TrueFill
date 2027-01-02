import { useState } from "react";
import {
  AlertTriangle,
  CheckCircle2,
  Download,
  Info,
  RefreshCw,
  ShieldAlert,
  ShieldCheck,
  X,
} from "lucide-react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Progress } from "@/components/ui/progress";
import {
  formatBpsPct,
  type CoverageSummaryDto,
  type ReadinessGatesResponseDto,
  type ReadinessStageDto,
} from "@/lib/api";

function verdictVariant(verdict: string): "success" | "warning" | "destructive" {
  if (verdict === "PASS") return "success";
  if (verdict === "WARN") return "warning";
  return "destructive";
}

function verdictText(verdict: string): string {
  if (verdict === "PASS") return "Ready";
  if (verdict === "WARN") return "Warning";
  return "Blocked (Fail-Closed)";
}

export interface ReadinessGatesSectionProps {
  readiness: ReadinessGatesResponseDto | null;
  coverage: CoverageSummaryDto | null;
  openGapCount: number;
  loading: boolean;
  recomputing: boolean;
  scanning: boolean;
  liveConnected: boolean;
  onRecompute: () => void;
  onScan: () => void;
  onOpenExport: () => void;
  onNavigateGaps: () => void;
  onRestoreIntegrity: () => void;
}

export function ReadinessGatesSection({
  readiness,
  coverage,
  openGapCount,
  loading,
  recomputing,
  scanning,
  liveConnected,
  onRecompute,
  onScan,
  onOpenExport,
  onNavigateGaps,
  onRestoreIntegrity,
}: ReadinessGatesSectionProps) {
  const [inspectStage, setInspectStage] = useState<ReadinessStageDto | null>(null);
  const stages = readiness?.stages ?? [];
  const alerts = readiness?.anomaly_alerts ?? [];
  const p0Alerts = alerts.filter((a) => a.severity === "P0");
  const totalGapMins = Math.round((coverage?.total_gap_duration_secs ?? 0) / 60);

  return (
    <div className="space-y-4">
      <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
        <div>
          <div className="flex flex-wrap items-center gap-2">
            <h2 className="text-xl font-semibold tracking-tight">Data Analytics &amp; Readiness</h2>
            <Badge variant={coverage?.scan_state === "CORRUPT" ? "destructive" : "success"}>
              {coverage?.scan_state === "CORRUPT" ? "Integrity Alert" : "Archive Verified"}
            </Badge>
            <Badge variant={liveConnected ? "secondary" : "outline"}>
              {liveConnected ? "Live updates on" : "Snapshot mode"}
            </Badge>
          </div>
          <p className="mt-1 text-xs text-muted-foreground">
            Last checked: {coverage?.last_checked_ist ?? "Today 08:40 IST"} · Fail-closed safety
            keeps live trading locked whenever any required check fails.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Button variant="outline" size="sm" onClick={onScan} disabled={scanning || loading}>
            <RefreshCw className={scanning ? "mr-1.5 h-3.5 w-3.5 animate-spin" : "mr-1.5 h-3.5 w-3.5"} />
            Scan Archive
          </Button>
          <Button variant="outline" size="sm" onClick={onRecompute} disabled={recomputing || loading}>
            <ShieldCheck className="mr-1.5 h-3.5 w-3.5" />
            {recomputing ? "Recomputing..." : "Recompute Gates"}
          </Button>
          <Button size="sm" onClick={onOpenExport}>
            <Download className="mr-1.5 h-3.5 w-3.5" />
            Export Report
          </Button>
        </div>
      </div>

      {/* P0 Blocked Banner */}
      {p0Alerts.map((a) => (
        <Alert key={a.alert_id} variant="destructive" data-testid="p0-blocked-banner">
          <ShieldAlert className="h-4 w-4" />
          <AlertTitle>{a.title}</AlertTitle>
          <AlertDescription className="mt-1 flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
            <span>{a.summary}</span>
            {a.kind === "CHECKSUM_MISMATCH" ? (
              <Button size="sm" variant="destructive" onClick={onRestoreIntegrity}>
                {a.action_label ?? "Restore Backup"}
              </Button>
            ) : (
              <Button size="sm" variant="outline" onClick={onNavigateGaps}>
                {a.action_label ?? "View Gaps"}
              </Button>
            )}
          </AlertDescription>
        </Alert>
      ))}

      {/* 4 Summary KPI Tiles */}
      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
        <Card>
          <CardHeader className="pb-2">
            <CardDescription>Overall Coverage (30d)</CardDescription>
            <CardTitle className="font-mono text-2xl">
              {formatBpsPct(coverage?.overall_coverage_bps ?? 0)}
            </CardTitle>
          </CardHeader>
          <CardContent>
            <Progress value={(coverage?.overall_coverage_bps ?? 0) / 100} className="h-1.5" />
          </CardContent>
        </Card>
        <Card>
          <CardHeader className="pb-2">
            <CardDescription>Symbols Tracked</CardDescription>
            <CardTitle className="font-mono text-2xl">{coverage?.total_symbols_tracked ?? 0}</CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">
            {coverage?.last_scan_files ?? 0} archive files verified
          </CardContent>
        </Card>
        <Card>
          <CardHeader className="pb-2">
            <CardDescription>Open Actionable Gaps</CardDescription>
            <CardTitle className="font-mono text-2xl">{openGapCount}</CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">
            {totalGapMins} min total · holidays skipped
          </CardContent>
        </Card>
        <Card>
          <CardHeader className="pb-2">
            <CardDescription>Footer Scan Efficiency</CardDescription>
            <CardTitle className="font-mono text-2xl">
              {formatBpsPct(coverage?.footer_scan_bytes_pct_bps ?? 0)}
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">
            Bytes read vs full archive size
          </CardContent>
        </Card>
      </div>

      {/* 4-Stage Readiness Gate Cards */}
      <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
        {stages.map((stage) => {
          const checks = stage.checks ?? [];
          const passed = checks.filter((c) => c.passed).length;
          return (
            <Card
              key={stage.stage}
              className="flex flex-col justify-between"
              data-testid={`readiness-stage-${stage.stage}`}
            >
              <CardHeader className="pb-2">
                <div className="flex items-start justify-between gap-2">
                  <CardTitle className="text-sm font-semibold">{stage.label}</CardTitle>
                  <Badge variant={verdictVariant(stage.verdict)}>{verdictText(stage.verdict)}</Badge>
                </div>
                <CardDescription className="text-xs">
                  {stage.plain_english_meaning ??
                    "Automated safety checks govern whether this stage may run."}
                </CardDescription>
              </CardHeader>
              <CardContent className="space-y-3">
                <div className="space-y-1">
                  <div className="flex items-center justify-between text-xs">
                    <span className="text-muted-foreground">Coverage</span>
                    <span className="font-mono font-medium">{formatBpsPct(stage.coverage_bps)}</span>
                  </div>
                  <Progress value={stage.coverage_bps / 100} className="h-1.5" />
                </div>
                {checks.length > 0 && (
                  <p className="text-xs text-muted-foreground">
                    Checks passing:{" "}
                    <span className="font-mono font-medium text-foreground">
                      {passed}/{checks.length}
                    </span>
                  </p>
                )}
                {stage.blocking_reasons.length > 0 && (
                  <ul className="space-y-1 text-xs text-destructive">
                    {stage.blocking_reasons.slice(0, 2).map((reason) => (
                      <li key={reason} className="flex items-start gap-1.5">
                        <AlertTriangle className="mt-0.5 h-3 w-3 shrink-0" />
                        <span>{reason}</span>
                      </li>
                    ))}
                  </ul>
                )}
                <div className="flex flex-wrap gap-2 pt-1">
                  <Button
                    variant="outline"
                    size="sm"
                    className="text-xs"
                    onClick={() => setInspectStage(stage)}
                  >
                    Inspect Rules
                  </Button>
                  {stage.remediation_action && stage.verdict !== "PASS" && (
                    <Button size="sm" variant="secondary" className="text-xs" onClick={onNavigateGaps}>
                      {stage.remediation_action}
                    </Button>
                  )}
                </div>
              </CardContent>
            </Card>
          );
        })}
      </div>

      {/* Stage-4 Control Plane Checks Strip */}
      {(readiness?.control_plane_checks?.length ?? 0) > 0 && (
        <Card data-testid="control-plane-strip">
          <CardHeader className="pb-2">
            <CardTitle className="text-sm">Live Trading Safety Pre-Flight Checks</CardTitle>
            <CardDescription className="text-xs">
              Live status across vault, brokers, static IP, account lockout protection, and log
              storage.
            </CardDescription>
          </CardHeader>
          <CardContent className="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
            {readiness?.control_plane_checks.map((chk) => (
              <div
                key={chk.check_key}
                className="flex items-start justify-between gap-2 rounded-md border p-2.5 text-xs"
              >
                <div className="space-y-0.5">
                  <p className="font-medium">{chk.label}</p>
                  <p className="text-muted-foreground">{chk.detail}</p>
                </div>
                <Badge variant={chk.verdict === "PASS" ? "success" : chk.verdict === "WARN" ? "warning" : "destructive"}>
                  {chk.verdict === "PASS" ? "OK" : chk.verdict === "WARN" ? "Warn" : "Blocked"}
                </Badge>
              </div>
            ))}
          </CardContent>
        </Card>
      )}

      {/* Diagnostic Edge-Case Cards (13.2) */}
      {alerts.filter((a) => a.severity !== "P0").length > 0 && (
        <div className="grid gap-3 md:grid-cols-3">
          {alerts
            .filter((a) => a.severity !== "P0")
            .slice(0, 3)
            .map((a) => (
              <Card key={a.alert_id} className="bg-muted/20">
                <CardContent className="flex items-start gap-2.5 p-3 text-xs">
                  {a.severity === "INFO" ? (
                    <Info className="mt-0.5 h-4 w-4 shrink-0 text-primary" />
                  ) : (
                    <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-amber-500" />
                  )}
                  <div className="space-y-0.5">
                    <p className="font-medium">{a.title}</p>
                    <p className="text-muted-foreground">{a.summary}</p>
                  </div>
                </CardContent>
              </Card>
            ))}
        </div>
      )}

      {/* Gate Rules Inspector Drawer */}
      {inspectStage && (
        <div
          className="fixed inset-0 z-50 flex justify-end bg-black/40"
          role="dialog"
          aria-modal="true"
          data-testid="gate-inspector-drawer"
        >
          <div className="flex h-full w-full max-w-md flex-col border-l bg-background p-5 shadow-xl">
            <div className="flex items-center justify-between border-b pb-3">
              <div>
                <h3 className="text-base font-semibold">{inspectStage.label} Rules Inspector</h3>
                <p className="text-xs text-muted-foreground">
                  Snapshot expires: {inspectStage.expires_at}
                </p>
              </div>
              <Button variant="ghost" size="icon" onClick={() => setInspectStage(null)} aria-label="Close drawer">
                <X className="h-4 w-4" />
              </Button>
            </div>
            <div className="mt-4 flex-1 space-y-2.5 overflow-y-auto">
              {(inspectStage.checks ?? []).length === 0 ? (
                <p className="text-xs text-muted-foreground">
                  No granular rule breakdown returned for this snapshot.
                </p>
              ) : (
                inspectStage.checks?.map((c) => (
                  <div key={c.check_key} className="rounded-md border p-3 text-xs">
                    <div className="flex items-center justify-between gap-2">
                      <span className="font-medium">{c.label}</span>
                      <Badge variant={c.passed ? "success" : c.blocking ? "destructive" : "warning"}>
                        {c.passed ? "Pass" : c.blocking ? "Blocking" : "Warning"}
                      </Badge>
                    </div>
                    <div className="mt-1.5 flex items-center justify-between font-mono text-[11px] text-muted-foreground">
                      <span>Required: {c.required_display}</span>
                      <span>Actual: {c.actual_display}</span>
                    </div>
                  </div>
                ))
              )}
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
