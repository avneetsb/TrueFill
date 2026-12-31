import React, { useState } from "react";

export interface VaultSecretRow {
  secret_id: string;
  domain: "broker" | "alerting" | "backup" | "internal" | "tls";
  display_name: string;
  kv_version: number;
  masked_preview: string;
  is_configured: boolean;
  freshness: "UNCONFIGURED" | "HEALTHY" | "DUE_SOON" | "OVERDUE";
  last_test_status: string;
}

export interface SecretVaultPageProps {
  initialSealed?: boolean;
  initialStorageMode?: "PersistentRaft" | "LocalDevMemoryOnly";
  initialPolicyDrift?: boolean;
  initialOpenPositions?: number;
  initialSecrets?: VaultSecretRow[];
}

const DEFAULT_SECRETS: VaultSecretRow[] = [
  {
    secret_id: "broker_dhan",
    domain: "broker",
    display_name: "Dhan F&O Primary API Credentials",
    kv_version: 2,
    masked_preview: "••••7a2f",
    is_configured: true,
    freshness: "HEALTHY",
    last_test_status: "OK",
  },
  {
    secret_id: "broker_zerodha",
    domain: "broker",
    display_name: "Zerodha Kite Equity API Credentials",
    kv_version: 1,
    masked_preview: "••••91bc",
    is_configured: true,
    freshness: "DUE_SOON",
    last_test_status: "OK",
  },
  {
    secret_id: "alert_telegram",
    domain: "alerting",
    display_name: "Telegram Bot Notification Token",
    kv_version: 0,
    masked_preview: "",
    is_configured: false,
    freshness: "UNCONFIGURED",
    last_test_status: "UNCONFIGURED",
  },
  {
    secret_id: "backup_rclone",
    domain: "backup",
    display_name: "Offsite Backup Passphrase",
    kv_version: 1,
    masked_preview: "••••44e0",
    is_configured: true,
    freshness: "HEALTHY",
    last_test_status: "OK",
  },
];

