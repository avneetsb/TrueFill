import React, { useState } from "react";
import type { BrokerHubCardDto } from "@/lib/api";
import { TotpCodeInput } from "@/pages/auth/TotpCodeInput";

export interface DisconnectBrokerModalProps {
  open: boolean;
  broker: BrokerHubCardDto | null;
  openPositionsCount?: number;
  openPositionsSummary?: string[];
  errorMessage?: string | null;
  onConfirmDisconnect: (brokerSlug: string, phoneCode: string) => void;
  onClose: () => void;
}

export function DisconnectBrokerModal({
  open,
  broker,
  openPositionsCount = 0,
  openPositionsSummary = [],
  errorMessage = null,
  onConfirmDisconnect,
  onClose,
}: DisconnectBrokerModalProps) {
  const [phoneCode, setPhoneCode] = useState("");
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  if (!open || !broker) return null;

  const effectiveCount = Math.max(openPositionsCount, broker.open_positions_count ?? 0);
  const effectiveSummary =
    openPositionsSummary.length > 0 ? openPositionsSummary : (broker.open_positions_summary ?? []);
  const hasOpenPositions = effectiveCount > 0;

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (hasOpenPositions) {
      setErrorMsg(
        `Cannot wipe credentials while ${effectiveCount} open intraday position(s) exist. Flatten positions first.`,
      );
      return;
    }
    if (phoneCode.trim().length !== 6) {
      setErrorMsg("Enter your 6-digit phone code to wipe saved credentials.");
      return;
    }
    setErrorMsg(null);
    onConfirmDisconnect(broker.provider_slug, phoneCode.trim());
    setPhoneCode("");
  };

  const displayError = errorMsg ?? errorMessage;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-[#050609]/75 p-4 backdrop-blur-xs">
      <div
        role="dialog"
        aria-label={`Disconnect and Wipe ${broker.display_name}`}
        className="w-full max-w-lg rounded-xl border border-[#E11D48]/45 bg-[#121418] p-5 text-[#F3F5F8] shadow-2xl"
      >
        <div className="mb-3 flex items-start justify-between gap-2 border-b border-[#232730] pb-2.5">
          <div>
            <div className="flex items-center gap-2">
              <h3 className="text-base font-semibold text-[#FDA4AF]">
                Disconnect &amp; Wipe Credentials — {broker.display_name}
              </h3>
              <span className="rounded-full border border-[#E11D48]/45 bg-[#BE123C]/15 px-2 py-0.5 font-mono text-[10px] font-semibold text-[#FDA4AF]">
                POSITION GUARD
              </span>
            </div>
            <p className="mt-0.5 text-xs text-[#A0A8B8]">
              Safety guard prevents removing credentials while open positions exist.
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

        {hasOpenPositions && (
          <div
            role="alert"
            className="mb-3 space-y-1.5 rounded-lg border border-[#E11D48]/50 bg-[#BE123C]/20 px-3.5 py-3 text-xs text-[#FDA4AF]"
          >
            <div className="font-semibold">
              Open Position Safety Guard (409): {effectiveCount} open intraday position(s) detected
            </div>
            <p className="text-[#F3F5F8]/85">
              Wiping credentials mid-trade would blind exit stops. Close all open positions on Home
              before disconnecting {broker.display_name}.
            </p>
            {effectiveSummary.length > 0 && (
              <ul className="mt-1 list-disc space-y-0.5 pl-4 font-mono text-[11px] text-[#F3F5F8]/90">
                {effectiveSummary.map((line) => (
                  <li key={line}>{line}</li>
                ))}
              </ul>
            )}
          </div>
        )}

        {displayError && (
          <p role="alert" className="mb-3 rounded-md bg-[#BE123C]/20 px-3 py-2 text-xs text-[#FDA4AF]">
            {displayError}
          </p>
        )}

        <form onSubmit={handleSubmit} className="space-y-4">
          {!hasOpenPositions && (
            <TotpCodeInput
              id="disconnect-phone-code"
              value={phoneCode}
              onChange={setPhoneCode}
              label="6-Digit Phone Code Confirmation"
              inputAriaLabel="6-Digit Phone Code Confirmation"
            />
          )}

          <div className="flex justify-end gap-2 border-t border-[#232730] pt-3">
            <button
              type="button"
              onClick={onClose}
              className="rounded-lg border border-[#323846] px-3.5 py-2 text-xs font-medium text-[#D5DCE6] hover:bg-[#1F242E]"
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={hasOpenPositions}
              className="rounded-lg bg-[#BE123C] px-4 py-2 text-xs font-semibold text-white hover:bg-[#E11D48] disabled:opacity-45"
            >
              {hasOpenPositions ? "Wipe Credentials (Blocked)" : "Wipe Broker Credentials"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
