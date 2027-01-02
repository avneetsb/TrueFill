import { AlertOctagon, Compass, Loader2, RefreshCw } from "lucide-react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";

export function MachineLoadingSkeleton() {
  return (
    <div className="space-y-4" aria-busy="true" aria-label="Loading machine diagnostics">
      <div className="flex items-center gap-2 text-sm text-muted-foreground">
        <Loader2 className="h-4 w-4 animate-spin" />
        <span>Checking processor, memory, storage, and encrypted backup drives...</span>
      </div>
      <div className="grid gap-3 md:grid-cols-3">
        {[1, 2, 3].map((k) => (
          <div key={k} className="h-28 animate-pulse rounded-lg border bg-muted/40" />
        ))}
      </div>
      <div className="h-40 animate-pulse rounded-lg border bg-muted/30" />
    </div>
  );
}

export function MachineFirstTimeWizard({
  onDetectHost,
  onOpenExportModal,
}: {
  onDetectHost: () => Promise<void>;
  onOpenExportModal: () => void;
}) {
  return (
    <Card className="border-primary/40 bg-primary/5">
      <CardHeader>
        <CardTitle className="flex items-center gap-2 text-base">
          <Compass className="h-5 w-5 text-primary" />
          First-Time Machine Setup
        </CardTitle>
        <CardDescription>
          TrueFill sizes buffers, cache caps, and backup schedules automatically for this computer.
        </CardDescription>
      </CardHeader>
      <CardContent className="space-y-3 text-sm">
        <ol className="list-decimal space-y-1.5 pl-5 text-xs text-muted-foreground">
          <li>Detect processor, memory, and free disk space.</li>
          <li>Plug in an encrypted USB backup drive and create your first portable copy.</li>
          <li>Run the read-only safety checks and verify your restore drill passes.</li>
        </ol>
        <div className="flex flex-wrap gap-2 pt-1">
          <Button type="button" onClick={() => void onDetectHost()}>
            <RefreshCw className="h-4 w-4" />
            Detect This Machine
          </Button>
          <Button type="button" variant="outline" onClick={onOpenExportModal}>
            Create First Encrypted Backup
          </Button>
        </div>
      </CardContent>
    </Card>
  );
}

export function ChecksumMismatchAlert({
  message,
  onRetryVerify,
}: {
  message: string;
  onRetryVerify: () => Promise<void>;
}) {
  return (
    <Alert variant="destructive" role="alert">
      <AlertOctagon className="h-4 w-4" />
      <AlertTitle>Backup Verification Failed — Safety Stop Active</AlertTitle>
      <AlertDescription className="mt-1 space-y-2 text-xs">
        <p>{message}</p>
        <p>TrueFill refused to restore this file or overwrite your active session lock.</p>
        <Button type="button" size="sm" variant="outline" onClick={() => void onRetryVerify()}>
          Re-Check Backup Integrity
        </Button>
      </AlertDescription>
    </Alert>
  );
}
