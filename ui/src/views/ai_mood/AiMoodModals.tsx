import { useState } from "react";
import { AlertTriangle, History, RotateCcw, ShieldCheck, X } from "lucide-react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { TotpCodeInput } from "@/pages/auth/TotpCodeInput";
import type {
  AutoFactoryConfig,
  MlModelScorecard,
  RegimeTransitionEvent,
} from "./types";

/**
 * Paper `09.4` & `09.7` Modal: Reset Paused AI Helper (6-Digit Phone Code).
 * Reuses the canonical `TotpCodeInput` component with live 30-second countdown.
 */
export function ResetPausedHelperModal({
  model,
  open,
  busy,
  error,
  onClose,
  onConfirm,
}: {
  model: MlModelScorecard | null;
  open: boolean;
  busy: boolean;
  error: string | null;
  onClose: () => void;
  onConfirm: (totpCode: string, reason: string) => void;
}) {
  const [totpCode, setTotpCode] = useState("");
  const [reason, setReason] = useState("Verified retraining complete and drift check cleared");

  if (!open || !model) return null;

  const canSubmit = totpCode.replace(/\D/g, "").length === 6 && reason.trim().length >= 8 && !busy;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-xs"
      role="dialog"
      aria-modal="true"
      aria-label="Reset Paused AI Helper"
      data-testid="reset-paused-helper-modal"
    >
      <div className="w-full max-w-md rounded-xl border bg-card p-5 shadow-2xl space-y-4">
        <div className="flex items-start justify-between gap-3">
          <div className="space-y-1">
            <div className="flex items-center gap-2">
              <ShieldCheck className="h-4 w-4 text-primary" />
              <h3 className="text-base font-semibold">Reset Paused AI Helper</h3>
            </div>
            <p className="text-xs text-muted-foreground">
              Re-enable <span className="font-medium text-foreground">{model.display_name}</span>{" "}
              after verifying drift has cleared.
            </p>
          </div>
          <Button variant="ghost" size="icon" onClick={onClose} aria-label="Close modal">
            <X className="h-4 w-4" />
          </Button>
        </div>

        <div className="rounded-lg border bg-muted/40 px-3 py-2 text-xs flex items-center justify-between">
          <span className="text-muted-foreground">Current Safety Check</span>
          <Badge variant={model.psi < 0.15 ? "success" : "warning"}>
            {model.psi < 0.15 ? "Drift Cleared" : `Drift Score ${model.psi.toFixed(2)}`}
          </Badge>
        </div>

        <div className="space-y-1.5">
          <Label htmlFor="reset-helper-reason">Reason for Re-enabling</Label>
          <Input
            id="reset-helper-reason"
            value={reason}
            onChange={(e) => setReason(e.target.value)}
            placeholder="Describe why it is safe to re-enable"
          />
          <p className="text-[11px] text-muted-foreground">Minimum 8 characters · recorded in audit history.</p>
        </div>

        <TotpCodeInput
          id="reset-helper-totp"
          label="6-Digit Phone Code (Authenticator App)"
          inputAriaLabel="6-Digit Phone Code"
          value={totpCode}
          onChange={setTotpCode}
          autoFocus
          helperText="Offline 30-second rolling code · Never SMS"
        />

        {error && (
          <Alert variant="destructive">
            <AlertTriangle className="h-4 w-4" />
            <AlertTitle>Could not reset helper</AlertTitle>
            <AlertDescription className="text-xs">{error}</AlertDescription>
          </Alert>
        )}

        <div className="flex justify-end gap-2 pt-1">
          <Button variant="outline" size="sm" onClick={onClose} disabled={busy}>
            Cancel
          </Button>
          <Button
            size="sm"
            disabled={!canSubmit}
            data-testid="confirm-reset-helper-btn"
            onClick={() => onConfirm(totpCode.replace(/\D/g, ""), reason.trim())}
          >
            {busy ? "Verifying..." : "Reset AI Helper"}
          </Button>
        </div>
      </div>
    </div>
  );
}

/**
 * Paper `09.4` Modal: Edit Nightly Discovery Budgets with strict bounds validation.
 */
