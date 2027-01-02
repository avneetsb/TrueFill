import React, { useState } from "react";
import type { BrokerHubCardDto } from "@/lib/api";
import { TotpCodeInput } from "@/pages/auth/TotpCodeInput";

export interface ExecutionModeModalProps {
  open: boolean;
  broker: BrokerHubCardDto | null;
  vaultDevMemoryMode?: boolean;
  errorMessage?: string | null;
  onConfirmMode: (brokerSlug: string, mode: string, phoneCode: string) => void;
  onClose: () => void;
}

export function ExecutionModeModal({
  open,
  broker,
  vaultDevMemoryMode = false,
  errorMessage = null,
  onConfirmMode,
  onClose,
}: ExecutionModeModalProps) {
  const [selectedMode, setSelectedMode] = useState<string>(broker?.execution_mode ?? "PAPER");
  const [phoneCode, setPhoneCode] = useState("");
  const [blockedReason, setBlockedReason] = useState<string | null>(null);

  if (!open || !broker) return null;

  const isLiveBlocked = selectedMode === "LIVE_ARMED" && vaultDevMemoryMode;
  const cashPct = broker.cash_ratio_bps != null ? (broker.cash_ratio_bps / 100).toFixed(1) : "50.0";
  const preflight = [
    { label: "Credentials sealed in persistent Encrypted Vault", ok: !vaultDevMemoryMode && broker.vault_kv_version > 0 },
    { label: "SEBI Static Egress IP matched", ok: broker.static_ip_verified },
    { label: "8 / 8 Broker API capability & order-tag checks", ok: broker.last_probe_status === "PASS" },
    { label: `Live Cash & 50:50 Collateral Ratio verified (${cashPct}%)`, ok: (broker.cash_ratio_bps ?? 5000) >= 5000 },
    { label: "24h daily session active", ok: broker.auth_state === "CONNECTED" },
  ];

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

  const displayError = blockedReason ?? errorMessage;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-[#050609]/75 p-4 backdrop-blur-xs">
      <div
        role="dialog"
        aria-label={`Execution Mode Switch for ${broker.display_name}`}
        className="w-full max-w-xl rounded-xl border border-[#323846] bg-[#121418] p-5 text-[#F3F5F8] shadow-2xl"
      >
        <div className="mb-3 flex items-start justify-between gap-2 border-b border-[#232730] pb-2.5">
          <div>
            <div className="flex items-center gap-2">
              <h3 className="text-base font-semibold">
                Trading Mode Governance — {broker.display_name}
              </h3>
              <span className="rounded-full border border-[#3B82F6]/40 bg-[#1D4ED8]/15 px-2 py-0.5 font-mono text-[10px] font-semibold text-[#93C5FD]">
                PHONE CODE REQUIRED
              </span>
            </div>
            <p className="mt-0.5 text-xs text-[#A0A8B8]">
              Confirm pre-flight safety checks and your 6-digit phone code before arming real money.
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded-md border border-[#323846] px-2.5 py-1 text-xs text-[#A0A8B8] hover:text-white"
          >
            Close
          </button>
        </div>

        <ul className="mb-3 space-y-1.5 rounded-lg border border-[#232730] bg-[#0E1014] p-3 text-xs">
          {preflight.map((item, idx) => (
            <li key={item.label} className="flex items-center justify-between gap-2">
              <span className="text-[#D5DCE6]">
                {idx + 1}. {item.label}
              </span>
              <span
                className={`rounded-full px-2 py-0.5 font-mono text-[10px] font-semibold ${
                  item.ok
                    ? "bg-[#10B981]/15 text-[#6EE7B7]"
                    : "bg-[#F59E0B]/15 text-[#FCD34D]"
                }`}
              >
                {item.ok ? "PASS" : "CHECK"}
              </span>
            </li>
          ))}
        </ul>

        {vaultDevMemoryMode && (
          <div
            role="alert"
            className="mb-3 rounded-lg border border-[#F59E0B]/50 bg-[#F59E0B]/15 px-3 py-2 text-xs text-[#FCD34D]"
          >
            Live Armed mode requires persistent encrypted Secret Vault storage (HTTP 412 guard).
          </div>
        )}

        {displayError && (
          <p role="alert" className="mb-3 rounded-md bg-[#BE123C]/20 px-3 py-2 text-xs text-[#FDA4AF]">
            {displayError}
          </p>
        )}

        <form onSubmit={handleSubmit} className="space-y-4">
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
                className={`rounded-lg border px-3 py-2 text-left text-xs font-medium transition-colors ${
                  selectedMode === val
                    ? val === "LIVE_ARMED"
                      ? "border-[#E11D48] bg-[#BE123C]/20 text-[#FDA4AF]"
                      : "border-[#3B82F6] bg-[#1D4ED8]/20 text-white"
                    : "border-[#232730] bg-[#0E1014] text-[#A0A8B8] hover:border-[#323846]"
                }`}
              >
                {label}
              </button>
            ))}
          </div>

          <TotpCodeInput
            id="mode-phone-code"
            value={phoneCode}
            onChange={setPhoneCode}
            label="TrueFill 6-Digit Phone Code (Authenticator App)"
            inputAriaLabel="6-Digit Phone Code Confirmation"
          />

          <div className="flex flex-wrap justify-end gap-2 border-t border-[#232730] pt-3">
            <button
              type="button"
              onClick={onClose}
              className="rounded-lg border border-[#323846] px-3.5 py-2 text-xs font-medium text-[#D5DCE6] hover:bg-[#1F242E]"
            >
              Stay in Paper Practice
            </button>
            <button
              type="submit"
              disabled={isLiveBlocked}
              className="rounded-lg bg-[#BE123C] px-4 py-2 text-xs font-semibold text-white hover:bg-[#E11D48] disabled:opacity-50"
            >
              Apply Mode Change
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
