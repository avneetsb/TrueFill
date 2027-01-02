import React, { useRef, useState } from "react";
import { Check, Download, KeyRound, Printer, RotateCcw, Usb } from "lucide-react";
import {
  api,
  ApiProblemError,
  type VaultHealthDto,
  type VaultInitializeResultDto,
  type VaultUsbStatusDto,
} from "@/lib/api";
import { TotpCodeInput } from "@/pages/auth/TotpCodeInput";

export interface VaultUnlockPanelProps {
  initialized: boolean;
  sealed: boolean;
  progress: number;
  threshold: number;
  usbStatus: VaultUsbStatusDto | null;
  liveMode: boolean;
  onUnlocked: (health: VaultHealthDto, msg: string) => void;
  onCheckUsb: () => void;
  onError: (msg: string) => void;
}

export function VaultUnlockPanel({
  initialized,
  sealed,
  progress,
  threshold,
  usbStatus,
  liveMode,
  onUnlocked,
  onCheckUsb,
  onError,
}: VaultUnlockPanelProps) {
  const [shareInput, setShareInput] = useState("");
  const [usbPassphrase, setUsbPassphrase] = useState("");
  const [usbFileB64, setUsbFileB64] = useState<string | null>(null);
  const [usbFileName, setUsbFileName] = useState<string | null>(null);
  const [showUsbPanel, setShowUsbPanel] = useState(false);
  const [busy, setBusy] = useState(false);
  const fileRef = useRef<HTMLInputElement | null>(null);

  // First-time persistent initialization state (one-time recovery kit)
  const [initTotp, setInitTotp] = useState("");
  const [recoveryKit, setRecoveryKit] = useState<VaultInitializeResultDto | null>(null);
  const [revealKeys, setRevealKeys] = useState(false);
  const [kitPassphrase, setKitPassphrase] = useState("");
  const [kitSavedChecked, setKitSavedChecked] = useState(false);

  const pct = Math.min(100, Math.round((progress / Math.max(1, threshold)) * 100));

  const handleSubmitShare = async (e: React.FormEvent) => {
    e.preventDefault();
    const cleaned = shareInput.trim();
    if (!cleaned) return;
    setBusy(true);
    try {
      if (liveMode) {
        const res = await api.vaultUnseal(cleaned);
        setShareInput("");
        onUnlocked(
          res,
          res.sealed
            ? `Unlock key ${res.seal_progress[0]} of ${res.seal_progress[1]} accepted. Enter one more recovery key.`
            : "Secret Vault unlocked successfully.",
        );
      } else {
        const next = Math.min(threshold, progress + 1);
        setShareInput("");
        onUnlocked(
          {
            initialized: true,
            sealed: next < threshold,
            seal_progress: [next, threshold],
            total_shares: 3,
            storage_mode: "PersistentRaft",
            version: "2.7.4",
            reachable: true,
            open_positions_count: 0,
            emergency_stop_active: false,
          },
          next < threshold
            ? `Unlock key ${next} of ${threshold} accepted. Enter one more recovery key.`
            : "Secret Vault unlocked successfully.",
        );
      }
    } catch (err) {
      onError(err instanceof ApiProblemError ? err.detail : "Could not verify recovery key.");
    } finally {
      setBusy(false);
    }
  };

  const handleResetProgress = async () => {
    setBusy(true);
    try {
      if (liveMode) {
        const res = await api.vaultResetUnseal();
        onUnlocked(res, "Unlock progress reset to 0.");
      } else {
        onUnlocked(
          {
            initialized,
            sealed: true,
            seal_progress: [0, threshold],
            total_shares: 3,
            storage_mode: "PersistentRaft",
            version: "2.7.4",
            reachable: true,
            open_positions_count: 0,
            emergency_stop_active: false,
          },
          "Unlock progress reset to 0.",
        );
      }
    } catch (err) {
      onError(err instanceof ApiProblemError ? err.detail : "Could not reset unlock progress.");
    } finally {
      setBusy(false);
    }
  };

  const handleFileChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    if (file.size > 256 * 1024) {
      onError("Encrypted USB recovery file must be 256 KB or smaller.");
      return;
    }
    const reader = new FileReader();
    reader.onload = () => {
      const result = String(reader.result ?? "");
      const idx = result.indexOf(",");
      setUsbFileB64(idx >= 0 ? result.slice(idx + 1) : result);
      setUsbFileName(file.name);
    };
    reader.readAsDataURL(file);
  };

  const handleUsbUnlock = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!usbFileB64 || !usbPassphrase.trim()) {
      onError("Select an encrypted recovery file and enter its passphrase.");
      return;
    }
    setBusy(true);
    try {
      const res = await api.vaultUnsealUsb(usbFileB64, usbPassphrase);
      setUsbPassphrase("");
      setUsbFileB64(null);
      setUsbFileName(null);
      setShowUsbPanel(false);
      onUnlocked(res, "Secret Vault unlocked from encrypted USB recovery bundle.");
    } catch (err) {
      onError(err instanceof ApiProblemError ? err.detail : "USB unlock bundle could not be decrypted.");
    } finally {
      setBusy(false);
    }
  };

  const handleInitialize = async (e: React.FormEvent) => {
    e.preventDefault();
    if (initTotp.length !== 6) {
      onError("Enter your 6-digit phone code before initializing the encrypted vault.");
      return;
    }
    setBusy(true);
    try {
      const kit = await api.vaultInitialize(initTotp);
      setRecoveryKit(kit);
      setInitTotp("");
    } catch (err) {
      onError(err instanceof ApiProblemError ? err.detail : "Vault initialization failed.");
    } finally {
      setBusy(false);
    }
  };

  const handleExportKitToUsb = async () => {
    if (!recoveryKit) return;
    if (kitPassphrase.trim().length < 8 || initTotp.length !== 6) {
      onError("Enter a passphrase (8+ characters) and your 6-digit phone code to save the encrypted kit.");
      return;
    }
    setBusy(true);
    try {
      const res = await api.vaultExportRecoveryKitUsb(
        {
          shares: recoveryKit.shares,
          root_token: recoveryKit.root_token,
          passphrase: kitPassphrase,
          write_to_usb: true,
        },
        initTotp,
      );
      const bin = atob(res.kit_b64);
      const bytes = new Uint8Array(bin.length);
      for (let i = 0; i < bin.length; i += 1) bytes[i] = bin.charCodeAt(i);
      const blob = new Blob([bytes], { type: "application/octet-stream" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = res.file_name;
      a.click();
      URL.revokeObjectURL(url);
      setKitPassphrase("");
      setInitTotp("");
      setKitSavedChecked(true);
    } catch (err) {
      onError(err instanceof ApiProblemError ? err.detail : "Could not export encrypted recovery kit.");
    } finally {
      setBusy(false);
    }
  };

  if (!sealed && !recoveryKit) return null;

  return (
    <div className="space-y-4">
      {sealed && (
        <div
          role="alert"
          className="flex flex-wrap items-center justify-between gap-3 rounded-xl border px-4 py-3 text-xs"
          style={{
            background: "var(--color-warn-tint)",
            borderColor: "var(--color-warn-border)",
            color: "var(--color-warn-text)",
          }}
        >
          <div className="flex items-start gap-2.5">
            <KeyRound className="mt-0.5 h-4 w-4 shrink-0" />
            <div>
              <p className="font-bold tracking-wide">
                SECRET VAULT IS LOCKED — BROKER AUTO-LOGIN &amp; LIVE TRADING PAUSED UNTIL UNLOCKED
              </p>
              <p className="mt-0.5 text-[var(--color-text-body)]">
                Your machine restarted cleanly and the Secret Vault sealed itself automatically for safety. Enter{" "}
                {threshold} of your 3 Recovery Keys below (or insert your encrypted USB Vault) to unlock.
              </p>
            </div>
          </div>
          <button
            type="button"
            onClick={onCheckUsb}
            className="shrink-0 rounded-lg border px-3 py-1.5 text-xs font-medium"
            style={{
              borderColor: "var(--color-warn-border)",
              background: "var(--color-bg-elevated)",
              color: "var(--color-warn-text)",
            }}
          >
            Check USB Vault
          </button>
        </div>
      )}

      {sealed && initialized && (
        <section
          className="rounded-xl border p-4"
          style={{
            background: "var(--color-bg-surface)",
            borderColor: "var(--color-border-strong)",
          }}
        >
          <div className="flex flex-wrap items-start justify-between gap-2">
            <div>
              <h2 className="text-sm font-semibold text-[var(--color-text-primary)]">
                Step-by-Step In-App Vault Unlock ({progress} of {threshold} Recovery Keys Entered)
              </h2>
              <p className="mt-0.5 text-xs text-[var(--color-text-secondary)]">
                Recovery keys are sent directly to your local Secret Vault over encrypted HTTPS and wiped immediately from memory.
              </p>
            </div>
            <span
              className="rounded-full border px-2.5 py-0.5 text-[10px] font-semibold"
              style={{
                background: "var(--color-info-tint)",
                borderColor: "var(--color-info-border)",
                color: "var(--color-info-text)",
              }}
            >
              {progress} / {threshold} KEYS ACCEPTED
            </span>
          </div>

          <form onSubmit={(e) => void handleSubmitShare(e)} className="mt-4 grid gap-4 md:grid-cols-[1fr_280px]">
            <div className="space-y-2">
              <label className="block text-xs text-[var(--color-text-secondary)]">
                Recovery Key Share ({Math.min(progress + 1, threshold)} of {threshold} required)
                <div className="mt-1 flex items-center gap-2 rounded-lg border border-[var(--color-border-focus)] bg-[var(--color-bg-canvas)] px-3 py-2">
                  <input
                    aria-label="Unlock Key"
                    type="password"
                    autoComplete="off"
                    value={shareInput}
                    onChange={(e) => setShareInput(e.target.value)}
                    placeholder="Paste recovery unlock key"
                    className="w-full bg-transparent font-mono text-xs text-[var(--color-text-primary)] outline-none"
                  />
                  <span className="shrink-0 rounded bg-[var(--color-bg-elevated)] px-1.5 py-0.5 font-mono text-[10px] text-[var(--color-text-muted)]">
                    ZERO-LOG
                  </span>
                </div>
              </label>
              <p className="text-[11px] text-[var(--color-text-muted)]">
                Progress: {progress} verified · Enter {Math.max(0, threshold - progress)} more key(s) to unlock all secrets.
              </p>
            </div>

            <div className="flex flex-col justify-between rounded-lg border border-[var(--color-border-subtle)] bg-[var(--color-bg-elevated)] p-3">
              <div className="flex items-center justify-between text-xs">
                <span className="font-semibold text-[var(--color-text-secondary)]">Unlock Progress</span>
                <span className="font-mono font-bold text-[var(--color-info-text)]">
                  {pct}% ({progress} / {threshold})
                </span>
              </div>
              <div className="my-2 h-2 w-full overflow-hidden rounded-full bg-[var(--color-bg-chrome)]">
                <div
                  className="h-full rounded-full transition-all"
                  style={{ width: `${pct}%`, background: "var(--color-paper-bright)" }}
                />
              </div>
              <p className="text-[11px] text-[var(--color-text-muted)]">
                Once unlocked, Broker Hub reconnects all active feeds automatically.
              </p>
            </div>

            <div className="flex flex-wrap items-center justify-between gap-2 md:col-span-2">
              <button
                type="button"
                onClick={() => void handleResetProgress()}
                disabled={busy || progress === 0}
                className="inline-flex items-center gap-1.5 text-xs text-[var(--color-text-muted)] hover:text-[var(--color-text-primary)] disabled:opacity-40"
              >
                <RotateCcw className="h-3.5 w-3.5" />
                Reset progress if you entered the wrong key
              </button>
              <div className="flex flex-wrap gap-2">
                <button
                  type="button"
                  onClick={() => setShowUsbPanel((v) => !v)}
                  className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--color-border-strong)] bg-[var(--color-bg-elevated)] px-3 py-2 text-xs text-[var(--color-text-primary)] hover:bg-[var(--color-bg-hover)]"
                >
                  <Usb className="h-3.5 w-3.5" />
                  Auto-Unlock From USB Vault
                  {usbStatus?.keyfile_detected ? " (Detected)" : ""}
                </button>
                <button
                  type="submit"
                  disabled={busy || !shareInput.trim()}
                  className="rounded-lg bg-[var(--color-paper)] px-4 py-2 text-xs font-semibold text-white hover:bg-[var(--color-paper-bright)] disabled:opacity-50"
                >
                  Submit Key {Math.min(progress + 1, threshold)} &amp; Unlock Vault
                </button>
              </div>
            </div>
          </form>

          {showUsbPanel && (
            <form
              onSubmit={(e) => void handleUsbUnlock(e)}
              className="mt-4 grid gap-3 rounded-lg border border-[var(--color-border-subtle)] bg-[var(--color-bg-chrome)] p-3 md:grid-cols-3"
            >
              <div>
                <input
                  ref={fileRef}
                  type="file"
                  accept=".enc,.key.enc"
                  aria-label="Encrypted USB Recovery File"
                  onChange={handleFileChange}
                  className="text-xs text-[var(--color-text-secondary)]"
                />
                {usbFileName && (
                  <p className="mt-1 font-mono text-[10px] text-[var(--color-profit-text)]">
                    Selected: {usbFileName}
                  </p>
                )}
              </div>
              <input
                type="password"
                autoComplete="off"
                aria-label="USB Recovery Passphrase"
                placeholder="USB bundle passphrase"
                value={usbPassphrase}
                onChange={(e) => setUsbPassphrase(e.target.value)}
                className="rounded-lg border border-[var(--color-border-strong)] bg-[var(--color-bg-canvas)] px-3 py-1.5 text-xs text-[var(--color-text-primary)]"
              />
              <button
                type="submit"
                disabled={busy || !usbFileB64 || !usbPassphrase}
                className="rounded-lg bg-[var(--color-paper)] px-3 py-1.5 text-xs font-semibold text-white disabled:opacity-50"
              >
                Decrypt in RAM &amp; Unlock
              </button>
            </form>
          )}
        </section>
      )}

      {(!initialized || recoveryKit) && (
        <section
          className="rounded-xl border p-4"
          style={{
            background: "var(--color-bg-surface)",
            borderColor: "var(--color-warn-border)",
          }}
        >
          <div className="flex flex-wrap items-start justify-between gap-2">
            <div>
              <h2 className="text-sm font-semibold text-[var(--color-text-primary)]">
                First-Time Setup: Initialize Persistent Encrypted Vault (One-Time Recovery Kit)
              </h2>
              <p className="mt-0.5 text-xs text-[var(--color-text-secondary)]">
                Guided upgrade from temporary memory mode to permanent encrypted disk storage.
              </p>
            </div>
            <span
              className="rounded-full border px-2.5 py-0.5 text-[10px] font-semibold"
              style={{
                background: "var(--color-warn-tint)",
                borderColor: "var(--color-warn-border)",
                color: "var(--color-warn-text)",
              }}
            >
              SHOWN ONCE ONLY
            </span>
          </div>

          {!recoveryKit ? (
            <form onSubmit={(e) => void handleInitialize(e)} className="mt-4 flex flex-wrap items-end gap-3">
              <div className="w-full max-w-xs">
                <TotpCodeInput
                  label="Confirm With 6-Digit Phone Code"
                  inputAriaLabel="Init Vault 6-Digit Code"
                  value={initTotp}
                  onChange={setInitTotp}
                />
              </div>
              <button
                type="submit"
                disabled={busy || initTotp.length !== 6}
                className="rounded-lg bg-[var(--color-profit)] px-4 py-2 text-xs font-semibold text-black disabled:opacity-50"
              >
                Generate 3 Recovery Keys
              </button>
            </form>
          ) : (
            <div className="mt-4 space-y-3">
              <div className="flex items-center justify-between text-xs">
                <span className="text-[var(--color-warn-text)]">
                  Copy or save these keys offline now. They are never stored on this server.
                </span>
                <button
                  type="button"
                  onClick={() => setRevealKeys((v) => !v)}
                  className="text-[var(--color-info-text)] underline"
                >
                  {revealKeys ? "Hide Values" : "Reveal Values"}
                </button>
              </div>
              <div className="grid gap-3 md:grid-cols-3">
                {recoveryKit.shares.map((s, idx) => (
                  <div
                    key={idx}
                    className="rounded-lg border border-[var(--color-border-strong)] bg-[var(--color-bg-chrome)] p-3"
                  >
                    <p className="text-[10px] font-bold text-[var(--color-text-muted)]">
                      RECOVERY KEY {idx + 1} OF {recoveryKit.shares.length}{" "}
                      {idx < 2 ? `(NEED ANY ${recoveryKit.threshold})` : "(BACKUP)"}
                    </p>
                    <p className="mt-1 break-all font-mono text-xs text-[var(--color-text-primary)]">
                      {revealKeys ? s : `${s.slice(0, 12)}••••••••••••`}
                    </p>
                  </div>
                ))}
              </div>
              <div className="grid gap-2 md:grid-cols-[1fr_220px_auto] md:items-end">
                <label className="text-xs text-[var(--color-text-secondary)]">
                  Bundle Passphrase (8+ chars)
                  <input
                    type="password"
                    autoComplete="off"
                    value={kitPassphrase}
                    onChange={(e) => setKitPassphrase(e.target.value)}
                    placeholder="Passphrase to encrypt recovery file"
                    className="mt-1 w-full rounded-lg border border-[var(--color-border-strong)] bg-[var(--color-bg-canvas)] px-3 py-1.5 text-xs text-[var(--color-text-primary)]"
                  />
                </label>
                <TotpCodeInput
                  label="6-Digit Phone Code"
                  inputAriaLabel="Export Kit 6-Digit Code"
                  value={initTotp}
                  onChange={setInitTotp}
                />
                <div className="flex flex-wrap gap-2">
                  <button
                    type="button"
                    onClick={() => void handleExportKitToUsb()}
                    className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--color-border-strong)] bg-[var(--color-bg-elevated)] px-3 py-2 text-xs text-[var(--color-text-primary)]"
                  >
                    <Download className="h-3.5 w-3.5" />
                    Save Encrypted Recovery Kit to USB Vault
                  </button>
                  <button
                    type="button"
                    onClick={() => window.print()}
                    className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--color-border-strong)] bg-[var(--color-bg-elevated)] px-3 py-2 text-xs text-[var(--color-text-primary)]"
                  >
                    <Printer className="h-3.5 w-3.5" />
                    Print Paper Card
                  </button>
                </div>
              </div>
              <div className="flex flex-wrap items-center justify-between gap-2 border-t border-[var(--color-border-subtle)] pt-3">
                <label className="flex items-center gap-2 text-xs text-[var(--color-warn-text)]">
                  <input
                    type="checkbox"
                    checked={kitSavedChecked}
                    onChange={(e) => setKitSavedChecked(e.target.checked)}
                  />
                  I saved my 3 Recovery Keys offline to TrueFillVault USB
                </label>
                <button
                  type="button"
                  disabled={!kitSavedChecked}
                  onClick={() => {
                    setRecoveryKit(null);
                    setRevealKeys(false);
                  }}
                  className="inline-flex items-center gap-1.5 rounded-lg bg-[var(--color-profit)] px-3 py-1.5 text-xs font-semibold text-black disabled:opacity-40"
                >
                  <Check className="h-3.5 w-3.5" />
                  Clear Keys &amp; Continue
                </button>
              </div>
            </div>
          )}
        </section>
      )}
    </div>
  );
}
