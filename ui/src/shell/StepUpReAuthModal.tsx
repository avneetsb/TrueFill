import React, { useState } from "react";
import { ShieldCheck } from "lucide-react";
import { api, ApiProblemError } from "@/lib/api";
import { TotpCodeInput } from "@/pages/auth/TotpCodeInput";

export interface StepUpReAuthModalProps {
  open: boolean;
  actionLabel: string;
  onCancel: () => void;
  onConfirm: (code: string) => void;
}

export function StepUpReAuthModal({
  open,
  actionLabel,
  onCancel,
  onConfirm,
}: StepUpReAuthModalProps) {
  const [code, setCode] = useState("");
  if (!open) return null;

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Phone Code Confirmation"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4"
    >
      <div className="w-full max-w-sm rounded-xl border border-[#323846] bg-[#0F141C] p-5 text-[#F3F5F8] shadow-2xl">
        <div className="flex items-center gap-2">
          <ShieldCheck className="h-4 w-4 text-[#93C5FD]" />
          <h2 className="text-base font-semibold">Confirm With 6-Digit Phone Code</h2>
        </div>
        <p className="mt-1 text-xs text-[#A0A8B8]">
          Extra verification is required before: <strong className="text-[#F3F5F8]">{actionLabel}</strong>
        </p>
        <div className="mt-4">
          <TotpCodeInput
            label="6-Digit Phone Code"
            inputAriaLabel="Step-Up 6-Digit Code"
            value={code}
            onChange={setCode}
            autoFocus={true}
          />
        </div>
        <div className="mt-4 flex justify-end gap-2">
          <button
            type="button"
            onClick={onCancel}
            className="rounded-lg border border-[#323846] px-3 py-1.5 text-xs text-[#A0A8B8] hover:bg-[#181B22]"
          >
            Cancel
          </button>
          <button
            type="button"
            disabled={code.replace(/\D/g, "").length !== 6}
            onClick={() => {
              onConfirm(code.replace(/\D/g, ""));
              setCode("");
            }}
            className="rounded-lg bg-[#2563EB] px-3 py-1.5 text-xs font-medium text-white hover:bg-[#1D4ED8] disabled:opacity-50"
          >
            Confirm Action
          </button>
        </div>
      </div>
    </div>
  );
}

export interface SessionExpiredReAuthModalProps {
  open: boolean;
  username: string;
  onRestored: () => void;
  onSignOut: () => void;
}

/**
 * Mid-session expiry recovery modal (Paper `18.5`): lets the operator re-verify in place
 * without losing unsaved work or resetting their active screen.
 */
export function SessionExpiredReAuthModal({
  open,
  username,
  onRestored,
  onSignOut,
}: SessionExpiredReAuthModalProps) {
  const [password, setPassword] = useState("");
  const [code, setCode] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  if (!open) return null;

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!password || code.length !== 6) {
      setError("Enter your password and 6-digit phone code.");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      await api.c27Login(username, password, code);
      setPassword("");
      setCode("");
      onRestored();
    } catch (err) {
      setError(
        err instanceof ApiProblemError
          ? err.detail
          : err instanceof Error
            ? err.message
            : "Could not restore session.",
      );
    } finally {
      setBusy(false);
    }
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Session Expired Re-Authentication"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/80 p-4"
    >
      <div className="w-full max-w-md rounded-xl border border-[#323846] bg-[#0F141C] p-5 text-[#F3F5F8] shadow-2xl">
        <h2 className="text-base font-semibold">Session Expired — Sign Back In</h2>
        <p className="mt-1 text-xs text-[#A0A8B8]">
          Your open screen and unsaved changes are preserved. Verify to continue as{" "}
          <strong>{username}</strong>.
        </p>

        {error && (
          <p
            role="alert"
            className="mt-3 rounded-lg border border-rose-500/40 bg-rose-500/15 px-3 py-2 text-xs text-rose-200"
          >
            {error}
          </p>
        )}

        <form onSubmit={(e) => void handleSubmit(e)} className="mt-4 space-y-3">
          <label className="block text-xs text-[#A0A8B8]">
            Master Password
            <input
              type="password"
              aria-label="Re-Auth Master Password"
              autoComplete="current-password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              className="mt-1 w-full rounded-lg border border-[#323846] bg-[#090C11] px-3 py-2 text-sm text-[#F3F5F8]"
            />
          </label>
          <TotpCodeInput
            label="6-Digit Phone Code"
            inputAriaLabel="Re-Auth 6-Digit Code"
            value={code}
            onChange={setCode}
            disabled={busy}
          />
          <div className="flex items-center justify-between pt-1">
            <button
              type="button"
              onClick={onSignOut}
              className="text-xs text-[#A0A8B8] hover:text-[#F3F5F8]"
            >
              Sign Out Instead
            </button>
            <button
              type="submit"
              disabled={busy || code.length !== 6}
              className="rounded-lg bg-[#2563EB] px-4 py-2 text-xs font-semibold text-white hover:bg-[#1D4ED8] disabled:opacity-50"
            >
              {busy ? "Restoring..." : "Resume Session"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
