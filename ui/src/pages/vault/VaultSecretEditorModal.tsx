import React, { useEffect, useState } from "react";
import { Check, Lock } from "lucide-react";
import type { VaultCatalogItemDto } from "@/lib/api";
import { TotpCodeInput } from "@/pages/auth/TotpCodeInput";

interface DomainFieldSpec {
  key: string;
  label: string;
  isSecret: boolean;
  isMeta?: boolean;
  placeholder: string;
}

function fieldsForSecret(secretId: string, domain: string): DomainFieldSpec[] {
  if (secretId === "alert_telegram") {
    return [
      { key: "bot_token", label: "New Telegram Bot Token", isSecret: true, placeholder: "Paste replacement bot token" },
      { key: "chat_id", label: "Operator Chat ID (Non-Secret)", isSecret: false, isMeta: true, placeholder: "e.g. 549182041" },
    ];
  }
  if (secretId === "alert_smtp") {
    return [
      { key: "smtp_host", label: "SMTP Server Host (Non-Secret)", isSecret: false, isMeta: true, placeholder: "smtp.example.com" },
      { key: "username", label: "SMTP Username", isSecret: true, placeholder: "Leave blank to keep existing" },
      { key: "password", label: "New SMTP Password", isSecret: true, placeholder: "Leave blank to keep existing" },
    ];
  }
  if (domain === "broker") {
    return [
      { key: "client_id", label: "Broker Client ID", isSecret: true, placeholder: "Leave blank to keep existing" },
      { key: "api_key", label: "New API Key", isSecret: true, placeholder: "Leave blank to keep existing" },
      { key: "api_secret", label: "New API Secret", isSecret: true, placeholder: "Leave blank to keep existing" },
    ];
  }
  if (domain === "backup") {
    return [
      { key: "passphrase", label: "New Backup Encryption Passphrase", isSecret: true, placeholder: "Paste strong replacement passphrase" },
    ];
  }
  return [
    { key: "key", label: "New Signing / Master Key", isSecret: true, placeholder: "Paste replacement key material" },
  ];
}

export interface VaultSecretEditorModalProps {
  secret: VaultCatalogItemDto | null;
  busy: boolean;
  onCancel: () => void;
  onTest: (secretId: string) => void;
  onSave: (
    secretId: string,
    fields: Record<string, string>,
    nonSecretMeta: Record<string, string>,
    phoneCode: string,
  ) => void;
}

