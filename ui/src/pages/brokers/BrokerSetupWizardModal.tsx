import React, { useEffect, useState } from "react";
import type { BrokerDescriptorDto, BrokerHubCardDto } from "@/lib/api";
import { TotpCodeInput } from "@/pages/auth/TotpCodeInput";

export interface BrokerSetupWizardModalProps {
  open: boolean;
  broker: BrokerHubCardDto | null;
  allBrokers?: BrokerHubCardDto[];
  descriptors?: BrokerDescriptorDto[];
  staticIp?: string;
  isRotation: boolean;
  previewCode?: string;
  previewRemainingSecs?: number;
  errorMessage?: string | null;
  dryRunMessage?: string | null;
  onSelectBroker?: (slug: string) => void;
  onPreviewTotp: (seed: string) => void;
  onDryRun?: (brokerSlug: string, fields: Record<string, string>) => void;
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

function defaultPortalSteps(slug: string): string[] {
  if (slug === "zerodha") {
    return [
      "Sign in to developers.kite.trade and create a Kite Connect app.",
      "Paste the Callback URL, Postback URL, and Static IPv4 into the app settings.",
      "Enable External Authenticator (2FA) and copy your Base32 setup key.",
      "Verify the live 6-digit phone preview matches your phone app, then save.",
    ];
  }
  if (slug === "fyers") {
    return [
      "Sign in to myapi.fyers.in/dashboard and create a v3 API App.",
      "Paste the Callback URL, Postback URL, and Static IPv4 in app whitelist.",
      "Enable External Authenticator (2FA) and copy your Base32 setup key.",
      "Verify the live 6-digit phone preview matches your phone app, then save.",
    ];
  }
  return [
    "Sign in to web.dhan.co and open My Profile -> Access DhanHQ APIs.",
    "Paste the Callback URL, Postback URL, and Static IPv4 into your whitelist.",
    "Enable External Authenticator (2FA) and copy your Base32 setup key.",
    "Verify the live 6-digit phone preview matches your phone app, then save.",
  ];
}

export function BrokerSetupWizardModal({
  open,
  broker,
  allBrokers = [],
  descriptors = [],
  staticIp = "203.0.113.10",
  isRotation,
  previewCode = "482910",
  previewRemainingSecs = 22,
  errorMessage = null,
  dryRunMessage = null,
  onSelectBroker,
  onPreviewTotp,
  onDryRun,
  onSave,
  onClose,
}: BrokerSetupWizardModalProps) {
  const [clientId, setClientId] = useState("");
  const [sebiAlgoId, setSebiAlgoId] = useState("");
  const [apiKey, setApiKey] = useState("");
  const [apiSecret, setApiSecret] = useState("");
  const [loginPin, setLoginPin] = useState("");
  const [totpSeed, setTotpSeed] = useState("");
  const [phoneCode, setPhoneCode] = useState("");
  const [formError, setFormError] = useState<string | null>(null);
  const [copiedKey, setCopiedKey] = useState<string | null>(null);
  const [tickSecs, setTickSecs] = useState<number>(previewRemainingSecs);

  useEffect(() => {
    setTickSecs(previewRemainingSecs);
  }, [previewRemainingSecs]);

  useEffect(() => {
    if (!open) return;
    const id = window.setInterval(() => {
      setTickSecs((prev) => (prev <= 1 ? 30 : prev - 1));
    }, 1000);
    return () => window.clearInterval(id);
  }, [open]);

  if (!open || !broker) return null;

  const desc = descriptors.find((d) => d.slug === broker.provider_slug);
  const origin =
    typeof window !== "undefined" && window.location?.origin
      ? window.location.origin
      : "https://app.truefill.local";
  const callbackUrl = (
    desc?.redirect_uri_template ?? `{origin}/api/v1/brokers/oauth/callback/${broker.provider_slug}`
  ).replace("{origin}", origin);
  const postbackUrl = (
    desc?.postback_uri_template ?? `{origin}/api/v1/webhooks/oms/${broker.provider_slug}`
  ).replace("{origin}", origin);
  const steps =
    desc?.portal_steps && desc.portal_steps.length > 0
      ? desc.portal_steps
      : defaultPortalSteps(broker.provider_slug);

  const collectFields = (): Record<string, string> => {
    const fields: Record<string, string> = {};
    if (clientId.trim()) fields.client_id = clientId.trim();
    if (sebiAlgoId.trim()) fields.sebi_algo_id = sebiAlgoId.trim();
    if (apiKey.trim()) fields.api_key = apiKey.trim();
    if (apiSecret.trim()) fields.api_secret = apiSecret.trim();
    if (loginPin.trim()) fields.login_pin = loginPin.trim();
    if (totpSeed.trim()) fields.totp_seed = totpSeed.trim();
    return fields;
  };

  const handleCopy = async (label: string, val: string) => {
    try {
      await navigator.clipboard.writeText(val);
    } catch {
      // Clipboard may be unavailable in headless tests
    }
    setCopiedKey(label);
    window.setTimeout(() => setCopiedKey(null), 1500);
  };

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (phoneCode.trim().length !== 6) {
      setFormError("Enter your 6-digit phone code to save broker credentials.");
      return;
    }
    const fields = collectFields();
    if (Object.keys(fields).length === 0) {
      setFormError("Enter at least one credential field to update.");
      return;
    }
    setFormError(null);
    onSave(broker.provider_slug, fields, isRotation, phoneCode.trim());
    setClientId("");
    setSebiAlgoId("");
    setApiKey("");
    setApiSecret("");
    setLoginPin("");
    setTotpSeed("");
    setPhoneCode("");
  };

