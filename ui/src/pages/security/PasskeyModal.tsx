import React, { useState } from "react";
import { Fingerprint, X } from "lucide-react";
import { api, ApiProblemError, type PasskeyItemDto } from "@/lib/api";
import { isWebAuthnSupported, registerPasskeyWithBrowser } from "@/lib/webauthn";
import { TotpCodeInput } from "@/pages/auth/TotpCodeInput";

export interface PasskeyModalProps {
  open: boolean;
  username: string;
  onClose: () => void;
  onRegistered: (passkey: PasskeyItemDto) => void;
}

export function PasskeyModal({ open, username, onClose, onRegistered }: PasskeyModalProps) {
  const [label, setLabel] = useState("Mac Touch ID");
  const [phoneCode, setPhoneCode] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  if (!open) return null;

  const handleRegister = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!isWebAuthnSupported()) {
      setError("Touch ID / Passkeys are not supported in this browser.");
      return;
    }
    if (phoneCode.length !== 6) {
      setError("Enter the 6-digit code from your phone authenticator app.");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const challenge = await api.passkeyRegisterStart(phoneCode);
      const attestation = await registerPasskeyWithBrowser(challenge, username, label);
      const saved = await api.passkeyRegisterFinish(attestation);
      setPhoneCode("");
      onRegistered(saved);
    } catch (err) {
      setError(
        err instanceof ApiProblemError
          ? err.detail
          : err instanceof Error
            ? err.message
            : "Passkey registration failed.",
      );
    } finally {
      setBusy(false);
    }
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Register Touch ID Passkey"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4"
    >
      <div className="w-full max-w-md rounded-xl border border-[#323846] bg-[#0F141C] p-5 text-[#F3F5F8] shadow-2xl">
        <div className="flex items-start justify-between">
          <div className="flex items-center gap-2">
            <Fingerprint className="h-4 w-4 text-[#93C5FD]" />
            <h2 className="text-base font-semibold">Register Touch ID / Passkey</h2>
          </div>
          <button
            type="button"
            aria-label="Close passkey modal"
            onClick={onClose}
            className="rounded p-1 text-[#A0A8B8] hover:bg-[#1F242E]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>
        <p className="mt-1 text-xs text-[#A0A8B8]">
          Pair Touch ID, Face ID, or a hardware security key for fast sign-in and screen unlock.
        </p>

        {error && (
          <p
            role="alert"
            className="mt-3 rounded-lg border border-rose-500/40 bg-rose-500/15 px-3 py-2 text-xs text-rose-200"
          >
            {error}
          </p>
        )}

        <form onSubmit={(e) => void handleRegister(e)} className="mt-4 space-y-3">
          <label className="block text-xs text-[#A0A8B8]">
            Device Name
            <input
              aria-label="Passkey Device Label"
              value={label}
              onChange={(e) => setLabel(e.target.value)}
              placeholder="Mac Studio Touch ID"
              className="mt-1 w-full rounded-lg border border-[#323846] bg-[#090C11] px-3 py-2 text-sm text-[#F3F5F8]"
            />
          </label>
          <TotpCodeInput
            label="Confirm With 6-Digit Phone Code"
            inputAriaLabel="Passkey Registration Phone Code"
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
              {busy ? "Waiting for Touch ID..." : "Continue to Touch ID"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
