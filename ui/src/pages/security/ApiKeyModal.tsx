import React, { useState } from "react";
import { Check, Copy, Key, X } from "lucide-react";
import { api, ApiProblemError, type CreatedApiKeyDto } from "@/lib/api";
import { TotpCodeInput } from "@/pages/auth/TotpCodeInput";

const READ_SCOPES = [
  { id: "read:overview", label: "Overview & health" },
  { id: "read:metrics", label: "System metrics & alerts" },
  { id: "read:logs", label: "Diagnostic logs" },
  { id: "read:portfolio", label: "Portfolio & trade journal" },
  { id: "read:tax", label: "Tax & ITR reports" },
];

export interface ApiKeyModalProps {
  open: boolean;
  onClose: () => void;
  onCreated: (created: CreatedApiKeyDto) => void;
}

export function ApiKeyModal({ open, onClose, onCreated }: ApiKeyModalProps) {
  const [label, setLabel] = useState("");
  const [selectedScopes, setSelectedScopes] = useState<string[]>(["read:metrics"]);
  const [expiresDays, setExpiresDays] = useState<number>(90);
  const [phoneCode, setPhoneCode] = useState("");
  const [created, setCreated] = useState<CreatedApiKeyDto | null>(null);
  const [copied, setCopied] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  if (!open) return null;

  const toggleScope = (scopeId: string) => {
    setSelectedScopes((prev) =>
      prev.includes(scopeId) ? prev.filter((s) => s !== scopeId) : [...prev, scopeId],
    );
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!label.trim()) {
      setError("Enter a clear label for this automation key.");
      return;
    }
    if (selectedScopes.length === 0) {
      setError("Select at least one read-only permission.");
      return;
    }
    if (phoneCode.length !== 6) {
      setError("Enter the 6-digit code from your phone authenticator app.");
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const res = await api.createApiKey(
        { label: label.trim(), scopes: selectedScopes, expires_in_days: expiresDays },
        phoneCode,
      );
      setCreated(res);
      setPhoneCode("");
      onCreated(res);
    } catch (err) {
      setError(
        err instanceof ApiProblemError
          ? err.detail
          : err instanceof Error
            ? err.message
            : "Could not create read-only key.",
      );
    } finally {
      setBusy(false);
    }
  };

  const handleCopy = async () => {
    if (!created) return;
    try {
      await navigator.clipboard.writeText(created.plaintext_token);
      setCopied(true);
      window.setTimeout(() => setCopied(false), 2000);
    } catch {
      // Ignore clipboard failure
    }
  };

  const resetAndClose = () => {
    setCreated(null);
    setLabel("");
    setPhoneCode("");
    setError(null);
    onClose();
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Create Read-Only Automation Key"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4"
    >
      <div className="w-full max-w-md rounded-xl border border-[#323846] bg-[#0F141C] p-5 text-[#F3F5F8] shadow-2xl">
        <div className="flex items-start justify-between">
          <div className="flex items-center gap-2">
            <Key className="h-4 w-4 text-[#93C5FD]" />
            <h2 className="text-base font-semibold">Create Read-Only Key</h2>
          </div>
          <button
            type="button"
            aria-label="Close API key modal"
            onClick={resetAndClose}
            className="rounded p-1 text-[#A0A8B8] hover:bg-[#1F242E]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>
        <p className="mt-1 text-xs text-[#A0A8B8]">
          Read-only access for monitoring or tax scripts. Cannot change settings, view secrets, or
          submit trades.
        </p>

        {error && (
          <p
            role="alert"
            className="mt-3 rounded-lg border border-rose-500/40 bg-rose-500/15 px-3 py-2 text-xs text-rose-200"
          >
            {error}
          </p>
        )}

        {created ? (
          <div className="mt-4 space-y-3">
            <div className="rounded-lg border border-amber-500/40 bg-amber-500/10 p-3 text-xs text-amber-200">
              Copy this token now. It is shown once only and cannot be recovered later.
            </div>
            <div className="flex items-center justify-between gap-2 rounded-lg border border-[#323846] bg-[#090C11] p-2.5">
              <code className="break-all font-mono text-[11px] text-emerald-300">
                {created.plaintext_token}
              </code>
              <button
                type="button"
                onClick={() => void handleCopy()}
                className="shrink-0 rounded border border-[#323846] px-2 py-1 text-xs text-[#D5DCE6]"
              >
                {copied ? <Check className="h-3.5 w-3.5" /> : <Copy className="h-3.5 w-3.5" />}
              </button>
            </div>
            <button
              type="button"
              onClick={resetAndClose}
              className="w-full rounded-lg bg-[#2563EB] px-4 py-2 text-xs font-semibold text-white"
            >
              Done
            </button>
          </div>
        ) : (
          <form onSubmit={(e) => void handleSubmit(e)} className="mt-4 space-y-3">
            <label className="block text-xs text-[#A0A8B8]">
              Key Label
              <input
                aria-label="New Automation Key Label"
                placeholder="Nightly Tax Backup"
                value={label}
                onChange={(e) => setLabel(e.target.value)}
                className="mt-1 w-full rounded-lg border border-[#323846] bg-[#090C11] px-3 py-2 text-sm text-[#F3F5F8]"
              />
            </label>
            <div className="space-y-1.5">
              <p className="text-xs text-[#A0A8B8]">Allowed Read Permissions</p>
              <div className="grid grid-cols-1 gap-1.5 sm:grid-cols-2">
                {READ_SCOPES.map((s) => (
                  <label
                    key={s.id}
                    className="flex cursor-pointer items-center gap-2 rounded-lg border border-[#232730] bg-[#090C11] px-2.5 py-1.5 text-xs"
                  >
                    <input
                      type="checkbox"
                      checked={selectedScopes.includes(s.id)}
                      onChange={() => toggleScope(s.id)}
                    />
                    <span>{s.label}</span>
                  </label>
                ))}
              </div>
            </div>
            <label className="block text-xs text-[#A0A8B8]">
              Expires After
              <select
                aria-label="API Key Expiry"
                value={expiresDays}
                onChange={(e) => setExpiresDays(Number(e.target.value))}
                className="mt-1 w-full rounded-lg border border-[#323846] bg-[#090C11] px-2.5 py-2 text-xs text-[#F3F5F8]"
              >
                <option value={30}>30 days</option>
                <option value={90}>90 days</option>
                <option value={180}>180 days</option>
                <option value={365}>1 year</option>
              </select>
            </label>
            <TotpCodeInput
              label="Confirm With 6-Digit Phone Code"
              inputAriaLabel="API Key Phone Code"
              value={phoneCode}
              onChange={setPhoneCode}
              disabled={busy}
            />
            <div className="flex justify-end gap-2 pt-1">
              <button
                type="button"
                onClick={resetAndClose}
                className="rounded-lg border border-[#323846] px-3 py-2 text-xs text-[#A0A8B8]"
              >
                Cancel
              </button>
              <button
                type="submit"
                disabled={busy || phoneCode.length !== 6}
                className="rounded-lg bg-[#2563EB] px-4 py-2 text-xs font-semibold text-white hover:bg-[#1D4ED8] disabled:opacity-50"
              >
                {busy ? "Creating..." : "Create Key"}
              </button>
            </div>
          </form>
        )}
      </div>
    </div>
  );
}
