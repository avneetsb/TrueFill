import React, { useState } from "react";
import type { BrokerHubCardDto } from "@/lib/api";

export interface ExecutionModeModalProps {
  open: boolean;
  broker: BrokerHubCardDto | null;
  vaultDevMemoryMode?: boolean;
  onConfirmMode: (brokerSlug: string, mode: string, phoneCode: string) => void;
  onClose: () => void;
}

export function ExecutionModeModal({
  open,
  broker,
  vaultDevMemoryMode = false,
  onConfirmMode,
  onClose,
}: ExecutionModeModalProps) {
  const [selectedMode, setSelectedMode] = useState<string>(broker?.execution_mode ?? "PAPER");
  const [phoneCode, setPhoneCode] = useState("");
  const [blockedReason, setBlockedReason] = useState<string | null>(null);

  if (!open || !broker) return null;

  const isLiveBlocked = selectedMode === "LIVE_ARMED" && vaultDevMemoryMode;

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (isLiveBlocked) {
      setBlockedReason(
        "Live Armed mode is blocked while Secret Vault is running in temporary in-memory development mode.",
      );
      return;
    }
    if (phoneCode.trim().length !== 6) {
      setBlockedReason("Enter your 6-digit phone code to switch execution mode.");
      return;
    }
    setBlockedReason(null);
    onConfirmMode(broker.provider_slug, selectedMode, phoneCode.trim());
    setPhoneCode("");
  };

  return (
    <div
      role="dialog"
      aria-label={`Execution Mode Switch for ${broker.display_name}`}
      className="rounded-xl border border-[#323846] bg-[#12151C] p-5 text-[#F3F5F8]"
    >
      <div className="mb-3 flex items-center justify-between border-b border-[#232730] pb-2">
        <h3 className="text-base font-semibold">
          Trading Mode Governance — {broker.display_name}
        </h3>
        <button
          type="button"
          onClick={onClose}
          className="rounded-md border border-[#323846] px-2.5 py-1 text-xs text-[#A0A8B8]"
        >
          Close
        </button>
      </div>

      {vaultDevMemoryMode && (
        <div
          role="alert"
          className="mb-3 rounded-lg border border-amber-500/50 bg-amber-950/40 px-3 py-2 text-xs text-amber-200"
        >
          Live Armed mode requires persistent encrypted Secret Vault storage (HTTP 412 guard).
        </div>
      )}

      {blockedReason && (
        <p role="alert" className="mb-3 rounded-md bg-rose-950/50 px-3 py-2 text-xs text-rose-200">
          {blockedReason}
        </p>
      )}

      <form onSubmit={handleSubmit} className="space-y-3">
        <div className="grid gap-2 sm:grid-cols-3">
          {(
            [
              ["PAPER", "Practice Mode (Paper)"],
              ["LIVE_DISABLED", "Live Disabled (Read-Only)"],
              ["LIVE_ARMED", "Live Armed (Real Money)"],
            ] as const
          ).map(([val, label]) => (
            <button
              key={val}
              type="button"
              onClick={() => setSelectedMode(val)}
              className={`rounded-lg border px-3 py-2 text-left text-xs font-medium ${
                selectedMode === val
                  ? "border-blue-500 bg-blue-950/40 text-white"
                  : "border-[#232730] bg-[#0E1014] text-[#A0A8B8]"
              }`}
            >
              {label}
            </button>
          ))}
        </div>

        <div className="flex flex-wrap items-end justify-between gap-3">
          <div className="space-y-1">
            <label htmlFor="mode-phone-code" className="text-xs text-[#A0A8B8]">
              6-Digit Phone Code Confirmation
            </label>
            <input
              id="mode-phone-code"
              value={phoneCode}
              onChange={(e) => setPhoneCode(e.target.value)}
              maxLength={6}
              placeholder="123456"
              className="w-40 rounded-lg border border-[#323846] bg-[#0A0B0D] px-3 py-1.5 font-mono text-xs"
            />
          </div>
          <button
            type="submit"
            disabled={isLiveBlocked}
            className="rounded-lg bg-rose-700 px-4 py-2 text-xs font-semibold text-white hover:bg-rose-600 disabled:opacity-50"
          >
            Apply Mode Change
          </button>
        </div>
      </form>
    </div>
  );
}
