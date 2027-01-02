import React, { useState } from "react";
import { Check, Download, ShieldCheck } from "lucide-react";
import type { VaultSnapshotRunDto } from "@/lib/api";
import { TotpCodeInput } from "@/pages/auth/TotpCodeInput";

export interface VaultSnapshotModalProps {
  mode: "create" | "verify" | null;
  snapshot: VaultSnapshotRunDto | null;
  busy: boolean;
  usbMounted: boolean;
  verifySummary: string | null;
  onCancel: () => void;
  onCreate: (passphrase: string, target: "usb_vault" | "local_staging", phoneCode: string) => void;
  onVerify: (snapshotId: string, passphrase: string) => void;
}

export function VaultSnapshotModal({
  mode,
  snapshot,
  busy,
  usbMounted,
  verifySummary,
  onCancel,
  onCreate,
  onVerify,
}: VaultSnapshotModalProps) {
  const [passphrase, setPassphrase] = useState("");
  const [target, setTarget] = useState<"usb_vault" | "local_staging">(
    usbMounted ? "usb_vault" : "local_staging",
  );
  const [phoneCode, setPhoneCode] = useState("");

  if (!mode) return null;

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (mode === "create") {
      if (passphrase.trim().length < 8 || phoneCode.length !== 6) return;
      onCreate(passphrase, target, phoneCode);
      setPassphrase("");
      setPhoneCode("");
    } else if (mode === "verify" && snapshot) {
      if (!passphrase.trim()) return;
      onVerify(snapshot.snapshot_id, passphrase);
      setPassphrase("");
    }
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label={mode === "create" ? "Create Encrypted Snapshot" : "Verify Encrypted Backup"}
      className="fixed inset-0 z-50 flex items-center justify-center bg-[var(--color-bg-backdrop)] p-4"
    >
      <div className="w-full max-w-md rounded-xl border border-[var(--color-border-strong)] bg-[var(--color-bg-surface)] p-5 text-[var(--color-text-primary)] shadow-2xl">
        <h2 className="flex items-center gap-2 text-base font-semibold">
          {mode === "create" ? (
            <>
              <Download className="h-4 w-4 text-[var(--color-info-text)]" />
              Create Encrypted Vault Snapshot
            </>
          ) : (
            <>
              <ShieldCheck className="h-4 w-4 text-[var(--color-profit-text)]" />
              Verify Backup Integrity in RAM
            </>
          )}
        </h2>
        <p className="mt-1 text-xs text-[var(--color-text-secondary)]">
          {mode === "create"
            ? "Streams encrypted vault backup strictly in RAM, verifies checksum, and keeps the latest 14 snapshots."
            : `Authenticates ${snapshot?.file_name ?? "selected snapshot"} in RAM without writing plaintext to disk.`}
        </p>

        {verifySummary && (
          <div
            role="status"
            className="mt-3 rounded-lg border p-2.5 text-xs"
            style={{
              background: "var(--color-profit-tint)",
              borderColor: "var(--color-profit-border)",
              color: "var(--color-profit-text)",
            }}
          >
            {verifySummary}
          </div>
        )}

        <form onSubmit={handleSubmit} className="mt-4 space-y-3">
          {mode === "create" && (
            <label className="block text-xs text-[var(--color-text-secondary)]">
              Storage Destination
              <select
                aria-label="Storage Destination"
                value={target}
                onChange={(e) => setTarget(e.target.value as "usb_vault" | "local_staging")}
                className="mt-1 w-full rounded-lg border border-[var(--color-border-strong)] bg-[var(--color-bg-canvas)] px-3 py-2 text-xs text-[var(--color-text-primary)]"
              >
                <option value="usb_vault">
                  Encrypted USB Vault {usbMounted ? "(Mounted)" : "(Not Mounted)"}
                </option>
                <option value="local_staging">Local Encrypted Staging</option>
              </select>
            </label>
          )}

          <label className="block text-xs text-[var(--color-text-secondary)]">
            Encryption Passphrase {mode === "create" ? "(8+ characters)" : ""}
            <input
              type="password"
              autoComplete="off"
              aria-label="Snapshot Passphrase"
              value={passphrase}
              onChange={(e) => setPassphrase(e.target.value)}
              placeholder="Enter snapshot encryption passphrase"
              className="mt-1 w-full rounded-lg border border-[var(--color-border-strong)] bg-[var(--color-bg-canvas)] px-3 py-2 text-xs text-[var(--color-text-primary)]"
            />
          </label>

          {mode === "create" && (
            <TotpCodeInput
              label="6-Digit Phone Code"
              inputAriaLabel="Snapshot 6-Digit Code"
              value={phoneCode}
              onChange={setPhoneCode}
              disabled={busy}
            />
          )}

          <div className="flex justify-end gap-2 pt-2">
            <button
              type="button"
              onClick={() => {
                setPassphrase("");
                setPhoneCode("");
                onCancel();
              }}
              className="rounded-lg border border-[var(--color-border-strong)] px-3 py-1.5 text-xs text-[var(--color-text-secondary)]"
            >
              Close
            </button>
            <button
              type="submit"
              disabled={
                busy ||
                (mode === "create"
                  ? passphrase.trim().length < 8 || phoneCode.length !== 6
                  : !passphrase.trim())
              }
              className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--color-paper)] px-4 py-1.5 text-xs font-semibold text-white disabled:opacity-50"
            >
              <Check className="h-3.5 w-3.5" />
              {mode === "create" ? "Create & Verify Snapshot" : "Verify Latest Backup"}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