export function EditNightlyBudgetModal({
  open,
  config,
  busy,
  error,
  onClose,
  onSave,
}: {
  open: boolean;
  config: AutoFactoryConfig;
  busy: boolean;
  error: string | null;
  onClose: () => void;
  onSave: (patch: Partial<AutoFactoryConfig>) => void;
}) {
  const [maxTrials, setMaxTrials] = useState(config.max_trials_per_night);
  const [maxGpuHours, setMaxGpuHours] = useState(config.max_gpu_hours);
  const [maxShadowSlots, setMaxShadowSlots] = useState(config.max_shadow_slots);
  const [preemptIst, setPreemptIst] = useState(config.preempt_before_open_ist);

  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-xs"
      role="dialog"
      aria-modal="true"
      aria-label="Edit Nightly Discovery Budgets"
      data-testid="edit-nightly-budget-modal"
    >
      <div className="w-full max-w-md rounded-xl border bg-card p-5 shadow-2xl space-y-4">
        <div className="flex items-start justify-between gap-3">
          <div>
            <h3 className="text-base font-semibold">Edit Nightly Discovery Budgets</h3>
            <p className="text-xs text-muted-foreground">
              Caps overnight testing so live trading always stays fast and unblocked.
            </p>
          </div>
          <Button variant="ghost" size="icon" onClick={onClose} aria-label="Close modal">
            <X className="h-4 w-4" />
          </Button>
        </div>

        <div className="grid gap-3 sm:grid-cols-2">
          <div className="space-y-1">
            <Label htmlFor="modal-max-trials">Max Nightly Trials</Label>
            <Input
              id="modal-max-trials"
              type="number"
              min={100}
              max={100000}
              value={maxTrials}
              onChange={(e) => setMaxTrials(Number(e.target.value))}
            />
            <span className="text-[11px] text-muted-foreground">Allowed: 100 – 100,000</span>
          </div>

          <div className="space-y-1">
            <Label htmlFor="modal-max-gpu">Max GPU Hours</Label>
            <Input
              id="modal-max-gpu"
              type="number"
              step={0.5}
              min={0.5}
              max={18}
              value={maxGpuHours}
              onChange={(e) => setMaxGpuHours(Number(e.target.value))}
            />
            <span className="text-[11px] text-muted-foreground">Allowed: 0.5 – 18.0 hrs</span>
          </div>

          <div className="space-y-1">
            <Label htmlFor="modal-shadow-slots">Practice Slot Cap</Label>
            <Input
              id="modal-shadow-slots"
              type="number"
              min={2}
              max={50}
              value={maxShadowSlots}
              onChange={(e) => setMaxShadowSlots(Number(e.target.value))}
            />
            <span className="text-[11px] text-muted-foreground">Recommended: 10 active max</span>
          </div>

          <div className="space-y-1">
            <Label htmlFor="modal-preempt-time">Pause Before Open (IST)</Label>
            <Input
              id="modal-preempt-time"
              value={preemptIst}
              onChange={(e) => setPreemptIst(e.target.value)}
              placeholder="08:30"
            />
            <span className="text-[11px] text-muted-foreground">Allowed: 07:00 – 08:55 IST</span>
          </div>
        </div>

        {error && (
          <Alert variant="destructive">
            <AlertTriangle className="h-4 w-4" />
            <AlertTitle>Budget limit out of range</AlertTitle>
            <AlertDescription className="text-xs">{error}</AlertDescription>
          </Alert>
        )}

        <div className="flex justify-end gap-2 pt-1">
          <Button variant="outline" size="sm" onClick={onClose} disabled={busy}>
            Cancel
          </Button>
          <Button
            size="sm"
            disabled={busy}
            onClick={() =>
              onSave({
                max_trials_per_night: maxTrials,
                max_gpu_hours: maxGpuHours,
                max_shadow_slots: maxShadowSlots,
                preempt_before_open_ist: preemptIst.trim(),
              })
            }
          >
            {busy ? "Saving..." : "Save Budget Limits"}
          </Button>
        </div>
      </div>
    </div>
  );
}

/**
 * Paper `09.4` Drawer: Training History & Version Compare with zero-TOTP rollback.
 */
