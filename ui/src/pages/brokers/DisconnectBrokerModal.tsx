import React, { useState } from "react";
import type { BrokerHubCardDto } from "@/lib/api";

export interface DisconnectBrokerModalProps {
  open: boolean;
  broker: BrokerHubCardDto | null;
  openPositionsCount?: number;
  onConfirmDisconnect: (brokerSlug: string, phoneCode: string) => void;
  onClose: () => void;
}

export function DisconnectBrokerModal({
  open,
  broker,
  openPositionsCount = 0,
  onConfirmDisconnect,
  onClose,
}: DisconnectBrokerModalProps) {
  const [phoneCode, setPhoneCode] = useState("");
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  if (!open || !broker) return null;

  const hasOpenPositions = openPositionsCount > 0;

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (hasOpenPositions) {
      setErrorMsg(
        `Cannot wipe credentials while ${openPositionsCount} open intraday position(s) exist. Flatten positions first.`,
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

  return (
    <div
      role="dialog"
      aria-label={`Disconnect and Wipe ${broker.display_name}`}
      className="rounded-xl border border-rose-500/40 bg-[#12151C] p-5 text-[#F3F5F8]"
    >
      <div className="mb-3 flex items-center justify-between border-b border-[#232730] pb-2">
        <h3 className="text-base font-semibold text-rose-200">
          Disconnect &amp; Wipe Credentials — {broker.display_name}
        </h3>
        <button
          type="button"
          onClick={onClose}
          className="rounded-md border border-[#323846] px-2.5 py-1 text-xs text-[#A0A8B8]"
        >
          Close
        </button>
      </div>

      {hasOpenPositions && (
        <div
          role="alert"
          className="mb-3 rounded-lg border border-rose-500/50 bg-rose-950/50 px-3 py-2 text-xs text-rose-200"
        >
          <strong>Open Position Safety Guard (409):</strong> {openPositionsCount} open intraday
          position(s) detected. Close all open positions before disconnecting this broker.
        </div>
      )}

      {errorMsg && (
        <p role="alert" className="mb-3 rounded-md bg-rose-950/50 px-3 py-2 text-xs text-rose-200">
          {errorMsg}
        </p>
      )}

      <form onSubmit={handleSubmit} className="flex flex-wrap items-end justify-between gap-3">
        <div className="space-y-1">
          <label htmlFor="disconnect-phone-code" className="text-xs text-[#A0A8B8]">
            6-Digit Phone Code Confirmation
          </label>
          <input
            id="disconnect-phone-code"
            value={phoneCode}
            onChange={(e) => setPhoneCode(e.target.value)}
            maxLength={6}
            placeholder="123456"
            className="w-40 rounded-lg border border-[#323846] bg-[#0A0B0D] px-3 py-1.5 font-mono text-xs"
          />
        </div>
        <button
          type="submit"
          disabled={hasOpenPositions}
          className="rounded-lg bg-rose-700 px-4 py-2 text-xs font-semibold text-white hover:bg-rose-600 disabled:opacity-50"
        >
          Wipe Broker Credentials
        </button>
      </form>
    </div>
  );
}
