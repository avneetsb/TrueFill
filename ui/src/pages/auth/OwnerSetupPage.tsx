import React, { useState } from "react";

export interface OwnerSetupPageProps {
  onComplete?: (username: string) => void;
}

export function OwnerSetupPage({ onComplete }: OwnerSetupPageProps) {
  const [username, setUsername] = useState("owner");
  const [password, setPassword] = useState("");
  const [savedOffline, setSavedOffline] = useState(false);
  const [enrolledCodes, setEnrolledCodes] = useState<string[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  const handleEnroll = (e: React.FormEvent) => {
    e.preventDefault();
    if (password.length < 12) {
      setError("Use at least 12 characters with uppercase, lowercase, and numbers.");
      return;
    }
    setError(null);
    setEnrolledCodes([
      "TRFL-2026-A1B2",
      "TRFL-2026-C3D4",
      "TRFL-2026-E5F6",
      "TRFL-2026-G7H8",
      "TRFL-2026-J9K2",
    ]);
  };

  return (
    <section
      aria-label="First-Time Owner Setup"
      className="mx-auto max-w-lg rounded-xl border border-[#232730] bg-[#0F141C] p-6 text-[#F3F5F8]"
    >
      <h1 className="text-lg font-semibold">First-Time Owner Setup</h1>
      <p className="mt-1 text-xs text-[#A0A8B8]">
        Create your single-owner account and save your one-time recovery codes offline.
      </p>

      {error && (
        <div role="alert" className="mt-3 rounded border border-rose-500/40 bg-rose-500/15 p-2 text-xs text-rose-200">
          {error}
        </div>
      )}

      {!enrolledCodes ? (
        <form onSubmit={handleEnroll} className="mt-4 space-y-3">
          <label className="block text-xs text-[#A0A8B8]">
            Owner Username
            <input
              aria-label="Owner Username"
              value={username}
              onChange={(e) => setUsername(e.target.value)}
              className="mt-1 w-full rounded-lg border border-[#323846] bg-[#090C11] px-3 py-2 text-sm text-[#F3F5F8]"
            />
          </label>
          <label className="block text-xs text-[#A0A8B8]">
            Master Password (12+ chars)
            <input
              aria-label="Master Password"
              type="password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              className="mt-1 w-full rounded-lg border border-[#323846] bg-[#090C11] px-3 py-2 text-sm text-[#F3F5F8]"
            />
          </label>
          <button
            type="submit"
            className="w-full rounded-lg bg-[#2563EB] px-4 py-2 text-sm font-medium text-white"
          >
            Create Owner Account & Generate Recovery Codes
          </button>
        </form>
      ) : (
        <div className="mt-4 space-y-3">
          <div className="rounded-lg border border-amber-500/40 bg-amber-500/10 p-3 text-xs text-amber-200">
            Save these one-time recovery codes offline now. They will not be shown again.
          </div>
          <ul className="grid grid-cols-2 gap-2 font-mono text-xs">
            {enrolledCodes.map((code) => (
              <li key={code} className="rounded border border-[#323846] bg-[#090C11] px-2 py-1">
                {code}
              </li>
            ))}
          </ul>
          <label className="flex items-center gap-2 text-xs text-[#D5DCE6]">
            <input
              type="checkbox"
              checked={savedOffline}
              onChange={(e) => setSavedOffline(e.target.checked)}
            />
            I have saved my recovery codes offline
          </label>
          <button
            type="button"
            disabled={!savedOffline}
            onClick={() => onComplete?.(username)}
            className="w-full rounded-lg bg-emerald-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50"
          >
            Continue to Command Center
          </button>
        </div>
      )}
    </section>
  );
}