export function TrainingHistoryDrawer({
  model,
  open,
  busy,
  onClose,
  onRollback,
}: {
  model: MlModelScorecard | null;
  open: boolean;
  busy: boolean;
  onClose: () => void;
  onRollback: (modelHash: string, targetVersion: string) => void;
}) {
  if (!open || !model) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex justify-end bg-black/60 backdrop-blur-xs"
      role="dialog"
      aria-modal="true"
      aria-label="Training History and Version Compare"
      data-testid="training-history-drawer"
    >
      <div className="flex h-full w-full max-w-md flex-col border-l bg-card shadow-2xl">
        <div className="flex items-start justify-between border-b p-4">
          <div className="space-y-1">
            <div className="flex items-center gap-2">
              <History className="h-4 w-4 text-primary" />
              <h3 className="text-sm font-semibold">Training History &amp; Version Compare</h3>
            </div>
            <p className="text-xs text-muted-foreground">{model.display_name}</p>
          </div>
          <Button variant="ghost" size="icon" onClick={onClose} aria-label="Close drawer">
            <X className="h-4 w-4" />
          </Button>
        </div>

        <div className="flex-1 overflow-y-auto p-4 space-y-3">
          {model.version_history.length === 0 ? (
            <p className="text-xs text-muted-foreground">No archived versions recorded yet.</p>
          ) : (
            model.version_history.map((ver) => (
              <div
                key={ver.version}
                className={`rounded-lg border p-3 space-y-2 ${ver.is_active ? "border-primary/50 bg-primary/5" : ""}`}
              >
                <div className="flex items-center justify-between">
                  <div className="flex items-center gap-2">
                    <span className="font-mono text-sm font-semibold">{ver.version}</span>
                    <span className="text-xs text-muted-foreground">{ver.trained_label}</span>
                  </div>
                  {ver.is_active ? (
                    <Badge variant="success">Active</Badge>
                  ) : (
                    <Button
                      variant="outline"
                      size="sm"
                      disabled={busy}
                      onClick={() => onRollback(model.ml_model_hash, ver.version)}
                    >
                      <RotateCcw className="h-3.5 w-3.5" /> Restore {ver.version}
                    </Button>
                  )}
                </div>
                <div className="grid grid-cols-2 gap-2 text-xs">
                  <div className="rounded bg-muted/50 px-2.5 py-1.5">
                    <span className="block text-[10px] text-muted-foreground">Accuracy</span>
                    <span className="font-mono font-semibold tabular-nums">{ver.accuracy_pct}%</span>
                  </div>
                  <div className="rounded bg-muted/50 px-2.5 py-1.5">
                    <span className="block text-[10px] text-muted-foreground">Edge vs Simple Rules</span>
                    <span className="font-mono font-semibold tabular-nums">
                      {ver.edge_pct >= 0 ? "+" : ""}
                      {ver.edge_pct.toFixed(1)}%
                    </span>
                  </div>
                </div>
              </div>
            ))
          )}
          <p className="text-[11px] text-muted-foreground">
            Restoring a previous version acts as an instant safety brake — no phone code is required.
          </p>
        </div>
      </div>
    </div>
  );
}

/**
 * Paper `09.2` Drawer: Inspect Shift Log listing recent market mood transitions.
 */
export function ShiftLogDrawer({
  open,
  events,
  onClose,
}: {
  open: boolean;
  events: RegimeTransitionEvent[];
  onClose: () => void;
}) {
  if (!open) return null;

  return (
    <div
      className="fixed inset-0 z-50 flex justify-end bg-black/60 backdrop-blur-xs"
      role="dialog"
      aria-modal="true"
      aria-label="Market Mood Shift Log"
      data-testid="shift-log-drawer"
    >
      <div className="flex h-full w-full max-w-md flex-col border-l bg-card shadow-2xl">
        <div className="flex items-start justify-between border-b p-4">
          <div className="space-y-1">
            <h3 className="text-sm font-semibold">Market Mood Shift Log</h3>
            <p className="text-xs text-muted-foreground">
              Recent confirmed shifts and sudden-change safety pauses.
            </p>
          </div>
          <Button variant="ghost" size="icon" onClick={onClose} aria-label="Close drawer">
            <X className="h-4 w-4" />
          </Button>
        </div>

        <div className="flex-1 overflow-y-auto p-4 space-y-2.5">
          {events.length === 0 ? (
            <p className="text-xs text-muted-foreground">
              No market mood transitions recorded yet today.
            </p>
          ) : (
            events.map((ev) => (
              <div key={ev.transition_id} className="rounded-lg border p-3 space-y-1.5 text-xs">
                <div className="flex items-center justify-between gap-2">
                  <span className="font-mono text-[11px] text-muted-foreground">
                    {ev.timestamp_ist}
                  </span>
                  <Badge variant={ev.sudden_shift_bypass ? "destructive" : "secondary"}>
                    {ev.sudden_shift_bypass ? "Safety Bypass" : ev.horizon === "MACRO" ? "Daily Mood" : "Intraday Flow"}
                  </Badge>
                </div>
                <p className="font-medium">
                  {ev.from_mood} → {ev.to_mood}
                </p>
                <p className="text-[11px] text-muted-foreground">
                  Trigger strength {ev.trigger_pct}% · Calm hold {Math.round(ev.dwell_elapsed_sec / 60)} min
                </p>
              </div>
            ))
          )}
        </div>
      </div>
    </div>
  );
}