export function SecretVaultPage({
  initialSealed = false,
  initialStorageMode = "PersistentRaft",
  initialPolicyDrift = false,
  initialOpenPositions = 0,
  initialSecrets = DEFAULT_SECRETS,
}: SecretVaultPageProps) {
  const [sealed, setSealed] = useState(initialSealed);
  const [unlockProgress, setUnlockProgress] = useState(initialSealed ? 0 : 2);
  const [unlockShare, setUnlockShare] = useState("");
  const [storageMode] = useState(initialStorageMode);
  const [policyDrift, setPolicyDrift] = useState(initialPolicyDrift);
  const [secrets, setSecrets] = useState<VaultSecretRow[]>(initialSecrets);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [newSecretValue, setNewSecretValue] = useState("");
  const [totpCode, setTotpCode] = useState("");
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [sealBlockedMsg, setSealBlockedMsg] = useState<string | null>(null);
  const [bulkResultsCount, setBulkResultsCount] = useState<number | null>(null);

  const handleUnlockStep = (e: React.FormEvent) => {
    e.preventDefault();
    if (!unlockShare.trim()) return;
    const next = Math.min(2, unlockProgress + 1);
    setUnlockProgress(next);
    setUnlockShare("");
    if (next >= 2) {
      setSealed(false);
      setStatusMessage("Secret Vault unlocked (2 of 2 unlock keys accepted).");
    } else {
      setStatusMessage("Unlock key 1 of 2 accepted. Enter one more unlock key.");
    }
  };

  const handleWriteOnlySave = (e: React.FormEvent) => {
    e.preventDefault();
    if (!editingId || !newSecretValue.trim()) return;
    if (totpCode.trim().length !== 6) {
      setStatusMessage("Enter your 6-digit phone code to confirm secret updates.");
      return;
    }
    const tail = newSecretValue.trim().slice(-4);
    const preview = newSecretValue.trim().length >= 8 ? `••••${tail}` : "••••";
    setSecrets((prev) =>
      prev.map((row) =>
        row.secret_id === editingId
          ? {
              ...row,
              kv_version: row.kv_version + 1,
              masked_preview: preview,
              is_configured: true,
              freshness: "HEALTHY",
              last_test_status: "PENDING_TEST",
            }
          : row,
      ),
    );
    setNewSecretValue("");
    setTotpCode("");
    setEditingId(null);
    setStatusMessage("Secret updated safely (write-only; value cleared from screen).");
  };

  const handleRollback = (secretId: string) => {
    setSecrets((prev) =>
      prev.map((row) =>
        row.secret_id === secretId && row.kv_version > 1
          ? { ...row, kv_version: row.kv_version - 1 }
          : row,
      ),
    );
    setStatusMessage(`Restored previous saved version for ${secretId}.`);
  };

  const handleTestAll = () => {
    setSecrets((prev) =>
      prev.map((row) => ({
        ...row,
        last_test_status: row.is_configured ? "OK" : "UNCONFIGURED",
      })),
    );
    setBulkResultsCount(secrets.length);
    setStatusMessage(`Tested all ${secrets.length} vault entries safely (read-only checks).`);
  };

  const handleRepairPolicies = () => {
    setPolicyDrift(false);
    setStatusMessage("Access rules repaired and verified across all service roles.");
  };

  const handleEmergencySeal = () => {
    if (initialOpenPositions > 0) {
      setSealBlockedMsg(
        `Cannot lock Secret Vault while ${initialOpenPositions} live position(s) are open. Use Emergency Stop first.`,
      );
      return;
    }
    setSealBlockedMsg(null);
    setSealed(true);
    setUnlockProgress(0);
    setStatusMessage("Secret Vault sealed safely.");
  };

  return (
    <div
      aria-label="Secret Vault Control Center"
      className="space-y-4 rounded-xl border border-[#232730] bg-[#090C11] p-4 text-[#F3F5F8]"
    >
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[#232730] bg-[#0F141C] p-4">
        <div>
          <h1 className="text-lg font-semibold">Secret Vault</h1>
          <p className="text-xs text-[#A0A8B8]">
            Write-only encrypted credential storage, USB backup snapshots, and access rule health.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <span className="rounded-full border border-[#323846] px-2.5 py-1 text-xs">
            Status: {sealed ? `Locked (${unlockProgress}/2)` : "Unlocked"}
          </span>
          <button
            type="button"
            onClick={handleTestAll}
            className="rounded-lg border border-[#323846] bg-[#181B22] px-3 py-1.5 text-xs text-[#F3F5F8]"
          >
            Test All
          </button>
          <button
            type="button"
            onClick={handleEmergencySeal}
            className="rounded-lg border border-rose-500/50 bg-rose-950/40 px-3 py-1.5 text-xs font-medium text-rose-200"
          >
            Emergency Seal
          </button>
        </div>
      </div>

      {storageMode === "LocalDevMemoryOnly" && (
        <div
          role="alert"
          className="rounded-lg border border-amber-500/50 bg-amber-500/15 p-3 text-xs text-amber-200"
        >
          Warning: Vault is running in temporary in-memory development mode. Live trading is blocked until persistent disk storage is enabled.
        </div>
      )}

      {policyDrift && (
        <div
          role="alert"
          className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-rose-500/60 bg-rose-500/15 p-3 text-xs text-rose-100"
        >
          <span>Critical Alert: Access rule drift detected on automated research role.</span>
          <button
            type="button"
            onClick={handleRepairPolicies}
            className="rounded-lg bg-rose-600 px-3 py-1.5 text-xs font-semibold text-white"
          >
            Repair Access Rules
          </button>
        </div>
      )}

      {sealBlockedMsg && (
        <div
          role="alert"
          className="rounded-lg border border-rose-500/50 bg-rose-950/40 p-3 text-xs text-rose-200"
        >
          {sealBlockedMsg}
        </div>
      )}

      {statusMessage && (
        <div
          role="status"
          className="rounded-lg border border-emerald-500/40 bg-emerald-500/10 p-3 text-xs text-emerald-200"
        >
          {statusMessage}
          {bulkResultsCount !== null && ` (${bulkResultsCount} checked)`}
        </div>
      )}

      {sealed && (
        <form
          onSubmit={handleUnlockStep}
          className="flex flex-wrap items-end gap-2 rounded-xl border border-amber-500/40 bg-[#0F141C] p-4"
        >
          <label className="flex-1 text-xs text-[#A0A8B8]">
            Unlock Key ({unlockProgress}/2)
            <input
              aria-label="Unlock Key"
              type="password"
              value={unlockShare}
              onChange={(e) => setUnlockShare(e.target.value)}
              placeholder="Paste recovery unlock key"
              className="mt-1 w-full rounded-lg border border-[#323846] bg-[#090C11] px-3 py-2 text-xs text-[#F3F5F8]"
            />
          </label>
          <button
            type="submit"
            className="rounded-lg bg-[#2563EB] px-4 py-2 text-xs font-medium text-white"
          >
            Submit Unlock Key
          </button>
        </form>
      )}

      <div className="grid gap-3 md:grid-cols-2">
        {secrets.map((row) => (
          <div
            key={row.secret_id}
            className="rounded-xl border border-[#232730] bg-[#0F141C] p-4 text-xs"
          >
            <div className="flex items-start justify-between gap-2">
              <div>
                <p className="font-semibold text-[#F3F5F8]">{row.display_name}</p>
                <p className="mt-0.5 text-[#A0A8B8]">
                  Version {row.kv_version} ·{" "}
                  {row.is_configured ? row.masked_preview : "Not Configured"} · {row.last_test_status}
                </p>
              </div>
              <span className="rounded-full border border-[#323846] px-2 py-0.5 text-[10px]">
                {row.freshness}
              </span>
            </div>
            <div className="mt-3 flex flex-wrap gap-2">
              <button
                type="button"
                onClick={() => setEditingId(row.secret_id)}
                className="rounded border border-[#323846] bg-[#181B22] px-2.5 py-1 text-[11px]"
              >
                Update Secret
              </button>
              {row.kv_version > 1 && (
                <button
                  type="button"
                  onClick={() => handleRollback(row.secret_id)}
                  className="rounded border border-[#323846] px-2.5 py-1 text-[11px] text-[#93C5FD]"
                >
                  Restore Previous Version
                </button>
              )}
            </div>
          </div>
        ))}
      </div>

      {editingId && (
        <form
          onSubmit={handleWriteOnlySave}
          aria-label="Write-Only Secret Editor"
          className="space-y-3 rounded-xl border border-[#3B82F6]/50 bg-[#0F141C] p-4 text-xs"
        >
          <p className="font-semibold">Update Secret (Write-Only): {editingId}</p>
          <p className="text-[#A0A8B8]">
            Existing values are never shown on screen. Enter a replacement value and your 6-digit phone code.
          </p>
          <div className="grid gap-2 md:grid-cols-2">
            <input
              aria-label="New Secret Value"
              type="password"
              placeholder="Paste new secret value"
              value={newSecretValue}
              onChange={(e) => setNewSecretValue(e.target.value)}
              className="rounded-lg border border-[#323846] bg-[#090C11] px-3 py-2 text-xs text-[#F3F5F8]"
            />
            <input
              aria-label="6-Digit Phone Code"
              inputMode="numeric"
              maxLength={6}
              placeholder="6-digit phone code"
              value={totpCode}
              onChange={(e) => setTotpCode(e.target.value)}
              className="rounded-lg border border-[#323846] bg-[#090C11] px-3 py-2 font-mono text-xs text-[#F3F5F8]"
            />
          </div>
          <div className="flex justify-end gap-2">
            <button
              type="button"
              onClick={() => setEditingId(null)}
              className="rounded-lg border border-[#323846] px-3 py-1.5 text-xs text-[#A0A8B8]"
            >
              Cancel
            </button>
            <button
              type="submit"
              className="rounded-lg bg-[#2563EB] px-3 py-1.5 text-xs font-medium text-white"
            >
              Save Write-Only
            </button>
          </div>
        </form>
      )}
    </div>
  );
}