  const spacedPreview =
    previewCode.length === 6 ? `${previewCode.slice(0, 3)} ${previewCode.slice(3)}` : previewCode;
  const displayError = formError ?? errorMessage;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center overflow-y-auto bg-[#050609]/80 p-4 backdrop-blur-xs">
      <div
        role="dialog"
        aria-label={`${isRotation ? "Rotate" : "Setup"} ${broker.display_name} Credentials`}
        className="my-auto w-full max-w-5xl rounded-xl border border-[#323846] bg-[#121418] p-5 text-[#F3F5F8] shadow-2xl"
      >
        <div className="mb-4 flex flex-wrap items-start justify-between gap-2 border-b border-[#232730] pb-3">
          <div>
            <div className="flex flex-wrap items-center gap-2">
              <h3 className="text-base font-semibold">
                {isRotation ? "Rotate Broker Credentials" : "Add & Configure Broker Credentials"} —{" "}
                {broker.display_name}
              </h3>
              <span className="rounded-full border border-[#3B82F6]/40 bg-[#1D4ED8]/15 px-2 py-0.5 font-mono text-[10px] font-semibold text-[#93C5FD]">
                WRITE-ONLY ENCRYPTED VAULT
              </span>
            </div>
            <p className="mt-0.5 text-xs text-[#A0A8B8]">
              Write-only save: existing keys are never shown back.{" "}
              {isRotation
                ? "Leave any field blank to keep its current saved value untouched."
                : "Enter your broker developer keys here and seal them straight into your local Encrypted Vault."}
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded-md border border-[#323846] px-2.5 py-1 text-xs text-[#A0A8B8] hover:bg-[#1F242E] hover:text-white"
          >
            Back to Broker Hub
          </button>
        </div>

        {/* 3-Step Stepper */}
        <div className="mb-4 grid gap-2 rounded-lg border border-[#232730] bg-[#0E1014] p-2.5 text-[11px] sm:grid-cols-3">
          <div className="flex items-center gap-2">
            <span className="flex h-5 w-5 items-center justify-center rounded-full bg-[#10B981]/20 font-mono text-[10px] font-bold text-[#6EE7B7]">
              1
            </span>
            <span className="font-medium text-[#F3F5F8]">Portal Setup &amp; Redirect URL</span>
          </div>
          <div className="flex items-center gap-2">
            <span className="flex h-5 w-5 items-center justify-center rounded-full bg-[#1D4ED8]/30 font-mono text-[10px] font-bold text-[#93C5FD]">
              2
            </span>
            <span className="font-medium text-[#93C5FD]">Save Encrypted Credentials</span>
          </div>
          <div className="flex items-center gap-2">
            <span className="flex h-5 w-5 items-center justify-center rounded-full bg-[#232730] font-mono text-[10px] font-bold text-[#A0A8B8]">
              3
            </span>
            <span className="text-[#A0A8B8]">Verify Login, IP &amp; Capabilities</span>
          </div>
        </div>

        {/* Broker Switcher Tabs */}
        {allBrokers.length > 0 && onSelectBroker && (
          <div className="mb-4 flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap gap-1.5">
              {allBrokers.map((b) => (
                <button
                  key={b.provider_slug}
                  type="button"
                  onClick={() => onSelectBroker(b.provider_slug)}
                  className={`rounded-lg border px-3 py-1.5 text-xs font-medium ${
                    b.provider_slug === broker.provider_slug
                      ? "border-[#3B82F6] bg-[#1D4ED8]/20 text-[#93C5FD]"
                      : "border-[#232730] bg-[#0E1014] text-[#A0A8B8] hover:border-[#323846]"
                  }`}
                >
                  {b.display_name} · {b.role_badge}
                </button>
              ))}
            </div>
            <span className="rounded-full border border-[#10B981]/35 bg-[#10B981]/10 px-2.5 py-0.5 font-mono text-[10px] font-semibold text-[#6EE7B7]">
              LOCKED SEGMENT: {broker.role_badge.toUpperCase()}
            </span>
          </div>
        )}

        <div className="grid gap-4 lg:grid-cols-12">
          {/* Left Panel: Copyable Developer Portal Checklist */}
          <div className="space-y-3 rounded-xl border border-[#232730] bg-[#0E1014] p-4 lg:col-span-5">
            <div className="flex items-center justify-between">
              <h4 className="text-xs font-semibold">1. {broker.display_name} Developer Portal Checklist</h4>
              <span className="rounded-full border border-[#3B82F6]/35 bg-[#1D4ED8]/15 px-2 py-0.5 font-mono text-[10px] text-[#93C5FD]">
                COPYABLE
              </span>
            </div>

            <div className="space-y-2 text-[11px]">
              <div className="rounded-lg border border-[#232730] bg-[#121418] p-2.5">
                <div className="mb-1 flex items-center justify-between text-[#A0A8B8]">
                  <span>CALLBACK REDIRECT URL</span>
                  <button
                    type="button"
                    onClick={() => void handleCopy("cb", callbackUrl)}
                    className="rounded border border-[#3B82F6]/40 px-2 py-0.5 text-[10px] font-semibold text-[#93C5FD] hover:bg-[#1D4ED8]/20"
                  >
                    {copiedKey === "cb" ? "Copied" : "Copy URL"}
                  </button>
                </div>
                <div className="break-all font-mono text-[11px] text-[#93C5FD]">{callbackUrl}</div>
              </div>

              <div className="rounded-lg border border-[#232730] bg-[#121418] p-2.5">
                <div className="mb-1 flex items-center justify-between text-[#A0A8B8]">
                  <span>POSTBACK / ORDER UPDATE URL</span>
                  <button
                    type="button"
                    onClick={() => void handleCopy("pb", postbackUrl)}
                    className="rounded border border-[#3B82F6]/40 px-2 py-0.5 text-[10px] font-semibold text-[#93C5FD] hover:bg-[#1D4ED8]/20"
                  >
                    {copiedKey === "pb" ? "Copied" : "Copy URL"}
                  </button>
                </div>
                <div className="break-all font-mono text-[11px] text-[#D5DCE6]">{postbackUrl}</div>
              </div>

              <div className="rounded-lg border border-[#10B981]/35 bg-[#10B981]/10 p-2.5">
                <div className="mb-1 flex items-center justify-between text-[#6EE7B7]">
                  <span>YOUR SEBI WHITELISTED STATIC IP</span>
                  <button
                    type="button"
                    onClick={() => void handleCopy("ip", staticIp)}
                    className="rounded border border-[#10B981]/45 px-2 py-0.5 text-[10px] font-semibold text-[#6EE7B7] hover:bg-[#10B981]/20"
                  >
                    {copiedKey === "ip" ? "Copied" : "Copy IP"}
                  </button>
                </div>
                <div className="font-mono text-xs font-semibold text-[#F3F5F8]">{staticIp}</div>
              </div>
            </div>

            <div className="space-y-1.5 pt-1 text-xs">
              <div className="font-semibold text-[#D5DCE6]">Quick Portal Steps</div>
              <ol className="list-decimal space-y-1 pl-4 text-[11px] text-[#A0A8B8]">
                {steps.map((s) => (
                  <li key={s}>{s}</li>
                ))}
              </ol>
              <a
                href={brokerPortalHref(broker.provider_slug)}
                target="_blank"
                rel="noopener noreferrer"
                className="inline-block pt-1 text-[11px] font-medium text-[#93C5FD] underline hover:text-blue-200"
              >
                Open {broker.display_name} Developer Portal
              </a>
            </div>
          </div>

          {/* Right Panel: Write-Only Vault Form */}
          <form
            onSubmit={handleSubmit}
            className="space-y-3 rounded-xl border border-[#232730] bg-[#0E1014] p-4 lg:col-span-7"
          >
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h4 className="text-xs font-semibold">
                2. Seal Credentials Into Encrypted Vault — {broker.display_name}
              </h4>
              <span className="rounded-full border border-[#10B981]/35 bg-[#10B981]/10 px-2 py-0.5 font-mono text-[10px] text-[#6EE7B7]">
                ZERO-READ VAULT
              </span>
            </div>

            <div className="rounded-md border border-[#232730] bg-[#121418] px-3 py-1.5 text-[11px] text-[#A0A8B8]">
              Current masked previews:{" "}
              <span className="font-mono text-[#D5DCE6]">
                Client {broker.client_id_masked || "Not set"} · Key{" "}
                {broker.credentials_masked.api_key || "Not set"} · Secret{" "}
                {broker.credentials_masked.api_secret || "Not set"}
              </span>
            </div>

            {displayError && (
              <p
                role="alert"
                className="rounded-md bg-[#BE123C]/20 px-3 py-2 text-xs text-[#FDA4AF]"
              >
                {displayError}
              </p>
            )}
            {dryRunMessage && (
              <p
                role="status"
                className="rounded-md bg-[#10B981]/15 px-3 py-2 text-xs text-[#6EE7B7]"
              >
                {dryRunMessage}
              </p>
            )}

            <div className="grid gap-3 sm:grid-cols-2">
              <div className="space-y-1">
                <label htmlFor="wizard-client-id" className="text-[11px] text-[#A0A8B8]">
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
                <label htmlFor="wizard-algo-id" className="text-[11px] text-[#A0A8B8]">
                  SEBI Registered Algo ID (Optional)
                </label>
                <input
                  id="wizard-algo-id"
                  value={sebiAlgoId}
                  onChange={(e) => setSebiAlgoId(e.target.value)}
                  placeholder={broker.sebi_algo_id || "TF-SEBI-2026-01"}
                  className="w-full rounded-lg border border-[#323846] bg-[#0A0B0D] px-3 py-1.5 font-mono text-xs"
                />
              </div>
              <div className="space-y-1">
                <label htmlFor="wizard-api-key" className="text-[11px] text-[#A0A8B8]">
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
                <label htmlFor="wizard-api-secret" className="text-[11px] text-[#A0A8B8]">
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
                <label htmlFor="wizard-login-pin" className="text-[11px] text-[#A0A8B8]">
                  Broker Login PIN / Password (Optional)
                </label>
                <input
                  id="wizard-login-pin"
                  type="password"
                  value={loginPin}
                  onChange={(e) => setLoginPin(e.target.value)}
                  placeholder="Vault-only optional PIN"
                  className="w-full rounded-lg border border-[#323846] bg-[#0A0B0D] px-3 py-1.5 font-mono text-xs"
                />
              </div>
              <div className="space-y-1">
                <label htmlFor="wizard-totp-seed" className="text-[11px] text-[#A0A8B8]">
                  Authenticator Setup Key (Optional)
                </label>
                <div className="flex gap-1.5">
                  <input
                    id="wizard-totp-seed"
                    type="password"
                    value={totpSeed}
                    onChange={(e) => setTotpSeed(e.target.value)}
                    placeholder="Base32 setup key"
                    className="w-full rounded-lg border border-[#323846] bg-[#0A0B0D] px-3 py-1.5 font-mono text-xs"
                  />
                  <button
                    type="button"
                    onClick={() => onPreviewTotp(totpSeed)}
                    className="shrink-0 rounded-lg border border-[#3B82F6]/45 bg-[#1D4ED8]/20 px-2.5 py-1.5 text-[11px] font-medium text-[#93C5FD] hover:bg-[#1D4ED8]/30"
                  >
                    Preview Code
                  </button>
                </div>
              </div>
            </div>

            {/* Live Authenticator Key Preview */}
            <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-[#10B981]/35 bg-[#10B981]/10 px-3 py-2 text-xs">
              <div>
                <div className="font-semibold text-[#6EE7B7]">
                  Live Phone-Code Preview (Verify Before Saving)
                </div>
                <div className="text-[11px] text-[#A0A8B8]">
                  Confirm this matches your phone authenticator app for 08:30 IST auto-login.
                </div>
              </div>
              <div className="flex items-center gap-2">
                <strong className="font-mono text-lg tracking-widest text-[#F3F5F8] tabular-nums">
                  {spacedPreview}
                </strong>
                <span className="rounded-full border border-[#10B981]/40 bg-[#10B981]/15 px-2 py-0.5 font-mono text-[10px] text-[#6EE7B7]">
                  Refreshes in {tickSecs}s
                </span>
              </div>
            </div>

            <TotpCodeInput
              id="wizard-phone-code"
              value={phoneCode}
              onChange={setPhoneCode}
              label="Operator Security Approval — TrueFill 6-Digit Phone Code"
              inputAriaLabel="Confirm With Your 6-Digit Phone Code"
            />

            <div className="flex flex-wrap items-center justify-end gap-2 border-t border-[#232730] pt-3">
              {onDryRun && (
                <button
                  type="button"
                  onClick={() => onDryRun(broker.provider_slug, collectFields())}
                  className="rounded-lg border border-[#323846] px-3.5 py-2 text-xs font-medium text-[#D5DCE6] hover:bg-[#1F242E]"
                >
                  Test Login (Dry Run)
                </button>
              )}
              <button
                type="submit"
                className="rounded-lg bg-[#1D4ED8] px-4 py-2 text-xs font-semibold text-white hover:bg-[#3B82F6]"
              >
                {isRotation ? "Save Rotated Credentials" : "Save Credentials to Vault"}
              </button>
            </div>
          </form>
        </div>

        <div className="mt-4 rounded-lg border border-[#10B981]/30 bg-[#10B981]/10 px-3.5 py-2 text-[11px] text-[#6EE7B7]">
          <strong>Zero-Knowledge Vault Guarantee:</strong> Your App Secret, Login PIN, and
          Authenticator Setup Key are sealed directly into your local Encrypted Vault, wiped from
          RAM immediately, and never saved in PostgreSQL, browser storage, or log files.
        </div>
      </div>
    </div>
  );
}
