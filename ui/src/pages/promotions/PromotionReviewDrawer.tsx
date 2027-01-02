import { useState } from "react";
import { CheckCircle2, PauseOctagon, ShieldCheck, X, XCircle } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import type { GovMatrixCellDto } from "@/lib/api";
import { ApprovalSaveErrorNotice } from "./EmptyLoadingErrorStates";
import { ReadinessDonutSvg } from "./ReadinessDonutSvg";
import {
  checksPassCount,
  formatBpsPct,
  formatPaiseToInr,
  plainStageLabel,
  stageBadgeTone,
} from "./types";

interface PromotionReviewDrawerProps {
  cell: GovMatrixCellDto;
  submitting?: boolean;
  errorMessage?: string | null;
  onClose: () => void;
  onApprove: (totpCode: string, notes: string) => Promise<boolean>;
  onReject: (notes: string) => Promise<boolean>;
  onBrake: (targetStage: "DRAIN_ONLY" | "RETIRED") => void;
}

/**
 * Paper `10.1` / `10.7` — Slide-over Promotion Review Drawer with 11-item safety checklist,
 * readiness donut, offline 6-digit phone code sign-off, and zero-code brake.
 */
export function PromotionReviewDrawer({
  cell,
  submitting = false,
  errorMessage = null,
  onClose,
  onApprove,
  onReject,
  onBrake,
}: PromotionReviewDrawerProps) {
  const [totpCode, setTotpCode] = useState("");
  const [notes, setNotes] = useState("");
  const [localError, setLocalError] = useState<string | null>(null);

  const passedCount = checksPassCount(cell.checks);
  const totalCount = cell.checks.length || 11;
  const displayError = localError ?? errorMessage;

  const handleApproveClick = async () => {
    setLocalError(null);
    if (!cell.machine_checks_passed) return;
    if (totpCode.trim().length < 6) {
      setLocalError("Enter your 6-digit phone code from your authenticator app.");
      return;
    }
    const ok = await onApprove(totpCode.trim(), notes.trim());
    if (!ok) {
      // Clear phone code on any approval save error per Paper 10.3.
      setTotpCode("");
    }
  };

  const handleRejectClick = async () => {
    setLocalError(null);
    await onReject(notes.trim() || "Held for more practice data");
  };

  return (
    <Card
      data-testid="promotion-dossier-drawer"
      className="border-border/80 bg-card shadow-xl"
    >
      <CardHeader className="flex flex-row items-start justify-between gap-3 pb-3">
        <div className="space-y-1">
          <div className="flex flex-wrap items-center gap-2">
            <CardTitle className="text-lg">{cell.strategy_name}</CardTitle>
            <Badge variant={stageBadgeTone(cell.stage)}>
              {plainStageLabel(cell.stage)}
            </Badge>
          </div>
          <CardDescription>
            {cell.broker_label} · {cell.symbol} · Cap {formatPaiseToInr(cell.capital_cap_paise)}
            {cell.cert_hash_short ? ` · Cert ${cell.cert_hash_short}` : ""}
          </CardDescription>
        </div>
        <div className="flex items-center gap-2">
          <ReadinessDonutSvg passed={passedCount} total={totalCount} />
          <Button
            variant="ghost"
            size="icon"
            onClick={onClose}
            aria-label="Close review drawer"
          >
            <X className="h-4 w-4" />
          </Button>
        </div>
      </CardHeader>

      <CardContent className="space-y-4">
        {displayError ? <ApprovalSaveErrorNotice message={displayError} /> : null}

        <div className="grid grid-cols-2 gap-2 rounded-lg border border-border/60 bg-background/60 p-3 text-xs sm:grid-cols-4">
          <div>
            <div className="text-muted-foreground">Broker Cash Cushion</div>
            <div className="font-semibold tabular-nums">
              {formatBpsPct(cell.cash_headroom_bps)}
            </div>
          </div>
          <div>
            <div className="text-muted-foreground">30-Day P&L</div>
            <div className="font-semibold tabular-nums">
              {formatPaiseToInr(cell.pnl_30d_paise)}
            </div>
          </div>
          <div>
            <div className="text-muted-foreground">Practice / Live Days</div>
            <div className="font-semibold tabular-nums">{cell.live_trading_days} days</div>
          </div>
          <div>
            <div className="text-muted-foreground">Max Lots</div>
            <div className="font-semibold tabular-nums">{cell.max_lots}</div>
          </div>
        </div>

        <div className="space-y-1.5">
          <div className="flex items-center justify-between text-xs font-medium text-muted-foreground">
            <span>11-Item Safety Checklist</span>
            <span className={cell.machine_checks_passed ? "text-emerald-400" : "text-amber-400"}>
              {cell.machine_checks_passed ? "All checks passed" : "Action needed before approval"}
            </span>
          </div>
          <div className="max-h-72 space-y-1.5 overflow-y-auto pr-1">
            {cell.checks.map((check) => (
              <div
                key={check.check_id}
                className="flex items-center justify-between gap-3 rounded-md border border-border/50 bg-background/50 px-3 py-2 text-xs"
              >
                <div className="flex min-w-0 items-center gap-2">
                  {check.passed ? (
                    <CheckCircle2 className="h-4 w-4 shrink-0 text-emerald-400" />
                  ) : (
                    <XCircle className="h-4 w-4 shrink-0 text-red-400" />
                  )}
                  <span className="truncate font-medium">{check.title || check.check_id}</span>
                </div>
                <div className="shrink-0 text-right tabular-nums">
                  <div className={check.passed ? "text-emerald-300" : "text-red-300"}>
                    {check.observed}
                  </div>
                  <div className="text-[11px] text-muted-foreground">
                    Goal: {check.required}
                  </div>
                </div>
              </div>
            ))}
          </div>
        </div>

        <div className="grid grid-cols-1 gap-3 border-t border-border/60 pt-3 sm:grid-cols-2">
          <div className="space-y-1">
            <label
              htmlFor="promo-totp-code"
              className="text-xs font-medium text-muted-foreground"
            >
              6-Digit Phone Code (Authenticator App)
            </label>
            <Input
              id="promo-totp-code"
              inputMode="numeric"
              maxLength={6}
              placeholder="000000"
              value={totpCode}
              onChange={(e) => setTotpCode(e.target.value.replace(/\D/g, "").slice(0, 6))}
              aria-label="6-Digit Phone Code (Authenticator App)"
              className="font-mono tracking-[0.3em]"
            />
          </div>
          <div className="space-y-1">
            <label
              htmlFor="promo-review-notes"
              className="text-xs font-medium text-muted-foreground"
            >
              Review Note (Optional)
            </label>
            <Input
              id="promo-review-notes"
              placeholder="Verified cash cushion and practice fills"
              value={notes}
              onChange={(e) => setNotes(e.target.value)}
            />
          </div>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
          <div className="flex flex-wrap items-center gap-2">
            <Button
              data-testid="approve-promotion-btn"
              disabled={!cell.machine_checks_passed || submitting}
              onClick={handleApproveClick}
            >
              <ShieldCheck className="mr-1.5 h-4 w-4" />
              Approve for Live
            </Button>
            <Button
              variant="outline"
              disabled={submitting}
              onClick={handleRejectClick}
            >
              Hold in Practice
            </Button>
          </div>
          <Button
            variant="destructive"
            size="sm"
            disabled={submitting}
            onClick={() => onBrake("DRAIN_ONLY")}
          >
            <PauseOctagon className="mr-1.5 h-3.5 w-3.5" />
            Wind Down (No Code Needed)
          </Button>
        </div>
      </CardContent>
    </Card>
  );
}
