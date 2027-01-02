import { useState } from "react";
import { Lock, ShieldCheck, SlidersHorizontal, TriangleAlert, X } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { TotpCodeInput } from "@/pages/auth/TotpCodeInput";
import {
  api,
  formatPaiseInr,
  type PolicySnapshotDto,
  type RmsLimitProfileDto,
} from "@/lib/api";

export interface LimitChangeModalProps {
  open: boolean;
  onClose: () => void;
  activePolicy: PolicySnapshotDto | null;
  profiles: RmsLimitProfileDto[];
  antiTiltActive: boolean;
  cooldownRemainingSecs: number;
  onSaved: (message: string) => void;
}

/**
 * Trading Constitution & 5-Level Limit Profiles editor.
 * Tightening applies immediately with NO phone code.
 * Loosening requires a 6-digit phone code and enforces Anti-Tilt & loss cooldown protections.
 */
export function LimitChangeModal({
  open,
  onClose,
  activePolicy,
  profiles,
  antiTiltActive,
  cooldownRemainingSecs,
  onSaved,
}: LimitChangeModalProps) {
  const currentDailyCap = activePolicy?.max_daily_loss_paise ?? 2_500_000;
  const currentOrderCap = activePolicy?.max_order_risk_paise ?? 500_000;
  const currentMaxEntries = activePolicy?.max_entries_per_day ?? 10;

  const [maxDailyLossInr, setMaxDailyLossInr] = useState(
    Math.round(currentDailyCap / 100),
  );
  const [maxOrderRiskInr, setMaxOrderRiskInr] = useState(
    Math.round(currentOrderCap / 100),
  );
  const [maxEntries, setMaxEntries] = useState(currentMaxEntries);
  const [reason, setReason] = useState("Adjusting daily safety limit");
  const [scheduleNextSession, setScheduleNextSession] = useState(false);
  const [totpCode, setTotpCode] = useState("");
  const [dryRunNote, setDryRunNote] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  if (!open) return null;

  const nextDailyPaise = Math.max(0, Math.round(maxDailyLossInr * 100));
  const nextOrderPaise = Math.max(0, Math.round(maxOrderRiskInr * 100));
  const isLoosening =
    nextDailyPaise > currentDailyCap ||
    nextOrderPaise > currentOrderCap ||
    maxEntries > currentMaxEntries;

  const handleDryRun = async () => {
    setError(null);
    setDryRunNote(null);
    try {
      const resp = await api.policyDryRun({
        max_daily_loss_paise: nextDailyPaise,
        max_order_risk_paise: nextOrderPaise,
        max_entries_per_day: maxEntries,
      });
      setDryRunNote(
        resp.summary ??
          `Dry-run complete: ${resp.exits_impacted ?? 0} exits impacted, ${resp.entries_clamped ?? 0} entries clamped.`,
      );
    } catch (e) {
      setError(e instanceof Error ? e.message : "Dry-run simulation failed.");
    }
  };

  const handleActivate = async () => {
    setError(null);
    if (reason.trim().length < 8) {
      setError("Enter a short reason (at least 8 characters) for the audit log.");
      return;
    }
    if (isLoosening && !/^\d{6}$/.test(totpCode.trim())) {
      setError("Loosening risk limits requires a valid 6-digit phone code.");
      return;
    }
    setSaving(true);
    try {
      const resp = await api.policyActivate(
        {
          max_daily_loss_paise: nextDailyPaise,
          max_order_risk_paise: nextOrderPaise,
          max_entries_per_day: maxEntries,
          reason: reason.trim(),
          schedule_next_session: scheduleNextSession,
          totp_code: isLoosening ? totpCode.trim() : undefined,
        },
        isLoosening ? totpCode.trim() : undefined,
      );
      onSaved(
        resp.scheduled_for_next_session
          ? "Risk limit update scheduled for next trading session."
          : "Risk limits updated successfully.",
      );
      setTotpCode("");
      onClose();
    } catch (e) {
      setError(e instanceof Error ? e.message : "Could not update risk limits.");
    } finally {
      setSaving(false);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4 backdrop-blur-sm"
      role="dialog"
      aria-modal="true"
      aria-label="Change Risk Limits"
      data-testid="limit-change-modal"
    >
      <div className="max-h-[90vh] w-full max-w-2xl overflow-y-auto rounded-2xl border border-[#232730] bg-[#0E1014] p-5 shadow-2xl">
        <div className="flex items-start justify-between gap-3">
          <div>
            <div className="flex flex-wrap items-center gap-2">
              <SlidersHorizontal className="h-4 w-4 text-emerald-400" />
              <h2 className="text-base font-semibold text-[#F3F5F8]">
                Change Risk Limits
              </h2>
              <Badge variant={isLoosening ? "warning" : "success"} className="text-[10px]">
                {isLoosening ? "Loosening · Phone Code Required" : "Tightening · Instant"}
              </Badge>
            </div>
            <p className="mt-1 text-xs text-[#8B93A7]">
              Tighter limits take effect right away with zero code. Raising limits requires your
              6-digit authenticator code and respects cooling-off locks.
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="Close limits editor"
            className="rounded-md p-1 text-[#8B93A7] hover:bg-[#1C2029] hover:text-[#F3F5F8]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {(antiTiltActive || cooldownRemainingSecs > 0) && isLoosening && (
          <div className="mt-3 flex items-start gap-2 rounded-lg border border-amber-500/40 bg-amber-950/30 p-3 text-xs text-amber-100">
            <Lock className="mt-0.5 h-4 w-4 shrink-0 text-amber-400" />
            <div>
              <div className="font-semibold">Cooling-Off Lock Active</div>
              <p className="mt-0.5 text-[11px] text-amber-200/90">
                {cooldownRemainingSecs > 0
                  ? `Loss cooldown active (${Math.ceil(cooldownRemainingSecs / 60)} min left). `
                  : "Session protection is armed. "}
                You can tighten limits immediately or enable &ldquo;Schedule for Next Session&rdquo;
                for an increase.
              </p>
            </div>
          </div>
        )}

        <div className="mt-4 grid gap-3 sm:grid-cols-3">
          <label className="space-y-1 text-xs">
            <span className="text-[#8B93A7]">Max Daily Loss (INR)</span>
            <Input
              type="number"
              value={maxDailyLossInr}
              onChange={(e) => setMaxDailyLossInr(Number(e.target.value) || 0)}
              className="h-9 font-mono text-xs"
            />
            <span className="text-[10px] text-[#8B93A7]">
              Current: {formatPaiseInr(currentDailyCap)}
            </span>
          </label>

          <label className="space-y-1 text-xs">
            <span className="text-[#8B93A7]">Max Per-Trade Risk (INR)</span>
            <Input
              type="number"
              value={maxOrderRiskInr}
              onChange={(e) => setMaxOrderRiskInr(Number(e.target.value) || 0)}
              className="h-9 font-mono text-xs"
            />
            <span className="text-[10px] text-[#8B93A7]">
              Current: {formatPaiseInr(currentOrderCap)}
            </span>
          </label>

          <label className="space-y-1 text-xs">
            <span className="text-[#8B93A7]">Max Entries / Day</span>
            <Input
              type="number"
              min={1}
              max={200}
              value={maxEntries}
              onChange={(e) => setMaxEntries(Number(e.target.value) || 1)}
              className="h-9 font-mono text-xs"
            />
            <span className="text-[10px] text-[#8B93A7]">
              Current: {currentMaxEntries}
            </span>
          </label>
        </div>

        <label className="mt-3 block space-y-1 text-xs">
          <span className="text-[#8B93A7]">Reason for Audit Log</span>
          <Input
            value={reason}
            onChange={(e) => setReason(e.target.value)}
            className="h-9 text-xs"
            placeholder="Describe why this risk limit is changing"
          />
        </label>

        {isLoosening && (
          <div className="mt-3 space-y-3 rounded-xl border border-[#232730] bg-[#14171E] p-3">
            <label className="flex items-center gap-2 text-xs text-[#D1D5DB]">
              <input
                type="checkbox"
                checked={scheduleNextSession}
                onChange={(e) => setScheduleNextSession(e.target.checked)}
                className="h-4 w-4 rounded border-[#323846]"
              />
              Schedule for Next Session (recommended when market is open)
            </label>
            <div className="space-y-1">
              <span className="text-xs text-[#8B93A7]">6-Digit Authenticator Code</span>
              <TotpCodeInput value={totpCode} onChange={setTotpCode} />
            </div>
          </div>
        )}

        {dryRunNote && (
          <div className="mt-3 flex items-center gap-2 rounded-lg border border-emerald-500/40 bg-emerald-950/30 px-3 py-2 text-xs text-emerald-200">
            <ShieldCheck className="h-4 w-4 shrink-0" />
            <span>{dryRunNote}</span>
          </div>
        )}

        {error && (
          <div className="mt-3 flex items-center gap-2 rounded-lg border border-rose-500/40 bg-rose-950/30 px-3 py-2 text-xs text-rose-200">
            <TriangleAlert className="h-4 w-4 shrink-0" />
            <span>{error}</span>
          </div>
        )}

        {profiles.length > 0 && (
          <div className="mt-4 border-t border-[#1C2029] pt-3">
            <div className="text-[11px] font-medium text-[#8B93A7]">
              Active Broker &amp; Global Limit Profiles
            </div>
            <div className="mt-2 grid gap-2 sm:grid-cols-2">
              {profiles.map((p) => (
                <div
                  key={`${p.level}-${p.target_key}`}
                  className="rounded-lg border border-[#1C2029] bg-[#14171E] px-3 py-2 text-[11px]"
                >
                  <div className="flex items-center justify-between font-medium text-[#F3F5F8]">
                    <span>
                      {p.level} · {p.target_key}
                    </span>
                    <Badge variant="secondary" className="text-[9px]">
                      {p.direction_policy}
                    </Badge>
                  </div>
                  <div className="mt-1 font-mono tabular-nums text-[#8B93A7]">
                    Max daily loss {formatPaiseInr(p.max_daily_loss_paise)} · Margin{" "}
                    {formatPaiseInr(p.max_margin_paise)}
                  </div>
                </div>
              ))}
            </div>
          </div>
        )}

        <div className="mt-5 flex flex-wrap items-center justify-end gap-2 border-t border-[#1C2029] pt-4">
          <Button variant="outline" size="sm" onClick={() => void handleDryRun()} className="text-xs">
            Run Dry-Run Simulation
          </Button>
          <Button size="sm" onClick={() => void handleActivate()} disabled={saving} className="text-xs">
            {saving
              ? "Saving..."
              : scheduleNextSession
                ? "Schedule Update"
                : isLoosening
                  ? "Apply Loosened Limits"
                  : "Tighten Limits Now"}
          </Button>
        </div>
      </div>
    </div>
  );
}
