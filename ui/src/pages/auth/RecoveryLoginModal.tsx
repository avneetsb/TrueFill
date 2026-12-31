import React, { useState } from "react";

export interface RecoveryLoginModalProps {
  onClose: () => void;
  onRecovered: (code: string) => void;
}

export function RecoveryLoginModal({ onClose, onRecovered }: RecoveryLoginModalProps) {
  const [code, setCode] = useState("");
  const [error, setError] = useState<string | null>(null);

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const cleaned = code.trim().toUpperCase();
    if (cleaned.length < 12) {
      setError("Enter a full 12-character one-time recovery code.");
      return;
    }
    setError(null);
    onRecovered(cleaned);
  };

  return (
    <div
      role="dialog"
      aria-label="One-Time Recovery Sign-In"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4"
    >
      <div className="w-full max-w-sm rounded-xl border border-[#323846] bg-[#0F141C] p-5 text-[#F3F5F8]">
        <h2 className="text-base font-semibold">Sign In with Recovery Code</h2>
        <p className="mt-1 text-xs text-[#A0A8B8]">
          Each backup code works once if your authenticator phone is unavailable.
        </p>
        {error && <p className="mt-2 text-xs text-rose-300">{error}</p>}
        <form onSubmit={handleSubmit} className="mt-3 space-y-3">
          <input
            aria-label="Recovery Code"
            placeholder="ABCD-EFGH-JKLM"
            value={code}
            onChange={(e) => setCode(e.target.value)}
            className="w-full rounded-lg border border-[#323846] bg-[#090C11] px-3 py-2 font-mono text-sm uppercase text-[#F3F5F8]"
          />
          <div className="flex justify-end gap-2">
            <button
              type="button"
              onClick={onClose}
              className="rounded-lg border border-[#323846] px-3 py-1.5 text-xs text-[#A0A8B8]"
            >
              Cancel
            </button>
            <button
              type="submit"
              className="rounded-lg bg-[#2563EB] px-3 py-1.5 text-xs font-medium text-white"
            >
              Verify & Sign In
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
