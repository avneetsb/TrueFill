import React, { useState } from "react";

export interface IdleLockPageProps {
  username?: string;
  onUnlock?: (password: string) => void;
  onEmergencyStop?: () => void;
  emergencyStopped?: boolean;
}

export function IdleLockPage({
  username = "owner",
  onUnlock,
  onEmergencyStop,
  emergencyStopped = false,
}: IdleLockPageProps) {
  const [password, setPassword] = useState("");

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (password.trim()) {
      onUnlock?.(password);
    }
  };

  return (
    <section
      aria-label="Idle Session Lock"
      className="mx-auto max-w-md rounded-xl border border-[#323846] bg-[#0F141C] p-6 text-[#F3F5F8]"
    >
      <div className="mb-4 rounded-lg border border-rose-500/60 bg-rose-950/50 p-3">
        <p className="text-xs font-medium text-rose-200">
          Emergency Stop stays instant (&lt; 100 ms) even while your screen is locked.
        </p>
        <button
          type="button"
          onClick={() => onEmergencyStop?.()}
          className="mt-2 w-full rounded-lg bg-[#E11D48] px-4 py-2.5 text-sm font-bold tracking-wide text-white"
        >
          {emergencyStopped ? "EMERGENCY STOP ENGAGED" : "EMERGENCY STOP"}
        </button>
      </div>

      <h1 className="text-base font-semibold">Workspace Locked ({username})</h1>
      <p className="mt-1 text-xs text-[#A0A8B8]">
        Locked automatically after inactivity. Enter your master password to resume.
      </p>

      <form onSubmit={handleSubmit} className="mt-4 space-y-3">
        <label className="block text-xs text-[#A0A8B8]">
          Master Password
          <input
            aria-label="Unlock Password"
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
          Unlock Session
        </button>
      </form>
    </section>
  );
}
