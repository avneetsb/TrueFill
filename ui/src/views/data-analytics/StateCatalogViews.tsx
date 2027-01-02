import { AlertTriangle, CheckCircle2, FolderSearch, RefreshCw, ShieldAlert } from "lucide-react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Progress } from "@/components/ui/progress";

export function AnalyticsLoadingSkeleton() {
  return (
    <div className="space-y-4" data-testid="analytics-loading-skeleton" aria-busy="true">
      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
        {[0, 1, 2, 3].map((i) => (
          <div key={i} className="h-24 animate-pulse rounded-lg border bg-muted/40" />
        ))}
      </div>
      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
        {[0, 1, 2, 3].map((i) => (
          <div key={i} className="h-44 animate-pulse rounded-lg border bg-muted/40" />
        ))}
      </div>
      <div className="h-64 animate-pulse rounded-lg border bg-muted/40" />
    </div>
  );
}

export function FirstTimeScanWizard({
  scanning,
  onStartScan,
}: {
  scanning: boolean;
  onStartScan: () => void;
}) {
  const steps = [
    {
      num: "1",
      title: "Check saved market archive",
      detail: "Reads only compact file headers so scanning finishes fast without copying raw ticks.",
    },
    {
      num: "2",
      title: "Spot any missing trading intervals",
      detail: "Official exchange holidays are automatically skipped so you only see actionable gaps.",
    },
    {
      num: "3",
      title: "Verify all 4 readiness stages",
      detail: "Confirms Backtesting, Model Training, Paper Trading, and Live Trading are safe to run.",
    },
  ];
  return (
    <Card className="border-primary/30" data-testid="first-time-scan-wizard">
      <CardHeader>
        <div className="flex items-center gap-2">
          <FolderSearch className="h-5 w-5 text-primary" />
          <CardTitle className="text-lg">Run your first data check</CardTitle>
        </div>
        <CardDescription>
          No archive scan has completed yet. Real-money trading stays safely locked until your saved
          market history passes verification.
        </CardDescription>
      </CardHeader>
      <CardContent className="space-y-4">
        <div className="grid gap-3 md:grid-cols-3">
          {steps.map((s) => (
            <div key={s.num} className="rounded-lg border bg-card p-3">
              <div className="mb-1 flex items-center gap-2">
                <Badge variant="secondary" className="font-mono">
                  {s.num}
                </Badge>
                <span className="text-sm font-medium">{s.title}</span>
              </div>
              <p className="text-xs text-muted-foreground">{s.detail}</p>
            </div>
          ))}
        </div>
        <Button onClick={onStartScan} disabled={scanning}>
          <RefreshCw className={scanning ? "mr-2 h-4 w-4 animate-spin" : "mr-2 h-4 w-4"} />
          {scanning ? "Scanning archive..." : "Start first data check"}
        </Button>
      </CardContent>
    </Card>
  );
}

export function PartialArchiveBanner({
  checkedPct,
  detail,
}: {
  checkedPct: number;
  detail: string;
}) {
  return (
    <Alert data-testid="partial-archive-banner">
      <AlertTriangle className="h-4 w-4" />
      <AlertTitle>Archive check in progress ({checkedPct}%)</AlertTitle>
      <AlertDescription className="mt-1 space-y-2">
        <p className="text-xs">{detail}</p>
        <Progress value={checkedPct} className="h-2" />
      </AlertDescription>
    </Alert>
  );
}

export function ErrorRecoveryCard({
  message,
  corruptFiles,
  busy,
  onRetry,
  onRestore,
}: {
  message: string;
  corruptFiles: number;
  busy: boolean;
  onRetry: () => void;
  onRestore: () => void;
}) {
  return (
    <Card className="border-destructive/50 bg-destructive/5" data-testid="error-recovery-card">
      <CardHeader>
        <div className="flex items-center gap-2 text-destructive">
          <ShieldAlert className="h-5 w-5" />
          <CardTitle className="text-base">
            {corruptFiles > 0
              ? "Archive integrity issue detected — safety lock active"
              : "Could not verify data readiness"}
          </CardTitle>
        </div>
        <CardDescription className="text-foreground/80">{message}</CardDescription>
      </CardHeader>
      <CardContent className="flex flex-wrap items-center gap-2">
        <Button variant="outline" size="sm" onClick={onRetry} disabled={busy}>
          <RefreshCw className="mr-1.5 h-3.5 w-3.5" />
          Retry check
        </Button>
        {corruptFiles > 0 && (
          <Button variant="destructive" size="sm" onClick={onRestore} disabled={busy}>
            <CheckCircle2 className="mr-1.5 h-3.5 w-3.5" />
            Restore from verified backup
          </Button>
        )}
      </CardContent>
    </Card>
  );
}
