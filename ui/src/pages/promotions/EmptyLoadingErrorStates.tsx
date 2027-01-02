import { AlertTriangle, CheckCircle2, RefreshCw, ShieldAlert } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";

export function PromotionsLoadingSkeleton() {
  return (
    <div className="space-y-4" aria-label="Loading live promotions">
      <div className="grid grid-cols-1 gap-3 md:grid-cols-3">
        {[1, 2, 3].map((idx) => (
          <div
            key={idx}
            className="h-24 animate-pulse rounded-lg border border-border/60 bg-muted/30"
          />
        ))}
      </div>
      <div className="h-64 animate-pulse rounded-lg border border-border/60 bg-muted/20" />
    </div>
  );
}

export function PromotionsEmptyOnboarding({
  onRecheckCash,
}: {
  onRecheckCash: () => void;
}) {
  return (
    <Card className="border-dashed border-border/80 bg-card/60">
      <CardHeader>
        <CardTitle className="text-lg">No strategies ready for live review yet</CardTitle>
        <CardDescription>
          Every strategy must prove itself in practice trading before asking for real capital.
        </CardDescription>
      </CardHeader>
      <CardContent className="space-y-4">
        <div className="grid grid-cols-1 gap-3 md:grid-cols-3">
          {[
            {
              step: "1. Practice Tracking",
              desc: "Run at least 10 days and 30 practice trades with steady fills.",
            },
            {
              step: "2. 11 Safety Checks",
              desc: "System checks drawdown, costs, cash cushion, and rule matches.",
            },
            {
              step: "3. Phone Code Sign-Off",
              desc: "Confirm with your 6-digit phone code to start at Small Live.",
            },
          ].map((item) => (
            <div
              key={item.step}
              className="rounded-lg border border-border/60 bg-background/60 p-3"
            >
              <div className="flex items-center gap-2 text-sm font-medium">
                <CheckCircle2 className="h-4 w-4 text-emerald-400" />
                {item.step}
              </div>
              <p className="mt-1 text-xs text-muted-foreground">{item.desc}</p>
            </div>
          ))}
        </div>
        <Button variant="outline" size="sm" onClick={onRecheckCash}>
          <RefreshCw className="mr-1.5 h-3.5 w-3.5" />
          Recheck broker cash
        </Button>
      </CardContent>
    </Card>
  );
}

export function PromotionsErrorBanner({
  message,
  onRetry,
}: {
  message: string;
  onRetry?: () => void;
}) {
  return (
    <div
      role="alert"
      className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-red-500/40 bg-red-500/10 px-4 py-3 text-sm text-red-200"
    >
      <div className="flex items-center gap-2">
        <ShieldAlert className="h-4 w-4 shrink-0 text-red-400" />
        <span>{message}</span>
      </div>
      {onRetry ? (
        <Button variant="outline" size="sm" onClick={onRetry}>
          Try again
        </Button>
      ) : null}
    </div>
  );
}

export function ApprovalSaveErrorNotice({ message }: { message: string }) {
  return (
    <div
      role="alert"
      className="flex items-start gap-2 rounded-md border border-amber-500/40 bg-amber-500/10 px-3 py-2 text-xs text-amber-200"
    >
      <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0 text-amber-400" />
      <span>{message} For your safety, your 6-digit phone code has been cleared.</span>
    </div>
  );
}
