import { AlertTriangle, RefreshCw, ShieldAlert, Wallet } from "lucide-react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { formatBpsPct, formatPaiseInr } from "@/lib/api";
import type { DiscoveryEdgeCases } from "@/pages/strategy/types";

export interface ZeroWinnersAndEdgeCasesPanelProps {
  edgeCases: DiscoveryEdgeCases;
  onReviewCalibration: () => void;
  onStartRelaxedRun: () => void;
}

export function ZeroWinnersAndEdgeCasesPanel({
  edgeCases,
  onReviewCalibration,
  onStartRelaxedRun,
}: ZeroWinnersAndEdgeCasesPanelProps) {
  return (
    <div className="space-y-4">
      <Alert className="border-amber-500/40 bg-amber-500/10">
        <ShieldAlert className="h-4 w-4 text-amber-400" />
        <AlertTitle>{edgeCases.overfit_alert_title}</AlertTitle>
        <AlertDescription className="space-y-2">
          <p>{edgeCases.overfit_alert_detail}</p>
          <div className="flex items-center gap-3 text-xs">
            <span className="text-muted-foreground">Safety strictness</span>
            <div className="h-2 flex-1 max-w-xs overflow-hidden rounded-full bg-muted">
              <div
                className="h-full rounded-full bg-amber-400"
                style={{ width: `${edgeCases.strictness_pct}%` }}
              />
            </div>
            <span className="font-semibold tabular-nums">{edgeCases.strictness_pct}%</span>
          </div>
        </AlertDescription>
      </Alert>

      <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
        <Card className="border-border/80">
          <CardHeader className="pb-2">
            <CardTitle className="text-base inline-flex items-center gap-2">
              <Wallet className="h-4 w-4 text-amber-400" />
              Capital Readiness Check
            </CardTitle>
            <CardDescription>
              Compares each passing idea against live broker cash balance before graduation.
            </CardDescription>
          </CardHeader>
          <CardContent className="text-sm space-y-2">
            {edgeCases.total_cash_shortfall_paise > 0 ? (
              <div className="rounded-md border border-amber-500/40 bg-amber-500/10 p-3">
                <div className="font-semibold text-amber-300">
                  Shortfall: {formatPaiseInr(edgeCases.total_cash_shortfall_paise)}
                </div>
                <p className="text-xs text-muted-foreground mt-1">
                  Largest gap on {edgeCases.shortfall_broker ?? "assigned broker"}. Paper trading remains available with zero real capital at risk.
                </p>
              </div>
            ) : (
              <div className="rounded-md border border-emerald-500/40 bg-emerald-500/10 p-3 text-emerald-300">
                All broker cash minimums are comfortably covered for 1-lot sizing.
              </div>
            )}
          </CardContent>
        </Card>

        <Card className="border-border/80">
          <CardHeader className="pb-2">
            <CardTitle className="text-base inline-flex items-center gap-2">
              <AlertTriangle className="h-4 w-4 text-sky-400" />
              Fill Realism Calibration
            </CardTitle>
            <CardDescription>
              Checks whether real-world fill slippage has drifted above simulated backtest assumptions.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-3 text-sm">
            <p className="text-xs text-muted-foreground">
              {edgeCases.calibration_summary ??
                "Simulated slippage matches recent broker fills closely."}
            </p>
            <div className="flex items-center justify-between gap-2">
              <span className="text-xs font-medium">
                {edgeCases.calibration_drift_pending
                  ? `Review needed (${edgeCases.calibration_version ?? "latest"})`
                  : "Up to date"}
              </span>
              <Button size="sm" variant="outline" onClick={onReviewCalibration}>
                <RefreshCw className="h-3.5 w-3.5 mr-1" />
                Review Fill Calibration
              </Button>
            </div>
          </CardContent>
        </Card>
      </div>

      <Card>
        <CardHeader className="pb-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <CardTitle className="text-base">Why Rejected Ideas Did Not Pass</CardTitle>
              <CardDescription>
                Even when a discovery run yields zero winners, your account stays protected from weak rules.
              </CardDescription>
            </div>
            <Button size="sm" variant="secondary" onClick={onStartRelaxedRun}>
              Start New Discovery Run
            </Button>
          </div>
        </CardHeader>
        <CardContent className="space-y-3">
          {edgeCases.rejection_buckets.map((bucket) => (
            <div key={bucket.label} className="space-y-1">
              <div className="flex items-center justify-between text-xs">
                <span className="font-medium">{bucket.label}</span>
                <span className="tabular-nums text-muted-foreground">
                  {bucket.count} ideas ({formatBpsPct(bucket.share_bps)})
                </span>
              </div>
              <div className="h-2 w-full overflow-hidden rounded-full bg-muted">
                <div
                  className="h-full rounded-full bg-rose-500/70"
                  style={{ width: `${Math.max(4, Math.round(bucket.share_bps / 100))}%` }}
                />
              </div>
              <p className="text-[11px] text-muted-foreground">{bucket.explanation}</p>
            </div>
          ))}
        </CardContent>
      </Card>
    </div>
  );
}
