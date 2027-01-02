import { useState } from "react";
import { Lock, ShieldAlert, SlidersHorizontal, X } from "lucide-react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { TotpCodeInput } from "@/pages/auth/TotpCodeInput";
import type { ScreenerMemberDto, ScreenerWeightsDto, UpdateWeightsRequest } from "@/lib/api";
import { formatBpsScore, formatBytesCompact } from "./SymbolPickerCharts";

export function PinTotpModal({
  target,
  mode,
  busy,
  error,
  onClose,
  onConfirm,
}: {
  target: ScreenerMemberDto;
  mode: "pin" | "unpin";
  busy: boolean;
  error: string | null;
  onClose: () => void;
  onConfirm: (totpCode: string, note: string, queueAfterExit: boolean) => void;
}) {
  const [totpCode, setTotpCode] = useState("");
  const [note, setNote] = useState(mode === "pin" ? "Pinned from Symbol Picker" : "");
  const [queueAfterExit, setQueueAfterExit] = useState(target.system_protected);

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4"
      role="dialog"
      aria-modal="true"
      aria-label={mode === "pin" ? "Pin symbol" : "Unpin symbol"}
      data-testid="pin-totp-modal"
    >
      <div className="w-full max-w-md space-y-4 rounded-xl border border-border bg-card p-5 shadow-xl">
        <div className="flex items-start justify-between gap-2">
          <div>
            <h3 className="text-base font-semibold text-foreground">
              {mode === "pin" ? `Pin ${target.symbol_short ?? target.canonical_id}` : `Unpin ${target.symbol_short ?? target.canonical_id}`}
            </h3>
            <p className="text-xs text-muted-foreground">
              Confirm with your 6-digit offline phone code to update Tier-A pin protection.
            </p>
          </div>
          <Button variant="ghost" size="sm" onClick={onClose} aria-label="Close modal">
            <X className="h-4 w-4" />
          </Button>
        </div>

        {error && (
          <Alert variant="destructive">
            <AlertTitle>Action Blocked</AlertTitle>
            <AlertDescription>{error}</AlertDescription>
          </Alert>
        )}

        {mode === "pin" && (
          <label className="block space-y-1 text-xs">
            <span className="font-medium text-muted-foreground">Operator Note</span>
            <input
              type="text"
              value={note}
              onChange={(e) => setNote(e.target.value)}
              className="w-full rounded-md border border-border bg-background px-3 py-2 text-sm text-foreground"
              placeholder="Reason for pinning this symbol"
            />
          </label>
        )}

        {mode === "unpin" && target.system_protected && (
          <label className="flex items-start gap-2 rounded-lg border border-amber-500/40 bg-amber-500/10 p-3 text-xs text-amber-200">
            <input
              type="checkbox"
              checked={queueAfterExit}
              onChange={(e) => setQueueAfterExit(e.target.checked)}
              className="mt-0.5"
            />
            <span>
              <strong>Queue After Trade Closes:</strong> This symbol is locked by active risk or
              approval. Check to keep exit feeds alive and unpin automatically once flat.
            </span>
          </label>
        )}

        <TotpCodeInput
          id="screener-pin-totp"
          value={totpCode}
          onChange={setTotpCode}
          autoFocus
        />

        <div className="flex justify-end gap-2">
          <Button variant="outline" size="sm" onClick={onClose} disabled={busy}>
            Cancel
          </Button>
          <Button
            size="sm"
            disabled={busy || totpCode.length !== 6}
            onClick={() => onConfirm(totpCode, note, queueAfterExit)}
          >
            {busy ? "Verifying..." : mode === "pin" ? "Confirm Pin" : "Confirm Unpin"}
          </Button>
        </div>
      </div>
    </div>
  );
}

