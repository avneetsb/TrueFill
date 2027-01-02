import React, { useState } from "react";
import { KeyRound, X } from "lucide-react";
import { api, ApiProblemError } from "@/lib/api";

export interface RecoveryLoginModalProps {
  defaultUsername?: string;
  onClose: () => void;
  onRecovered: (code: string, needsTotpRepair?: boolean) => void;
}

export function RecoveryLoginModal({
  defaultUsername = "owner",
  onClose,
  onRecovered,
}: RecoveryLoginModalProps) {
  const [username, setUsername] = useState(defaultUsername);
  const [password, setPassword] = useState("");
  const [code, setCode] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    const cleaned = code.trim().toUpperCase();
    if (!username.trim() || !password) {
      setError("Enter your account name and master password.");
      return;
    }
    if (cleaned.length < 12) {
      setError("Enter a full 12-character one-time recovery code.");
      return;
    }
    setSubmitting(true);
    setError(null);
    try {
      const res = await api.recoveryLogin(username.trim(), password, cleaned);
      setPassword("");
      onRecovered(cleaned, Boolean(res.needs_totp_repair));
    } catch (err) {
      setError(
        err instanceof ApiProblemError
          ? err.detail
          : err instanceof Error
            ? err.message
            : "Recovery code could not be verified.",
      );
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="One-Time Recovery Sign-In"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4"
    >
      <div className="w-full max-w-md rounded-xl border border-[#323846] bg-[#0F141C] p-5 text-[#F3F5F8] shadow-2xl">
        <div className="flex items-start justify-between gap-2">
          <div className="flex items-center gap-2">
            <div className="flex h-8 w-8 items-center justify-center rounded-lg border border-amber-500/40 bg-amber-500/15 text-amber-300">
              <KeyRound className="h-4 w-4" />
            </div>
            <div>
              <h2 className="text-base font-semibold">Sign In with Recovery Code</h2>
              <p className="text-xs text-[#A0A8B8]">Single-use backup if your phone is unavailable</p>
            </div>
          </div>
          <button
            type="button"
            aria-label="Close recovery modal"
            onClick={onClose}
            className="rounded p-1 text-[#A0A8B8] hover:bg-[#1F242E] hover:text-[#F3F5F8]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="mt-3 rounded-lg border border-amber-500/30 bg-amber-500/10 p-2.5 text-[11px] text-amber-200">
          Each backup code is permanently burned after one sign-in. After signing in, open
          Security settings to pair your replacement phone authenticator app.
        </div>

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
            Account Name
            <input
              aria-label="Recovery Account Name"
              autoComplete="username"
              value={username}
              onChange={(e) => setUsername(e.target.value)}
              className="mt-1 w-full rounded-lg border border-[#323846] bg-[#090C11] px-3 py-2 text-sm text-[#F3F5F8]"
            />
          </label>
          <label className="block text-xs text-[#A0A8B8]">
            Master Password
            <input
              aria-label="Recovery Master Password"
              type="password"
              autoComplete="current-password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              className="mt-1 w-full rounded-lg border border-[#323846] bg-[#090C11] px-3 py-2 text-sm text-[#F3F5F8]"
            />
          </label>
          <label className="block text-xs text-[#A0A8B8]">
            One-Time Recovery Code
            <input
              aria-label="Recovery Code"
              placeholder="ABCD-EFGH-JKLM"
              value={code}
              onChange={(e) => setCode(e.target.value.toUpperCase())}
              className="mt-1 w-full rounded-lg border border-[#323846] bg-[#090C11] px-3 py-2 font-mono text-sm uppercase tracking-wider text-[#F3F5F8]"
            />
          </label>
          <div className="flex justify-end gap-2 pt-1">
            <button
              type="button"
              onClick={onClose}
              className="rounded-lg border border-[#323846] px-3 py-2 text-xs text-[#A0A8B8] hover:bg-[#181B22]"
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={submitting}
              className="rounded-lg bg-[#2563EB] px-4 py-2 text-xs font-medium text-white hover:bg-[#1D4ED8] disabled:opacity-50"
            >
              {submitting ? "Verifying..." : "Verify & Sign In"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
