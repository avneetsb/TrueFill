import React, { useState } from "react";
import type { BrokerHubCardDto } from "@/lib/api";

export interface BrokerSetupWizardModalProps {
  open: boolean;
  broker: BrokerHubCardDto | null;
  isRotation: boolean;
  previewCode?: string;
  previewRemainingSecs?: number;
  onPreviewTotp: (seed: string) => void;
  onSave: (
    brokerSlug: string,
    fields: Record<string, string>,
    isRotation: boolean,
    phoneCode: string,
  ) => void;
  onClose: () => void;
}

function brokerPortalHref(slug: string): string {
  switch (slug) {
    case "dhan":
      return "https://web.dhan.co/";
    case "zerodha":
      return "https://developers.kite.trade/";
    case "fyers":
      return "https://myapi.fyers.in/dashboard/";
    default:
      return "https://web.dhan.co/";
  }
}

export function BrokerSetupWizardModal({
  open,
  broker,
  isRotation,
  previewCode = "482910",
  previewRemainingSecs = 22,
  onPreviewTotp,
  onSave,
  onClose,
}: BrokerSetupWizardModalProps) {
  const [clientId, setClientId] = useState("");
  const [apiKey, setApiKey] = useState("");
  const [apiSecret, setApiSecret] = useState("");
  const [totpSeed, setTotpSeed] = useState("");
  const [phoneCode, setPhoneCode] = useState("");
  const [formError, setFormError] = useState<string | null>(null);

  if (!open || !broker) return null;

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (phoneCode.trim().length !== 6) {
      setFormError("Enter your 6-digit phone code to save broker credentials.");
      return;
    }
    const fields: Record<string, string> = {};
    if (clientId.trim()) fields.client_id = clientId.trim();
    if (apiKey.trim()) fields.api_key = apiKey.trim();
    if (apiSecret.trim()) fields.api_secret = apiSecret.trim();
    if (totpSeed.trim()) fields.totp_seed = totpSeed.trim();
    if (Object.keys(fields).length === 0) {
      setFormError("Enter at least one credential field to update.");
      return;
    }
    setFormError(null);
    onSave(broker.provider_slug, fields, isRotation, phoneCode.trim());
    setClientId("");
    setApiKey("");
    setApiSecret("");
    setTotpSeed("");
    setPhoneCode("");
  };

  return (
    <div
      role="dialog"
      aria-label={`${isRotation ? "Rotate" : "Setup"} ${broker.display_name} Credentials`}
      className="rounded-xl border border-[#323846] bg-[#12151C] p-5 text-[#F3F5F8] shadow-xl"
    >
      <div className="mb-3 flex items-center justify-between border-b border-[#232730] pb-2">
        <div>
          <h3 className="text-base font-semibold">
            {isRotation ? "Rotate Broker Credentials" : "Guided Broker Setup"} —{" "}
            {broker.display_name}
          </h3>
          <p className="text-xs text-[#A0A8B8]">
            Write-only save: existing keys are never shown back.{" "}
            {isRotation
              ? "Leave any field blank to keep its current saved value untouched."
              : "Paste fresh keys from your broker developer portal."}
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

      <div className="mb-3 flex flex-wrap items-center justify-between gap-2 rounded-lg border border-[#232730] bg-[#0E1014] px-3 py-2 text-xs">
        <span>
          Current masked previews:{" "}
          <span className="font-mono text-[#D5DCE6]">
            Client {broker.client_id_masked || "Not set"} · Key{" "}
            {broker.credentials_masked.api_key || "Not set"} · Secret{" "}
            {broker.credentials_masked.api_secret || "Not set"}
          </span>
        </span>
        <a
          href={brokerPortalHref(broker.provider_slug)}
          target="_blank"
          rel="noopener noreferrer"
          className="text-blue-400 underline hover:text-blue-300"
        >
          Open Broker Portal
        </a>
      </div>

      {formError && (
        <p role="alert" className="mb-3 rounded-md bg-rose-950/50 px-3 py-2 text-xs text-rose-200">
          {formError}
        </p>
      )}

      <form onSubmit={handleSubmit} className="grid gap-3 sm:grid-cols-2">
        <div className="space-y-1">
          <label htmlFor="wizard-client-id" className="text-xs text-[#A0A8B8]">
            Client / User ID {isRotation ? "(leave blank to keep)" : ""}
          </label>
          <input
            id="wizard-client-id"
            value={clientId}
            onChange={(e) => setClientId(e.target.value)}
            placeholder={broker.client_id_masked || "Enter client ID"}
            className="w-full rounded-lg border border-[#323846] bg-[#0A0B0D] px-3 py-1.5 font-mono text-xs"
          />
        </div>
        <div className="space-y-1">
          <label htmlFor="wizard-api-key" className="text-xs text-[#A0A8B8]">
            App Key {isRotation ? "(leave blank to keep)" : ""}
          </label>
          <input
            id="wizard-api-key"
            type="password"
            value={apiKey}
            onChange={(e) => setApiKey(e.target.value)}
            placeholder={broker.credentials_masked.api_key || "Paste App Key"}
            className="w-full rounded-lg border border-[#323846] bg-[#0A0B0D] px-3 py-1.5 font-mono text-xs"
          />
        </div>
        <div className="space-y-1">
          <label htmlFor="wizard-api-secret" className="text-xs text-[#A0A8B8]">
            App Secret {isRotation ? "(leave blank to keep)" : ""}
          </label>
          <input
            id="wizard-api-secret"
            type="password"
            value={apiSecret}
            onChange={(e) => setApiSecret(e.target.value)}
            placeholder={broker.credentials_masked.api_secret || "Paste App Secret"}
            className="w-full rounded-lg border border-[#323846] bg-[#0A0B0D] px-3 py-1.5 font-mono text-xs"
          />
        </div>
        <div className="space-y-1">
          <label htmlFor="wizard-totp-seed" className="text-xs text-[#A0A8B8]">
            Authenticator Setup Key (Optional)
          </label>
          <div className="flex gap-2">
            <input
              id="wizard-totp-seed"
              type="password"
              value={totpSeed}
              onChange={(e) => setTotpSeed(e.target.value)}
              placeholder="Base32 authenticator setup key"
              className="w-full rounded-lg border border-[#323846] bg-[#0A0B0D] px-3 py-1.5 font-mono text-xs"
            />
            <button
              type="button"
              onClick={() => onPreviewTotp(totpSeed)}
              className="shrink-0 rounded-lg border border-blue-500/40 bg-blue-950/40 px-2.5 py-1.5 text-xs text-blue-200 hover:bg-blue-900/50"
            >
              Preview Code
            </button>
          </div>
        </div>

        <div className="sm:col-span-2 flex flex-wrap items-center justify-between gap-2 rounded-lg border border-blue-500/30 bg-blue-950/20 px-3 py-2 text-xs">
          <span>
            Live Phone-Code Preview:{" "}
            <strong className="font-mono text-sm tracking-widest text-blue-200">
              {previewCode}
            </strong>
          </span>
          <span className="font-mono text-[#A0A8B8]">Refreshes in {previewRemainingSecs}s</span>
        </div>

        <div className="sm:col-span-2 flex flex-wrap items-end justify-between gap-3 pt-1">
          <div className="space-y-1">
            <label htmlFor="wizard-phone-code" className="text-xs text-[#A0A8B8]">
              Confirm With Your 6-Digit Phone Code
            </label>
            <input
              id="wizard-phone-code"
              value={phoneCode}
              onChange={(e) => setPhoneCode(e.target.value)}
              maxLength={6}
              placeholder="123456"
              className="w-40 rounded-lg border border-[#323846] bg-[#0A0B0D] px-3 py-1.5 font-mono text-xs"
            />
          </div>
          <button
            type="submit"
            className="rounded-lg bg-blue-600 px-4 py-2 text-xs font-semibold text-white hover:bg-blue-500"
          >
            {isRotation ? "Save Rotated Credentials" : "Save Credentials to Vault"}
          </button>
        </div>
      </form>
    </div>
  );
}