export function ExcludeLockGuardModal({
  target,
  busy,
  error,
  onClose,
  onConfirm,
}: {
  target: ScreenerMemberDto;
  busy: boolean;
  error: string | null;
  onClose: () => void;
  onConfirm: (reason: string, queueAfterExit: boolean) => void;
}) {
  const [reason, setReason] = useState("Operator requested exclusion");
  const isLocked = target.system_protected || Boolean(target.open_position_summary);

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4"
      role="dialog"
      aria-modal="true"
      aria-label="Exclude symbol safety guard"
      data-testid="exclude-lock-modal"
    >
      <div className="w-full max-w-lg space-y-4 rounded-xl border border-amber-500/40 bg-card p-5 shadow-xl">
        <div className="flex items-start justify-between gap-2">
          <div>
            <div className="flex items-center gap-2">
              <ShieldAlert className="h-4 w-4 text-amber-400" />
              <h3 className="text-base font-semibold text-foreground">
                {isLocked
                  ? `Cannot Exclude ${target.symbol_short ?? target.canonical_id} Right Now`
                  : `Exclude ${target.symbol_short ?? target.canonical_id}`}
              </h3>
            </div>
            <p className="mt-0.5 text-xs text-muted-foreground">
              Open-position &amp; approval safety lock prevents stranding active risk.
            </p>
          </div>
          <Badge variant={isLocked ? "secondary" : "outline"}>
            {isLocked ? "Lock Protected" : "Fail-Safe Tighten"}
          </Badge>
        </div>

        {isLocked && (
          <Alert>
            <Lock className="h-4 w-4" />
            <AlertTitle>Active Position Holds Lock</AlertTitle>
            <AlertDescription>
              {target.open_position_summary ??
                `${target.symbol_short ?? target.canonical_id} currently carries an active lock. TrueFill blocks immediate exclusion until it closes flat.`}
            </AlertDescription>
          </Alert>
        )}

        {error && (
          <Alert variant="destructive">
            <AlertTitle>Exclusion Notice</AlertTitle>
            <AlertDescription>{error}</AlertDescription>
          </Alert>
        )}

        <label className="block space-y-1 text-xs">
          <span className="font-medium text-muted-foreground">Reason for Exclusion</span>
          <input
            type="text"
            value={reason}
            onChange={(e) => setReason(e.target.value)}
            className="w-full rounded-md border border-border bg-background px-3 py-2 text-sm text-foreground"
            placeholder="Plain-English reason"
          />
        </label>

        <div className="flex flex-wrap justify-end gap-2">
          <Button variant="outline" size="sm" onClick={onClose} disabled={busy}>
            Keep Active
          </Button>
          {isLocked ? (
            <Button
              size="sm"
              disabled={busy || !reason.trim()}
              onClick={() => onConfirm(reason.trim(), true)}
            >
              {busy ? "Queuing..." : "Queue After Trade Closes"}
            </Button>
          ) : (
            <Button
              variant="destructive"
              size="sm"
              disabled={busy || !reason.trim()}
              onClick={() => onConfirm(reason.trim(), false)}
            >
              {busy ? "Excluding..." : "Exclude Immediately"}
            </Button>
          )}
        </div>
      </div>
    </div>
  );
}