export function VaultSecretEditorModal({
  secret,
  busy,
  onCancel,
  onTest,
  onSave,
}: VaultSecretEditorModalProps) {
  const [values, setValues] = useState<Record<string, string>>({});
  const [totpCode, setTotpCode] = useState("");
  const [validationError, setValidationError] = useState<string | null>(null);

  useEffect(() => {
    if (!secret) {
      setValues({});
      setTotpCode("");
      setValidationError(null);
      return;
    }
    setValues({ ...(secret.non_secret_meta ?? {}) });
    setTotpCode("");
    setValidationError(null);
  }, [secret]);

  if (!secret) return null;
  const specs = fieldsForSecret(secret.secret_id, secret.domain);

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    const secretFields: Record<string, string> = {};
    const metaFields: Record<string, string> = {};
    for (const f of specs) {
      const val = (values[f.key] ?? "").trim();
      if (!val) continue;
      if (f.isMeta) metaFields[f.key] = val;
      else secretFields[f.key] = val;
    }
    if (Object.keys(secretFields).length === 0 && Object.keys(metaFields).length === 0) {
      setValidationError("Enter at least one replacement value to save.");
      return;
    }
    if (totpCode.length !== 6) {
      setValidationError("Enter your 6-digit phone code to confirm secret updates.");
      return;
    }
    setValidationError(null);
    onSave(secret.secret_id, secretFields, metaFields, totpCode);
    setValues({});
    setTotpCode("");
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Write-Only Secret Editor"
      className="fixed inset-0 z-50 flex items-center justify-center bg-[var(--color-bg-backdrop)] p-4"
    >
      <div className="w-full max-w-xl rounded-xl border border-[var(--color-border-focus)] bg-[var(--color-bg-surface)] p-5 text-[var(--color-text-primary)] shadow-2xl">
        <div className="flex items-start justify-between gap-2">
          <div>
            <h2 className="flex items-center gap-2 text-base font-semibold">
              <Lock className="h-4 w-4 text-[var(--color-info-text)]" />
              Update Secret — {secret.display_name}
            </h2>
            <p className="mt-0.5 text-xs text-[var(--color-text-secondary)]">
              Write-only update · Previous version is preserved for safe rollback.
            </p>
          </div>
          <span
            className="shrink-0 rounded-full border px-2 py-0.5 text-[10px] font-semibold"
            style={{
              background: "var(--color-info-tint)",
              borderColor: "var(--color-info-border)",
              color: "var(--color-info-text)",
            }}
          >
            PHONE CODE REQUIRED
          </span>
        </div>

        <div className="mt-4 flex items-center justify-between rounded-lg bg-[var(--color-bg-elevated)] px-3 py-2 text-xs">
          <span className="text-[var(--color-text-secondary)]">Current Stored Fingerprint</span>
          <span className="font-mono font-semibold text-[var(--color-text-primary)]">
            {secret.is_configured ? secret.masked_preview : "Not Configured"} (v{secret.kv_version})
          </span>
        </div>

        {validationError && (
          <p
            role="alert"
            className="mt-3 rounded-lg border px-3 py-2 text-xs"
            style={{
              background: "var(--color-loss-tint)",
              borderColor: "var(--color-loss-border)",
              color: "var(--color-loss-text)",
            }}
          >
            {validationError}
          </p>
        )}

        <form onSubmit={handleSubmit} className="mt-4 space-y-3">
          {specs.map((f) => (
            <label key={f.key} className="block text-xs text-[var(--color-text-secondary)]">
              {f.label}
              <div className="mt-1 flex items-center gap-2 rounded-lg border border-[var(--color-border-strong)] bg-[var(--color-bg-canvas)] px-3 py-2">
                <input
                  aria-label={f.label}
                  type={f.isSecret ? "password" : "text"}
                  autoComplete="off"
                  value={values[f.key] ?? ""}
                  onChange={(e) => setValues((prev) => ({ ...prev, [f.key]: e.target.value }))}
                  placeholder={f.placeholder}
                  className="w-full bg-transparent text-xs text-[var(--color-text-primary)] outline-none"
                />
                {f.isSecret && (
                  <span className="shrink-0 rounded bg-[var(--color-bg-elevated)] px-1.5 py-0.5 font-mono text-[10px] text-[var(--color-text-muted)]">
                    WRITE-ONLY
                  </span>
                )}
              </div>
            </label>
          ))}

          <div className="pt-1">
            <TotpCodeInput
              label="TrueFill 6-Digit Phone Code"
              inputAriaLabel="6-Digit Phone Code"
              value={totpCode}
              onChange={setTotpCode}
              disabled={busy}
            />
          </div>

          <div className="flex flex-wrap items-center justify-between gap-2 pt-2">
            <button
              type="button"
              onClick={() => onTest(secret.secret_id)}
              disabled={busy}
              className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--color-border-strong)] bg-[var(--color-bg-elevated)] px-3 py-2 text-xs text-[var(--color-text-primary)]"
            >
              <Check className="h-3.5 w-3.5" />
              Run Safe Check
            </button>
            <div className="flex gap-2">
              <button
                type="button"
                onClick={() => {
                  setValues({});
                  setTotpCode("");
                  onCancel();
                }}
                className="rounded-lg border border-[var(--color-border-strong)] px-3 py-2 text-xs text-[var(--color-text-secondary)]"
              >
                Cancel
              </button>
              <button
                type="submit"
                disabled={busy}
                className="rounded-lg bg-[var(--color-paper)] px-4 py-2 text-xs font-semibold text-white hover:bg-[var(--color-paper-bright)] disabled:opacity-50"
              >
                Seal New Version (v{secret.kv_version + 1})
              </button>
            </div>
          </div>
        </form>
      </div>
    </div>
  );
}
