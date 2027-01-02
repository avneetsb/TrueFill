import React, { useState } from "react";
import { Fingerprint, Lock, ShieldAlert, ShieldCheck } from "lucide-react";
import { api, ApiProblemError } from "@/lib/api";
import { authenticatePasskeyWithBrowser, isWebAuthnSupported } from "@/lib/webauthn";
import { RecoveryLoginModal } from "./RecoveryLoginModal";
import { TotpCodeInput } from "./TotpCodeInput";

export interface LoginPageProps {
  lockoutSeconds?: number;
  vaultSealed?: boolean;
  onLockout?: (retryAfterSecs: number) => void;
  onSignedIn?: (username: string) => void;
  onPasskeySignIn?: () => void;
}

export function LoginPage({
  lockoutSeconds = 0,
  vaultSealed = false,
  onLockout,
  onSignedIn,
  onPasskeySignIn,
}: LoginPageProps) {
  const [username, setUsername] = useState("owner");
  const [password, setPassword] = useState("");
  const [phoneCode, setPhoneCode] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [passkeyBusy, setPasskeyBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [showRecovery, setShowRecovery] = useState(false);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (lockoutSeconds > 0) {
      setError(`Sign-in temporarily paused. Try again in ${lockoutSeconds} seconds.`);
      return;
    }
    if (!username.trim() || password.length < 8) {
      setError("Enter your account name and master password.");
      return;
    }
    const cleanCode = phoneCode.replace(/\D/g, "");
    if (cleanCode.length !== 6) {
      setError("Enter the 6-digit code from your phone authenticator app.");
      return;
    }
    setError(null);
    setSubmitting(true);
    try {
      const res = await api.c27Login(username.trim(), password, cleanCode);
      setPassword("");
      setPhoneCode("");
      onSignedIn?.(res.username ?? res.subject ?? username.trim());
    } catch (err) {
      if (err instanceof ApiProblemError) {
        if (err.status === 429 && err.retryAfterSecs) {
          onLockout?.(err.retryAfterSecs);
        }
        setError(err.detail);
      } else {
        setError(err instanceof Error ? err.message : "Could not sign in.");
      }
    } finally {
      setSubmitting(false);
    }
  };

  const handlePasskeyClick = async () => {
    if (onPasskeySignIn) {
      onPasskeySignIn();
      return;
    }
    if (lockoutSeconds > 0) return;
    if (!isWebAuthnSupported()) {
      setError("Touch ID / Passkeys are not supported in this browser.");
      return;
    }
    setError(null);
    setPasskeyBusy(true);
    try {
      const challenge = await api.passkeyLoginStart();
      const assertion = await authenticatePasskeyWithBrowser(challenge);
      const res = await api.passkeyLoginFinish(assertion);
      onSignedIn?.(res.username ?? res.subject ?? "owner");
    } catch (err) {
      setError(
        err instanceof ApiProblemError
          ? err.detail
          : err instanceof Error
            ? err.message
            : "Passkey sign-in failed.",
      );
    } finally {
      setPasskeyBusy(false);
    }
  };

  return (
    <div className="flex min-h-screen flex-col items-center justify-center bg-[#0A0B0D] px-4 py-8 text-[#F3F5F8]">
      <section
        aria-label="Operator Sign-In Gate"
        className="w-full max-w-md rounded-2xl border border-[#232730] bg-[#0F141C] p-6 shadow-2xl sm:p-7"
      >
        <div className="mb-5 flex items-center justify-between gap-3">
          <div className="flex items-center gap-3">
            <div className="flex h-10 w-10 items-center justify-center rounded-xl border border-[#3B82F6]/40 bg-[#1D4ED8]/20 text-[#93C5FD]">
              <Lock className="h-5 w-5" />
            </div>
            <div>
              <h1 className="text-lg font-semibold tracking-tight">TrueFill Sign-In</h1>
              <p className="text-xs text-[#A0A8B8]">Single-owner private workspace gate</p>
            </div>
          </div>
          <span className="shrink-0 rounded-full border border-[#323846] bg-[#15181E] px-2.5 py-0.5 text-[11px] font-medium text-[#A0A8B8]">
            Automated Only
          </span>
        </div>

        {vaultSealed && (
          <div
            role="status"
            data-testid="sealed-vault-banner"
            className="mb-4 flex items-start gap-2.5 rounded-xl border border-amber-500/40 bg-amber-500/10 p-3 text-xs text-amber-200"
          >
            <ShieldAlert className="mt-0.5 h-4 w-4 shrink-0 text-amber-400" />
            <div>
              <p className="font-medium text-amber-100">
                Secret Vault is currently locked after restart.
              </p>
              <p className="mt-0.5 text-[11px] text-amber-200/85">
                Sign in first to unlock it safely — sign-in works independently even after reboot.
              </p>
            </div>
          </div>
        )}

        {lockoutSeconds > 0 && (
          <div
            role="alert"
            data-testid="lockout-countdown-banner"
            className="mb-4 rounded-xl border border-rose-500/45 bg-rose-500/12 p-3 text-xs text-rose-200"
          >
            <p className="font-semibold text-rose-100">
              Too many sign-in attempts. Locked for {lockoutSeconds}s countdown.
            </p>
            <p className="mt-0.5 text-[11px] text-rose-200/80">
              Temporary protection paused new attempts. Wait for the timer to expire or unlock from
              your local terminal.
            </p>
          </div>
        )}

        {error && (
          <div
            role="alert"
            className="mb-4 rounded-lg border border-rose-500/40 bg-rose-500/15 px-3 py-2 text-xs text-rose-200"
          >
            {error}
          </div>
        )}

        <form onSubmit={(e) => void handleSubmit(e)} className="space-y-4">
          <label className="block text-xs font-medium text-[#A0A8B8]">
            Account Name
            <input
              aria-label="Account Name"
              autoComplete="username"
              value={username}
              onChange={(e) => setUsername(e.target.value)}
              disabled={lockoutSeconds > 0}
              className="mt-1.5 w-full rounded-lg border border-[#323846] bg-[#090C11] px-3 py-2.5 text-sm text-[#F3F5F8] outline-none transition-colors focus:border-[#3B82F6] disabled:opacity-50"
            />
          </label>
          <label className="block text-xs font-medium text-[#A0A8B8]">
            Master Password
            <input
              aria-label="Master Password"
              type="password"
              autoComplete="current-password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              disabled={lockoutSeconds > 0}
              className="mt-1.5 w-full rounded-lg border border-[#323846] bg-[#090C11] px-3 py-2.5 text-sm text-[#F3F5F8] outline-none transition-colors focus:border-[#3B82F6] disabled:opacity-50"
            />
          </label>

          <TotpCodeInput
            label="6-Digit Phone Code"
            inputAriaLabel="6-Digit Phone Code"
            value={phoneCode}
            onChange={setPhoneCode}
            disabled={lockoutSeconds > 0}
          />

          <button
            type="submit"
            disabled={lockoutSeconds > 0 || submitting}
            className="w-full rounded-lg bg-[#2563EB] px-4 py-2.5 text-sm font-semibold text-white transition-colors hover:bg-[#1D4ED8] disabled:opacity-50"
          >
            {submitting ? "Signing In..." : "Sign In"}
          </button>
        </form>

        <div className="mt-5 flex flex-wrap items-center justify-between gap-2 border-t border-[#232730] pt-4">
          <button
            type="button"
            disabled={lockoutSeconds > 0 || passkeyBusy}
            onClick={() => void handlePasskeyClick()}
            className="inline-flex items-center gap-1.5 rounded-lg border border-[#323846] bg-[#181B22] px-3 py-2 text-xs font-medium text-[#F3F5F8] transition-colors hover:bg-[#1F242E] disabled:opacity-50"
          >
            <Fingerprint className="h-3.5 w-3.5 text-[#93C5FD]" />
            {passkeyBusy ? "Checking Passkey..." : "Use Touch ID / Passkey"}
          </button>
          <button
            type="button"
            onClick={() => setShowRecovery(true)}
            className="text-xs font-medium text-[#93C5FD] hover:underline"
          >
            Use a One-Time Recovery Code
          </button>
        </div>
      </section>

      <div className="mt-5 flex flex-wrap items-center justify-center gap-3 text-[11px] text-[#6E7788]">
        <span className="inline-flex items-center gap-1">
          <ShieldCheck className="h-3.5 w-3.5 text-emerald-500" />
          Protected browser sessions
        </span>
        <span>·</span>
        <span>Auto-lock on inactivity</span>
        <span>·</span>
        <span>Offline authenticator app</span>
      </div>

      {showRecovery && (
        <RecoveryLoginModal
          defaultUsername={username}
          onClose={() => setShowRecovery(false)}
          onRecovered={() => {
            setShowRecovery(false);
            onSignedIn?.(username.trim());
          }}
        />
      )}
    </div>
  );
}
