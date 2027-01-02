import React, { useState } from "react";
import { KeyRound, X } from "lucide-react";
import { api, ApiProblemError } from "@/lib/api";
import { TotpCodeInput } from "@/pages/auth/TotpCodeInput";

export interface ChangePasswordModalProps {
  open: boolean;
  onClose: () => void;
  onChanged: (revokedCount: number) => void;
}

export function ChangePasswordModal({ open, onClose, onChanged }: ChangePasswordModalProps) {
  const [currentPassword, setCurrentPassword] = useState("");
  const [newPassword, setNewPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [phoneCode, setPhoneCode] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  if (!open) return null;

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (newPassword.length < 12) {
      setError("New password must be at least 12 characters with upper, lower, and numbers.");
      return;
    }
    if (newPassword !== confirmPassword) {
      setError("New passwords do not match.");
      return;
    }
    if (phoneCode.length !== 6) {
      setError("Enter the 6-digit code from your phone authenticator app.");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const res = await api.changePassword(currentPassword, newPassword, phoneCode);
      setCurrentPassword("");
      setNewPassword("");
      setConfirmPassword("");
      setPhoneCode("");
      onChanged(res.other_sessions_revoked ?? 0);
    } catch (err) {
      setError(
        err instanceof ApiProblemError
          ? err.detail
          : err instanceof Error
            ? err.message
            : "Password update failed.",
      );
    } finally {
      setBusy(false);
    }
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Change Master Password"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4"
    >
      <div className="w-full max-w-md rounded-xl border border-[#323846] bg-[#0F141C] p-5 text-[#F3F5F8] shadow-2xl">
        <div className="flex items-start justify-between">
          <div className="flex items-center gap-2">
            <KeyRound className="h-4 w-4 text-[#93C5FD]" />
            <h2 className="text-base font-semibold">Change Master Password</h2>
          </div>
          <button
            type="button"
            aria-label="Close change password modal"
            onClick={onClose}
            className="rounded p-1 text-[#A0A8B8] hover:bg-[#1F242E]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>
        <p className="mt-1 text-xs text-[#A0A8B8]">
          All other signed-in devices will be signed out immediately after saving.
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
            Current Password
            <input
              aria-label="Current Password"
              type="password"
              autoComplete="current-password"
              value={currentPassword}
              onChange={(e) => setCurrentPassword(e.target.value)}
              className="mt-1 w-full rounded-lg border border-[#323846] bg-[#090C11] px-3 py-2 text-sm text-[#F3F5F8]"
            />
          </label>
          <label className="block text-xs text-[#A0A8B8]">
            New Password (12+ chars)
            <input
              aria-label="New Password"
              type="password"
              autoComplete="new-password"
              value={newPassword}
              onChange={(e) => setNewPassword(e.target.value)}
              className="mt-1 w-full rounded-lg border border-[#323846] bg-[#090C11] px-3 py-2 text-sm text-[#F3F5F8]"
            />
          </label>
          <label className="block text-xs text-[#A0A8B8]">
            Confirm New Password
            <input
              aria-label="Confirm New Password"
              type="password"
              autoComplete="new-password"
              value={confirmPassword}
              onChange={(e) => setConfirmPassword(e.target.value)}
              className="mt-1 w-full rounded-lg border border-[#323846] bg-[#090C11] px-3 py-2 text-sm text-[#F3F5F8]"
            />
          </label>
          <TotpCodeInput
            label="Confirm With 6-Digit Phone Code"
            inputAriaLabel="Password Change Phone Code"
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
              className="rounded-lg bg-[#2563EB] px-4 py-2 text-xs font-semibold text-white hover:bg-[#1D4ED8] disabled:opacity-50"
            >
              {busy ? "Saving..." : "Update Password"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