export function WeightsEditorDrawer({
  current,
  busy,
  error,
  onClose,
  onSave,
}: {
  current: ScreenerWeightsDto;
  busy: boolean;
  error: string | null;
  onClose: () => void;
  onSave: (weights: UpdateWeightsRequest, totpCode: string) => void;
}) {
  const [liq, setLiq] = useState(Math.round(current.liquidity_bps / 100));
  const [vol, setVol] = useState(Math.round(current.volatility_bps / 100));
  const [spr, setSpr] = useState(Math.round(current.tight_spreads_bps / 100));
  const [trd, setTrd] = useState(Math.round(current.clean_trend_bps / 100));
  const [totpCode, setTotpCode] = useState("");
  const total = liq + vol + spr + trd;
  const valid = total === 100 && liq >= 0 && vol >= 0 && spr >= 0 && trd >= 0;

  return (
    <div
      className="fixed inset-0 z-50 flex justify-end bg-black/60"
      role="dialog"
      aria-modal="true"
      aria-label="Edit scoring weights"
      data-testid="weights-drawer"
    >
      <div className="flex h-full w-full max-w-md flex-col gap-4 overflow-y-auto border-l border-border bg-card p-5 shadow-xl">
        <div className="flex items-start justify-between">
          <div>
            <h3 className="flex items-center gap-2 text-base font-semibold text-foreground">
              <SlidersHorizontal className="h-4 w-4" /> Edit Scoring Weights
            </h3>
            <p className="text-xs text-muted-foreground">
              Four plain-English pillars must add up to exactly 100%.
            </p>
          </div>
          <Button variant="ghost" size="sm" onClick={onClose} aria-label="Close weights drawer">
            <X className="h-4 w-4" />
          </Button>
        </div>

        {error && (
          <Alert variant="destructive">
            <AlertTitle>Update Failed</AlertTitle>
            <AlertDescription>{error}</AlertDescription>
          </Alert>
        )}

        <div className="space-y-3">
          {[
            ["Liquidity & Fill Depth", liq, setLiq],
            ["Price Movement (Volatility)", vol, setVol],
            ["Tight Spreads", spr, setSpr],
            ["Clean Trend & Probe Fit", trd, setTrd],
          ].map(([label, val, setter]) => (
            <label key={label as string} className="block space-y-1 text-xs">
              <div className="flex justify-between">
                <span className="font-medium text-foreground">{label as string}</span>
                <span className="font-mono font-semibold text-foreground">{val as number}%</span>
              </div>
              <input
                type="range"
                min={0}
                max={100}
                step={5}
                value={val as number}
                onChange={(e) => (setter as (n: number) => void)(Number(e.target.value))}
                className="w-full"
              />
            </label>
          ))}
        </div>

        <div className="flex items-center justify-between rounded-lg border border-border bg-muted/40 px-3 py-2 text-xs">
          <span>Total Allocation</span>
          <span className={`font-mono font-bold ${valid ? "text-emerald-400" : "text-rose-400"}`}>
            {total}% {valid ? "(Valid)" : "(Must equal 100%)"}
          </span>
        </div>

        <TotpCodeInput id="screener-weights-totp" value={totpCode} onChange={setTotpCode} />

        <div className="mt-auto flex justify-end gap-2">
          <Button variant="outline" size="sm" onClick={onClose} disabled={busy}>
            Cancel
          </Button>
          <Button
            size="sm"
            disabled={busy || !valid || totpCode.length !== 6}
            onClick={() =>
              onSave(
                {
                  liquidity_bps: liq * 100,
                  volatility_bps: vol * 100,
                  tight_spreads_bps: spr * 100,
                  clean_trend_bps: trd * 100,
                },
                totpCode,
              )
            }
          >
            {busy ? "Saving..." : "Apply Weights"}
          </Button>
        </div>
      </div>
    </div>
  );
}

export function BackupsDrawer({
  members,
  onClose,
}: {
  members: ScreenerMemberDto[];
  onClose: () => void;
}) {
  const backups = members.filter((m) => m.tier === "TIER_B_1S_L1" || m.tier === "TIER_C_1M_BARS");
  return (
    <div
      className="fixed inset-0 z-50 flex justify-end bg-black/60"
      role="dialog"
      aria-modal="true"
      aria-label="All watchlist backups"
      data-testid="backups-drawer"
    >
      <div className="flex h-full w-full max-w-lg flex-col gap-4 overflow-y-auto border-l border-border bg-card p-5 shadow-xl">
        <div className="flex items-start justify-between">
          <div>
            <h3 className="text-base font-semibold text-foreground">
              Watchlist Backups ({backups.length})
            </h3>
            <p className="text-xs text-muted-foreground">
              1-second top-of-book backups ready to step into Tier A on weekly rebalance.
            </p>
          </div>
          <Button variant="ghost" size="sm" onClick={onClose} aria-label="Close backups drawer">
            <X className="h-4 w-4" />
          </Button>
        </div>
        <div className="space-y-2">
          {backups.map((b) => (
            <div
              key={b.instrument_key}
              className="flex items-center justify-between gap-2 rounded-lg border border-border bg-muted/30 px-3 py-2 text-xs"
            >
              <div>
                <div className="font-mono font-semibold text-foreground">
                  {b.symbol_short ?? b.canonical_id}
                </div>
                <div className="text-muted-foreground">{b.broker_segment}</div>
              </div>
              <div className="text-right font-mono">
                <div className="font-semibold text-foreground">Score {formatBpsScore(b.composite_score_bps)}</div>
                <div className="text-muted-foreground">
                  {formatBytesCompact(b.est_daily_bytes)}/day
                  {b.backup_compacted_180d ? " · Compacted" : ""}
                </div>
              </div>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
