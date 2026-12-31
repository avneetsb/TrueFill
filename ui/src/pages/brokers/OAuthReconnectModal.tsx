import React, { useState } from "react";
import type { BrokerHubCardDto } from "@/lib/api";

export interface OAuthReconnectModalProps {
  open: boolean;
  broker: BrokerHubCardDto | null;
  onStartBrowserSignIn: (brokerSlug: string) => void;
  onCompleteManualPaste: (brokerSlug: string, pastedUrlOrCode: string) => void;
  onClose: () => void;
}

export function OAuthReconnectModal({
  open,
  broker,
  onStartBrowserSignIn,
  onCompleteManualPaste,
  onClose,
}: OAuthReconnectModalProps) {
  const [pastedValue, setPastedValue] = useState("");
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  if (!open || !broker) return null;

  const handleManualSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (!pastedValue.trim()) {
      setErrorMsg("Paste the full redirect web address or session code from your browser.");
      return;
    }
    setErrorMsg(null);
    onCompleteManualPaste(broker.provider_slug, pastedValue.trim());
    setPastedValue("");
  };

  return (
    <div
      role="dialog"
      aria-label={`Daily Morning Sign-In for ${broker.display_name}`}
      className="rounded-xl border border-[#323846] bg-[#12151C] p-5 text-[#F3F5F8] shadow-xl"
    >
      <div className="mb-3 flex items-center justify-between border-b border-[#232730] pb-2">
        <div>
          <h3 className="text-base font-semibold">
            Daily Morning Broker Sign-In — {broker.display_name}
          </h3>
          <p className="text-xs text-[#A0A8B8]">
            Indian broker sessions reset daily at 06:00 IST. Renew before 08:45 IST with zero
            service restarts.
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

      <div className="mb-4 flex flex-wrap items-center justify-between gap-3 rounded-lg border border-emerald-500/30 bg-emerald-950/20 p-3">
        <div className="text-xs">
          <div className="font-semibold text-emerald-200">Option 1: 1-Click Browser Sign-In</div>
          <p className="text-[#A0A8B8]">
            Opens your broker sign-in page with a 5-minute single-use security check.
          </p>
        </div>
        <button
          type="button"
          onClick={() => onStartBrowserSignIn(broker.provider_slug)}
          className="rounded-lg bg-emerald-600 px-3.5 py-2 text-xs font-semibold text-white hover:bg-emerald-500"
        >
          Start 1-Click Daily Sign-In
        </button>
      </div>

      <form onSubmit={handleManualSubmit} className="space-y-2.5">
        <div className="text-xs font-semibold text-amber-200">
          Option 2: CAPTCHA / Manual Redirect Paste Fallback
        </div>
        <p className="text-xs text-[#A0A8B8]">
          If your broker showed a CAPTCHA or did not redirect automatically, copy the full address
          bar URL or session code and paste it below.
        </p>
        {errorMsg && (
          <p role="alert" className="rounded-md bg-rose-950/50 px-3 py-1.5 text-xs text-rose-200">
            {errorMsg}
          </p>
        )}
        <label htmlFor="manual-redirect-paste" className="sr-only">
          Pasted Broker Redirect URL or Session Code
        </label>
        <input
          id="manual-redirect-paste"
          value={pastedValue}
          onChange={(e) => setPastedValue(e.target.value)}
          placeholder="Paste full redirect URL or broker session code..."
          className="w-full rounded-lg border border-[#323846] bg-[#0A0B0D] px-3 py-2 font-mono text-xs"
        />
        <button
          type="submit"
          className="rounded-lg border border-amber-500/40 bg-amber-950/40 px-3.5 py-2 text-xs font-semibold text-amber-200 hover:bg-amber-900/50"
        >
          Complete Manual Sign-In
        </button>
      </form>
    </div>
  );
}
