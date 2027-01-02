import React, { useState } from "react";
import { AlertOctagon, ChevronDown, ChevronUp, Fingerprint, Lock, LogOut } from "lucide-react";
import { api, ApiProblemError } from "@/lib/api";
import { authenticatePasskeyWithBrowser, isWebAuthnSupported } from "@/lib/webauthn";
import { TotpCodeInput } from "./TotpCodeInput";

export interface IdleLockPageProps {
  username?: string;
  onUnlock?: (credential: string) => void;
  onSignOut?: () => void;
  onEmergencyStop?: () => void;
  emergencyStopped?: boolean;
}

export function IdleLockPage({
  username = "owner",
  onUnlock,
  onSignOut,
  onEmergencyStop,
  emergencyStopped = false,
}: IdleLockPageProps) {
  const [phoneCode, setPhoneCode] = useState("");
  const [showPasswordFallback, setShowPasswordFallback] = useState(false);
  const [password, setPassword] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const handleTotpUnlock = async (e: React.FormEvent) => {
    e.preventDefault();
    const clean = phoneCode.replace(/\D/g, "");
    if (clean.length !== 6) {
      setError("Enter the 6-digit code from your phone authenticator app.");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      await api.unlockSession({ totp_code: clean });
      setPhoneCode("");
      onUnlock?.(clean);
    } catch (err) {
      setError(
        err instanceof ApiProblemError
          ? err.detail
          : err instanceof Error
            ? err.message
            : "Unlock failed.",
      );
    } finally {
      setBusy(false);
    }
  };

  const handlePasswordUnlock = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!password.trim()) {
      setError("Enter your master password.");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      await api.unlockSession({ password });
      const pw = password;
      setPassword("");
      onUnlock?.(pw);
    } catch (err) {
      setError(
        err instanceof ApiProblemError
          ? err.detail
          : err instanceof Error
            ? err.message
            : "Unlock failed.",
      );
    } finally {
      setBusy(false);
    }
  };

  const handlePasskeyUnlock = async () => {
    if (!isWebAuthnSupported()) {
      setError("Touch ID / Passkeys are not supported in this browser.");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const challenge = await api.passkeyUnlockStart();
      const assertion = await authenticatePasskeyWithBrowser(challenge);
      await api.passkeyUnlockFinish(assertion);
      onUnlock?.("passkey");
    } catch (err) {
      setError(
        err instanceof ApiProblemError
          ? err.detail
          : err instanceof Error
            ? err.message
            : "Passkey unlock failed.",
      );
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="flex min-h-screen flex-col items-center justify-center bg-[#0A0B0D] px-4 py-8 text-[#F3F5F8]">
      <section
        aria-label="Idle Session Lock"
        className="w-full max-w-md rounded-2xl border border-[#323846] bg-[#0F141C] p-6 shadow-2xl"
      >
        {/* Prominent crimson Emergency Stop always active while locked */}
        <div className="mb-5 rounded-xl border border-rose-500/60 bg-rose-950/60 p-3.5">
          <p className="text-xs font-medium text-rose-100">
            Emergency Stop stays instant (&lt; 100 ms) even while your screen is locked.
          </p>
          <button
            type="button"
            data-testid="locked-emergency-stop-button"
            onClick={() => onEmergencyStop?.()}
            className="mt-2.5 flex w-full items-center justify-center gap-2 rounded-lg bg-[#BE123C] px-4 py-3 text-sm font-extrabold tracking-wide text-white shadow hover:bg-rose-700"
          >
            <AlertOctagon className="h-4 w-4" />
            {emergencyStopped ? "EMERGENCY STOP ENGAGED" : "EMERGENCY STOP"}
          </button>
        </div>

        <div className="flex items-center gap-2.5">
          <div className="flex h-9 w-9 items-center justify-center rounded-lg border border-[#323846] bg-[#181B22] text-[#93C5FD]">
            <Lock className="h-4 w-4" />
          </div>
          <div>
            <h1 className="text-base font-semibold">Workspace Locked ({username})</h1>
            <p className="text-xs text-[#A0A8B8]">
              Locked automatically after inactivity. Verify to resume.
            </p>
          </div>
        </div>

        {error && (
          <div
            role="alert"
            className="mt-3 rounded-lg border border-rose-500/40 bg-rose-500/15 px-3 py-2 text-xs text-rose-200"
          >
            {error}
          </div>
        )}

        <form onSubmit={(e) => void handleTotpUnlock(e)} className="mt-4 space-y-3">
          <TotpCodeInput
            label="6-Digit Phone Code"
            inputAriaLabel="Unlock 6-Digit Code"
            value={phoneCode}
            onChange={setPhoneCode}
            disabled={busy}
            autoFocus={true}
          />
          <button
            type="submit"
            disabled={busy || phoneCode.length !== 6}
            className="w-full rounded-lg bg-[#2563EB] px-4 py-2.5 text-sm font-semibold text-white hover:bg-[#1D4ED8] disabled:opacity-50"
          >
            {busy ? "Unlocking..." : "Unlock Session"}
          </button>
        </form>

        <div className="mt-3">
          <button
            type="button"
            disabled={busy}
            onClick={() => void handlePasskeyUnlock()}
            className="flex w-full items-center justify-center gap-2 rounded-lg border border-[#323846] bg-[#181B22] px-4 py-2 text-xs font-medium text-[#F3F5F8] hover:bg-[#1F242E] disabled:opacity-50"
          >
            <Fingerprint className="h-4 w-4 text-[#93C5FD]" />
            Use Touch ID / Passkey
          </button>
        </div>

        <div className="mt-4 border-t border-[#232730] pt-3">
          <button
            type="button"
            onClick={() => setShowPasswordFallback((v) => !v)}
            className="flex w-full items-center justify-between text-xs text-[#A0A8B8] hover:text-[#F3F5F8]"
          >
            <span>Unlock with Master Password instead</span>
            {showPasswordFallback ? (
              <ChevronUp className="h-3.5 w-3.5" />
            ) : (
              <ChevronDown className="h-3.5 w-3.5" />
            )}
          </button>

          {showPasswordFallback && (
            <form onSubmit={(e) => void handlePasswordUnlock(e)} className="mt-3 space-y-2.5">
              <label className="block text-xs text-[#A0A8B8]">
                Master Password
                <input
                  aria-label="Unlock Password"
                  type="password"
                  autoComplete="current-password"
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  className="mt-1 w-full rounded-lg border border-[#323846] bg-[#090C11] px-3 py-2 text-sm text-[#F3F5F8]"
                />
              </label>
              <button
                type="submit"
                disabled={busy}
                className="w-full rounded-lg border border-[#3B82F6]/50 bg-[#1D4ED8]/20 px-4 py-2 text-xs font-semibold text-[#93C5FD] hover:bg-[#1D4ED8]/30 disabled:opacity-50"
              >
                Unlock With Password
              </button>
            </form>
          )}
        </div>

        <div className="mt-4 flex justify-center">
          <button
            type="button"
            onClick={() => onSignOut?.()}
            className="inline-flex items-center gap-1.5 text-xs text-[#A0A8B8] hover:text-[#F3F5F8]"
          >
            <LogOut className="h-3.5 w-3.5" />
            Sign Out Completely
          </button>
        </div>
      </section>
    </div>
  );
}
