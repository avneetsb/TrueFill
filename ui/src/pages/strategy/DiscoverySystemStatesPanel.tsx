import { CheckCircle2, Clock, Loader2, RotateCcw } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import type { DiscoverySystemStates } from "@/pages/strategy/types";

export interface DiscoverySystemStatesPanelProps {
  systemStates: DiscoverySystemStates;
  retrying?: boolean;
  onResumeCheckpoint: (campaignId: string) => void;
  onOpenStartRun: () => void;
}

const WIZARD_STEPS = [
  { step: 1, title: "Connect historical market data", detail: "5-year clean bars synced across NSE, BSE, and MCX." },
  { step: 2, title: "Choose broker segment & safety caps", detail: "Assign Dhan F&O, Zerodha Stocks, or Fyers Commodities." },
  { step: 3, title: "Run overnight paper discovery", detail: "Tests thousands of ideas safely with zero real orders sent." },
];

export function DiscoverySystemStatesPanel({
  systemStates,
  retrying = false,
  onResumeCheckpoint,
  onOpenStartRun,
}: DiscoverySystemStatesPanelProps) {
  return (
    <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
      <Card>
        <CardHeader className="pb-3">
          <div className="flex items-center justify-between gap-2">
            <CardTitle className="text-base">First-Run Setup Wizard</CardTitle>
            <Badge variant="outline">
              {systemStates.market_data_ready ? "Ready" : `${systemStates.sync_progress_pct}% Synced`}
            </Badge>
          </div>
          <CardDescription>
            Three simple steps before your first automated discovery campaign begins.
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-3">
          {WIZARD_STEPS.map((item) => {
            const done = systemStates.wizard_step >= item.step;
            return (
              <div
                key={item.step}
                className="flex items-start gap-3 rounded-lg border border-border/60 bg-muted/20 p-3"
              >
                {done ? (
                  <CheckCircle2 className="h-4 w-4 text-emerald-400 mt-0.5 shrink-0" />
                ) : (
                  <Clock className="h-4 w-4 text-muted-foreground mt-0.5 shrink-0" />
                )}
                <div className="min-w-0">
                  <div className="text-sm font-medium">
                    Step {item.step}: {item.title}
                  </div>
                  <p className="text-xs text-muted-foreground mt-0.5">{item.detail}</p>
                </div>
              </div>
            );
          })}
          <Button size="sm" onClick={onOpenStartRun}>
            Start Discovery Run
          </Button>
        </CardContent>
      </Card>

      <div className="space-y-4">
        <Card>
          <CardHeader className="pb-2">
            <CardTitle className="text-base">Interrupted Run Recovery</CardTitle>
            <CardDescription>
              Discovery automatically saves progress before the morning cutoff so no work is lost.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-3 text-sm">
            {systemStates.has_resumable_checkpoint && systemStates.resumable_campaign_id ? (
              <>
                <div className="rounded-md border border-sky-500/40 bg-sky-500/10 p-3 text-xs">
                  <div className="font-semibold text-sky-300">
                    Saved Checkpoint: Batch {systemStates.last_checkpoint_batch} /{" "}
                    {systemStates.checkpoint_total_batches}
                  </div>
                  <p className="text-muted-foreground mt-1">{systemStates.checkpoint_message}</p>
                </div>
                <Button
                  size="sm"
                  disabled={retrying}
                  onClick={() => onResumeCheckpoint(systemStates.resumable_campaign_id ?? "")}
                >
                  {retrying ? (
                    <Loader2 className="h-3.5 w-3.5 mr-1 animate-spin" />
                  ) : (
                    <RotateCcw className="h-3.5 w-3.5 mr-1" />
                  )}
                  Resume from Checkpoint
                </Button>
              </>
            ) : (
              <div className="rounded-md border border-emerald-500/40 bg-emerald-500/10 p-3 text-xs text-emerald-300">
                {systemStates.checkpoint_message}
              </div>
            )}
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-2">
            <CardTitle className="text-base">Market Data Sync Status</CardTitle>
            <CardDescription>Waiting-for-data indicator and live loading placeholder preview.</CardDescription>
          </CardHeader>
          <CardContent className="space-y-2">
            <div className="flex items-center justify-between text-xs">
              <span>Historical bars readiness</span>
              <span className="font-semibold tabular-nums">{systemStates.sync_progress_pct}%</span>
            </div>
            <div className="h-2 w-full overflow-hidden rounded-full bg-muted">
              <div
                className="h-full rounded-full bg-emerald-500 transition-all"
                style={{ width: `${systemStates.sync_progress_pct}%` }}
              />
            </div>
          </CardContent>
        </Card>
      </div>
    </div>
  );
}
