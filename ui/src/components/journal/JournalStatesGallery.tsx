import { AlertCircle, Inbox, RefreshCw, WifiOff } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";

export type JournalViewState = "loading" | "empty" | "error" | "offline" | "onboarding";

export interface JournalStatesGalleryProps {
  state: JournalViewState;
  message?: string;
  onRetry?: () => void;
}

/**
 * Covers Paper screen 08.3 (Onboarding, Empty, Loading Skeleton, Error & Offline states).
 */
export function JournalStatesGallery({ state, message, onRetry }: JournalStatesGalleryProps) {
  if (state === "loading") {
    return (
      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4" data-testid="journal-state-loading">
        {[1, 2, 3, 4].map((n) => (
          <Card key={n}>
            <CardContent className="space-y-2 p-4">
              <div className="h-3 w-24 animate-pulse rounded bg-muted" />
              <div className="h-6 w-32 animate-pulse rounded bg-muted" />
              <div className="h-2.5 w-20 animate-pulse rounded bg-muted" />
            </CardContent>
          </Card>
        ))}
      </div>
    );
  }

  const icon =
    state === "offline" ? (
      <WifiOff className="h-6 w-6 text-amber-400" />
    ) : state === "error" ? (
      <AlertCircle className="h-6 w-6 text-rose-400" />
    ) : (
      <Inbox className="h-6 w-6 text-muted-foreground" />
    );

  const title =
    state === "offline"
      ? "Connection Paused — Showing Cached View"
      : state === "error"
        ? "Could Not Load Trade Journal"
        : state === "onboarding"
          ? "Welcome to Your Trade Journal"
          : "No Trades Recorded for This Period";

  const detail =
    message ??
    (state === "onboarding"
      ? "Once automated intraday strategies close trades, exact rupee P&L, fees, timing analysis, and skipped-signal reports appear here automatically."
      : state === "offline"
        ? "Reconnecting automatically. Your sealed records remain safe on disk."
        : "Try clearing your date or mode filter to view earlier records.");

  return (
    <Card data-testid={`journal-state-${state}`}>
      <CardContent className="flex flex-col items-center gap-2 p-8 text-center">
        {icon}
        <h3 className="text-sm font-semibold">{title}</h3>
        <p className="max-w-md text-xs text-muted-foreground">{detail}</p>
        {onRetry && (
          <Button size="sm" variant="outline" className="mt-2" onClick={onRetry}>
            <RefreshCw className="mr-1.5 h-3.5 w-3.5" /> Retry
          </Button>
        )}
      </CardContent>
    </Card>
  );
}
