import React, { useState } from "react";
import { RecoveryLoginModal } from "./RecoveryLoginModal";

export interface LoginPageProps {
  lockoutSeconds?: number;
  vaultSealed?: boolean;
  onSignedIn?: (username: string) => void;
  onPasskeySignIn?: () => void;
}

export function LoginPage({
  lockoutSeconds = 0,
  vaultSealed = false,
  onSignedIn,
  onPasskeySignIn,
}: LoginPageProps) {
  const [username, setUsername] = useState("owner");
  const [password, setPassword] = useState("");
  const [phoneCode, setPhoneCode] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [showRecovery, setShowRecovery] = useState(false);

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (lockoutSeconds > 0) {
      setError(`Sign-in temporarily paused. Try again in ${lockoutSeconds} seconds.`);
      return;
    }
    if (!username.trim() || password.length < 8) {
      setError("Enter your account name and master password.");
      return;
    }
    setError(null);
    onSignedIn?.(username.trim());
  };

  return (
    <section
      aria-label="Operator Sign-In Gate"
      className="mx-auto max-w-md rounded-xl border border-[#232730] bg-[#0F141C] p-6 text-[#F3F5F8] shadow-xl"
    >
      <div className="mb-4 flex items-center justify-between">
        <div>
          <h1 className="text-lg font-semibold">TrueFill Sign-In</h1>
          <p className="text-xs text-[#A0A8B8]">Single-owner private workspace gate</p>
        </div>
        <span className="rounded-full border border-[#323846] px-2.5 py-0.5 text-[11px] text-[#A0A8B8]">
          Automated Only
        </span>
      </div>

      {vaultSealed && (
        <div
          role="status"
          className="mb-4 rounded-lg border border-amber-500/40 bg-amber-500/10 p-3 text-xs text-amber-200"
        >
          Secret Vault is currently locked after restart. Sign in first to unlock it safely.
        </div>
      )}

      {lockoutSeconds > 0 && (
        <div
          role="alert"
          className="mb-4 rounded-lg border border-rose-500/40 bg-rose-500/10 p-3 text-xs text-rose-200"
        >
          Too many sign-in attempts. Locked for {lockoutSeconds}s countdown.
        </div>
      )}

      {error && (
        <div role="alert" className="mb-3 rounded border border-rose-500/40 bg-rose-500/15 p-2 text-xs text-rose-200">
          {error}
        </div>
      )}

      <form onSubmit={handleSubmit} className="space-y-3">
        <label className="block text-xs text-[#A0A8B8]">
          Account Name
          <input
            aria-label="Account Name"
            value={username}
            onChange={(e) => setUsername(e.target.value)}
            className="mt-1 w-full rounded-lg border border-[#323846] bg-[#090C11] px-3 py-2 text-sm text-[#F3F5F8]"
          />
        </label>
        <label className="block text-xs text-[#A0A8B8]">
          Master Password
          <input
            aria-label="Master Password"
            type="password"
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            className="mt-1 w-full rounded-lg border border-[#323846] bg-[#090C11] px-3 py-2 text-sm text-[#F3F5F8]"
          />
        </label>
        <label className="block text-xs text-[#A0A8B8]">
          6-Digit Phone Code
          <input
            aria-label="6-Digit Phone Code"
            inputMode="numeric"
            maxLength={6}
            placeholder="123456"
            value={phoneCode}
            onChange={(e) => setPhoneCode(e.target.value)}
            className="mt-1 w-full rounded-lg border border-[#323846] bg-[#090C11] px-3 py-2 font-mono text-sm text-[#F3F5F8]"
          />
        </label>

        <button
          type="submit"
          disabled={lockoutSeconds > 0}
          className="w-full rounded-lg bg-[#2563EB] px-4 py-2 text-sm font-medium text-white disabled:opacity-50"
        >
          Sign In
        </button>
      </form>

      <div className="mt-4 flex flex-wrap items-center justify-between gap-2 border-t border-[#232730] pt-3">
        <button
          type="button"
          onClick={() => onPasskeySignIn?.()}
          className="rounded-lg border border-[#323846] bg-[#181B22] px-3 py-1.5 text-xs text-[#F3F5F8]"
        >
          Use Touch ID / Passkey
        </button>
        <button
          type="button"
          onClick={() => setShowRecovery(true)}
          className="text-xs text-[#93C5FD] underline"
        >
          Use a One-Time Recovery Code
        </button>
      </div>

      {showRecovery && (
        <RecoveryLoginModal
          onClose={() => setShowRecovery(false)}
          onRecovered={() => {
            setShowRecovery(false);
            onSignedIn?.(username);
          }}
        />
      )}
    </section>
  );
}
