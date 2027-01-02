import React, { useState } from "react";
import { LogOut, X } from "lucide-react";
import { api, ApiProblemError } from "@/lib/api";
import { TotpCodeInput } from "@/pages/auth/TotpCodeInput";

export interface RevokeOthersModalProps {
  open: boolean;
  otherCount: number;
  onClose: () => void;
  onRevoked: (revokedCount: number) => void;
}

export function RevokeOthersModal({
  open,
  otherCount,
  onClose,
  onRevoked,
}: RevokeOthersModalProps) {
  const [phoneCode, setPhoneCode] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  if (!open) return null;

  const handleConfirm = async (e: React.FormEvent) => {
    e.preventDefault();
    if (phoneCode.length !== 6) {
      setError("Enter the 6-digit code from your phone authenticator app.");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const res = await api.revokeOtherSessions(phoneCode);
      setPhoneCode("");
      onRevoked(res.revoked_count);
    } catch (err) {
      setError(
        err instanceof ApiProblemError
          ? err.detail
          : err instanceof Error
            ? err.message
            : "Could not sign out other devices.",
      );
    } finally {
      setBusy(false);
    }
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Sign Out All Other Devices"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4"
    >
      <div className="w-full max-w-md rounded-xl border border-[#323846] bg-[#0F141C] p-5 text-[#F3F5F8] shadow-2xl">
        <div className="flex items-start justify-between">
          <div className="flex items-center gap-2">
            <LogOut className="h-4 w-4 text-rose-400" />
            <h2 className="text-base font-semibold">Sign Out All Other Devices</h2>
          </div>
          <button
            type="button"
            aria-label="Close revoke others modal"
            onClick={onClose}
            className="rounded p-1 text-[#A0A8B8] hover:bg-[#1F242E]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>
        <p className="mt-1 text-xs text-[#A0A8B8]">
          Immediately signs out {otherCount} other active device(s). This browser stays signed in.
        </p>

        {error && (
          <p
            role="alert"
            className="mt-3 rounded-lg border border-rose-500/40 bg-rose-500/15 px-3 py-2 text-xs text-rose-200"
          >
            {error}
          </p>
        )}

        <form onSubmit={(e) => void handleConfirm(e)} className="mt-4 space-y-3">
          <TotpCodeInput
            label="Confirm With 6-Digit Phone Code"
            inputAriaLabel="Revoke Others Phone Code"
            value={phoneCode}
            onChange={setPhoneCode}
            disabled={busy}
          />
          <div className="flex justify-end gap-2 pt-1">
            <button
              type="button"
              onClick={onClose}
              className="rounded-lg border border-[#323846] px-3 py-2 text-xs text-[#A0A8B8]"
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={busy || phoneCode.length !== 6}
              className="rounded-lg bg-[#BE123C] px-4 py-2 text-xs font-semibold text-white hover:bg-rose-700 disabled:opacity-50"
            >
              {busy ? "Signing Out..." : "Sign Out Other Devices"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
