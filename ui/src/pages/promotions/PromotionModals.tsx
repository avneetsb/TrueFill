import { useState } from "react";
import { ArrowRightLeft, PauseOctagon, SlidersHorizontal, X } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import type {
  GovBrokerSlotSummaryDto,
  GovMatrixCellDto,
  GovPromotionRulesDto,
} from "@/lib/api";
import { formatPaiseToInr, rulesLoosen } from "./types";

interface SwitchBrokerModalProps {
  cell: GovMatrixCellDto;
  brokerSlots: GovBrokerSlotSummaryDto[];
  onClose: () => void;
  onConfirm: (targetBrokerId: number, targetAccountId: string, totpCode: string) => Promise<void>;
}

/**
 * Paper `10.4` — Zero-Overlap Switch Broker Modal (`cap(New) = 0` until exits release).
 */
export function SwitchBrokerModal({
  cell,
  brokerSlots,
  onClose,
  onConfirm,
}: SwitchBrokerModalProps) {
  const candidates = brokerSlots.filter((s) => s.broker_id !== cell.broker_id);
  const [targetAccountId, setTargetAccountId] = useState(
    candidates[0]?.broker_account_id ?? "",
  );
  const [totpCode, setTotpCode] = useState("");
  const [busy, setBusy] = useState(false);

  const selected = candidates.find((c) => c.broker_account_id === targetAccountId);

  const handleSubmit = async () => {
    if (!selected || totpCode.trim().length < 6) return;
    setBusy(true);
    try {
      await onConfirm(
        selected.broker_id,
        selected.broker_account_id ?? String(selected.broker_id),
        totpCode.trim(),
      );
      onClose();
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4">
      <Card className="w-full max-w-md border-border bg-card">
        <CardHeader className="flex flex-row items-start justify-between">
          <div>
            <CardTitle className="flex items-center gap-2 text-base">
              <ArrowRightLeft className="h-4 w-4 text-primary" />
              Switch Broker (Zero Overlap)
            </CardTitle>
            <CardDescription>
              {cell.strategy_name} moves from {cell.broker_label} with zero double-exposure. The
              new broker starts at ₹0 until old positions close.
            </CardDescription>
          </div>
          <Button variant="ghost" size="icon" onClick={onClose} aria-label="Close modal">
            <X className="h-4 w-4" />
          </Button>
        </CardHeader>
        <CardContent className="space-y-3 text-xs">
          <div className="rounded-md border border-border/60 bg-background/60 p-2.5">
            Total Cap Protected: <span className="font-semibold">{formatPaiseToInr(cell.capital_cap_paise)}</span>
          </div>
          <div className="space-y-1">
            <label className="text-muted-foreground">Destination Broker</label>
            <select
              className="h-9 w-full rounded-md border border-input bg-background px-3 text-sm"
              value={targetAccountId}
              onChange={(e) => setTargetAccountId(e.target.value)}
            >
              {candidates.map((c) => (
                <option key={c.broker_account_id} value={c.broker_account_id}>
                  {c.broker_label} ({c.segment_label})
                </option>
              ))}
            </select>
          </div>
          <div className="space-y-1">
            <label className="text-muted-foreground">6-Digit Phone Code (Authenticator App)</label>
            <Input
              inputMode="numeric"
              maxLength={6}
              placeholder="000000"
              value={totpCode}
              onChange={(e) => setTotpCode(e.target.value.replace(/\D/g, "").slice(0, 6))}
              className="font-mono tracking-[0.3em]"
            />
          </div>
          <div className="flex justify-end gap-2 pt-2">
            <Button variant="outline" size="sm" onClick={onClose}>
              Cancel
            </Button>
            <Button
              size="sm"
              disabled={!selected || totpCode.length < 6 || busy}
              onClick={handleSubmit}
            >
              Start Safe Switch
            </Button>
          </div>
        </CardContent>
      </Card>
    </div>
  );
}

interface BrakeModalProps {
  cell: GovMatrixCellDto;
  targetStage: "DRAIN_ONLY" | "RETIRED";
  onClose: () => void;
  onConfirm: (reason: string, reasonCode?: string) => Promise<void>;
}

/**
 * Paper `10.4` — Zero-TOTP Wind Down / Retire confirmation modal.
 */
export function BrakeConfirmationModal({
  cell,
  targetStage,
  onClose,
  onConfirm,
}: BrakeModalProps) {
  const [reason, setReason] = useState(
    targetStage === "DRAIN_ONLY"
      ? "Pausing new entries to wind down safely"
      : "Strategy retired after review",
  );
  const [reasonCode, setReasonCode] = useState("OPERATOR_MANUAL");
  const [busy, setBusy] = useState(false);

  const blockedByOpenPositions =
    targetStage === "RETIRED" && cell.open_positions_count > 0;

  const handleSubmit = async () => {
    if (blockedByOpenPositions) return;
    setBusy(true);
    try {
      await onConfirm(reason.trim(), targetStage === "RETIRED" ? reasonCode : undefined);
      onClose();
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4">
      <Card className="w-full max-w-md border-red-500/40 bg-card">
        <CardHeader className="flex flex-row items-start justify-between">
          <div>
            <CardTitle className="flex items-center gap-2 text-base text-red-300">
              <PauseOctagon className="h-4 w-4" />
              {targetStage === "DRAIN_ONLY"
                ? "Wind Down Strategy (No Phone Code)"
                : "Retire Strategy Permanently"}
            </CardTitle>
            <CardDescription>
              {cell.strategy_name} · {cell.broker_label}
            </CardDescription>
          </div>
          <Button variant="ghost" size="icon" onClick={onClose} aria-label="Close modal">
            <X className="h-4 w-4" />
          </Button>
        </CardHeader>
        <CardContent className="space-y-3 text-xs">
          {blockedByOpenPositions ? (
            <div className="rounded-md border border-amber-500/40 bg-amber-500/10 p-2.5 text-amber-200">
              Cannot retire while {cell.open_positions_count} open position(s) remain. Wind down
              first until all positions close flat.
            </div>
          ) : null}
          <div className="space-y-1">
            <label className="text-muted-foreground">Reason</label>
            <Input value={reason} onChange={(e) => setReason(e.target.value)} />
          </div>
          {targetStage === "RETIRED" ? (
            <div className="space-y-1">
              <label className="text-muted-foreground">Archive Category</label>
              <select
                className="h-9 w-full rounded-md border border-input bg-background px-3 text-sm"
                value={reasonCode}
                onChange={(e) => setReasonCode(e.target.value)}
              >
                <option value="OPERATOR_MANUAL">Operator Review</option>
                <option value="ALPHA_DECAY">Performance Drift</option>
                <option value="SLIPPAGE_BLOWOUT">Fill Cost Blowout</option>
                <option value="MAX_DD_BREACH">Drawdown Limit Hit</option>
                <option value="REGIME_SHIFT">Market Regime Changed</option>
              </select>
            </div>
          ) : null}
          <div className="flex justify-end gap-2 pt-2">
            <Button variant="outline" size="sm" onClick={onClose}>
              Cancel
            </Button>
            <Button
              variant="destructive"
              size="sm"
              disabled={busy || blockedByOpenPositions}
              onClick={handleSubmit}
            >
              {targetStage === "DRAIN_ONLY" ? "Confirm Wind Down" : "Confirm Retire"}
            </Button>
          </div>
        </CardContent>
      </Card>
    </div>
  );
}

interface RulesDrawerProps {
  currentRules: GovPromotionRulesDto;
  onClose: () => void;
  onSave: (next: GovPromotionRulesDto, totpCode?: string) => Promise<void>;
}

/**
 * Paper `10.4` — Slide-over Promotion Rules Drawer (tightening instant; loosening asks for phone code).
 */
export function PromotionRulesDrawer({
  currentRules,
  onClose,
  onSave,
}: RulesDrawerProps) {
  const [draft, setDraft] = useState<GovPromotionRulesDto>({ ...currentRules });
  const [totpCode, setTotpCode] = useState("");
  const [busy, setBusy] = useState(false);

  const loosened = rulesLoosen(draft, currentRules);

  const updateNum = (key: keyof GovPromotionRulesDto, value: string) => {
    const parsed = Number.parseInt(value, 10);
    setDraft((prev) => ({ ...prev, [key]: Number.isFinite(parsed) ? parsed : 0 }));
  };

  const handleSave = async () => {
    if (loosened && totpCode.trim().length < 6) return;
    setBusy(true);
    try {
      await onSave(draft, loosened ? totpCode.trim() : undefined);
      onClose();
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex justify-end bg-black/70">
      <div className="flex h-full w-full max-w-md flex-col border-l border-border bg-card p-5 shadow-2xl">
        <div className="flex items-start justify-between border-b border-border/60 pb-3">
          <div>
            <h2 className="flex items-center gap-2 text-base font-semibold">
              <SlidersHorizontal className="h-4 w-4 text-primary" />
              Safety Rule Thresholds
            </h2>
            <p className="text-xs text-muted-foreground">
              Making rules stricter applies immediately. Loosening any safety rule requires your
              6-digit phone code.
            </p>
          </div>
          <Button variant="ghost" size="icon" onClick={onClose} aria-label="Close rules drawer">
            <X className="h-4 w-4" />
          </Button>
        </div>

        <div className="mt-4 flex-1 space-y-3 overflow-y-auto pr-1 text-xs">
          {(
            [
              ["min_practice_days", "Minimum Practice Days"],
              ["min_completed_trades", "Minimum Practice Trades"],
              ["max_drawdown_bps", "Max Drawdown (bps)"],
              ["max_slippage_drift_bps", "Max Fill Cost Drift (bps)"],
              ["min_cash_headroom_bps", "Min Cash Cushion (bps)"],
              ["watchlist_auto_halve_dip_bps", "Auto-Halve Dip Trigger (bps)"],
              ["retirement_cooldown_days", "Retired Cooldown (days)"],
            ] as const
          ).map(([key, label]) => (
            <div key={key} className="flex items-center justify-between gap-3">
              <label className="text-muted-foreground">{label}</label>
              <Input
                type="number"
                className="w-28 text-right tabular-nums"
                value={String(draft[key])}
                onChange={(e) => updateNum(key, e.target.value)}
              />
            </div>
          ))}

          {loosened ? (
            <div className="space-y-1.5 rounded-md border border-amber-500/40 bg-amber-500/10 p-3">
              <p className="text-amber-200">
                One or more limits are looser than before. Enter your 6-digit phone code to save.
              </p>
              <Input
                inputMode="numeric"
                maxLength={6}
                placeholder="000000"
                value={totpCode}
                onChange={(e) => setTotpCode(e.target.value.replace(/\D/g, "").slice(0, 6))}
                className="font-mono tracking-[0.3em]"
              />
            </div>
          ) : null}
        </div>

        <div className="mt-4 flex justify-end gap-2 border-t border-border/60 pt-3">
          <Button variant="outline" size="sm" onClick={onClose}>
            Cancel
          </Button>
          <Button
            size="sm"
            disabled={busy || (loosened && totpCode.trim().length < 6)}
            onClick={handleSave}
          >
            {loosened ? "Verify Code & Save" : "Save Stricter Rules"}
          </Button>
        </div>
      </div>
    </div>
  );
}
