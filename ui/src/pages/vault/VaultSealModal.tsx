import { useState } from "react";
import { ShieldAlert } from "lucide-react";
import { TotpCodeInput } from "@/pages/auth/TotpCodeInput";

export interface VaultSealModalProps {
  open: boolean;
  openPositionsCount: number;
  emergencyStopActive: boolean;
  busy: boolean;
  onCancel: () => void;
  onConfirmSeal: (forceAfterEmergencyStop: boolean, phoneCode: string) => void;
}

export function VaultSealModal({
  open,
  openPositionsCount,
  emergencyStopActive,
  busy,
  onCancel,
  onConfirmSeal,
}: VaultSealModalProps) {
  const [forceOverride, setForceOverride] = useState(false);
  const [phoneCode, setPhoneCode] = useState("");

  if (!open) return null;

  const blockedByPositions = openPositionsCount > 0 && !(emergencyStopActive && forceOverride);

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Lock Secret Vault Now"
      className="fixed inset-0 z-50 flex items-center justify-center bg-[var(--color-bg-backdrop)] p-4"
    >
      <div
        className="w-full max-w-lg rounded-xl border bg-[var(--color-bg-surface)] p-5 text-[var(--color-text-primary)] shadow-2xl"
        style={{ borderColor: "var(--color-live-border)" }}
      >
        <div className="flex items-start justify-between gap-2">
          <div>
            <h2 className="flex items-center gap-2 text-base font-semibold">
              <ShieldAlert className="h-4 w-4 text-[var(--color-live-text)]" />
              Lock Secret Vault Now (Emergency Seal)
            </h2>
            <p className="mt-0.5 text-xs text-[var(--color-text-secondary)]">
              Seals encryption keys in RAM immediately — blocks all new secret reads until unlocked again.
            </p>
          </div>
          <span
            className="shrink-0 rounded-full border px-2 py-0.5 text-[10px] font-semibold"
            style={{
              background: "var(--color-live-tint)",
              borderColor: "var(--color-live-border)",
              color: "var(--color-live-text)",
            }}
          >
            OPEN POSITION GUARD
          </span>
        </div>

        {openPositionsCount > 0 && (
          <div
            className="mt-4 rounded-lg border p-3 text-xs"
            style={{
              background: "var(--color-live-tint)",
              borderColor: "var(--color-live-border)",
            }}
          >
            <p className="font-bold text-[var(--color-live-text)]">
              {openPositionsCount} live intraday trade(s) are open right now
            </p>
            <p className="mt-1 text-[var(--color-text-body)]">
              Use EMERGENCY STOP first to flatten positions safely before locking the Secret Vault, so the hardware watchdog retains session access to cancel orders.
            </p>
            {emergencyStopActive && (
              <label className="mt-2 flex items-center gap-2 text-[var(--color-warn-text)]">
                <input
                  type="checkbox"
                  checked={forceOverride}
                  onChange={(e) => setForceOverride(e.target.checked)}
                />
                Emergency Stop is already active — override guard and lock now
              </label>
            )}
          </div>
        )}

        <div className="mt-4">
          <TotpCodeInput
            label="Confirm With 6-Digit Phone Code"
            inputAriaLabel="Seal Vault 6-Digit Code"
            value={phoneCode}
            onChange={setPhoneCode}
            disabled={busy}
          />
        </div>

        <div className="mt-4 flex justify-end gap-2">
          <button
            type="button"
            onClick={() => {
              setPhoneCode("");
              setForceOverride(false);
              onCancel();
            }}
            className="rounded-lg border border-[var(--color-border-strong)] px-3 py-2 text-xs text-[var(--color-text-secondary)]"
          >
            Cancel
          </button>
          <button
            type="button"
            disabled={busy || blockedByPositions || phoneCode.length !== 6}
            onClick={() => {
              onConfirmSeal(emergencyStopActive && forceOverride, phoneCode);
              setPhoneCode("");
              setForceOverride(false);
            }}
            className="rounded-lg px-4 py-2 text-xs font-semibold text-white disabled:opacity-40"
            style={{ background: "var(--color-live)" }}
          >
            {blockedByPositions ? "Lock Vault (Close Trades First)" : "Lock Vault Now"}
          </button>
        </div>
      </div>
    </div>
  );
}
