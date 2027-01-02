import { useCallback, useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  Check,
  Download,
  History,
  Info,
  Lock,
  Plus,
  RefreshCw,
  ShieldCheck,
} from "lucide-react";
import {
  api,
  ApiProblemError,
  type VaultAuditEventDto,
  type VaultCatalogItemDto,
  type VaultHealthDto,
  type VaultPolicyAuditItemDto,
  type VaultSecretTestResultDto,
  type VaultSnapshotRunDto,
  type VaultUsbStatusDto,
  type VaultVersionInfoDto,
} from "@/lib/api";
import { StepUpReAuthModal } from "@/shell/StepUpReAuthModal";
import { VaultSealModal } from "./VaultSealModal";
import { VaultSecretEditorModal } from "./VaultSecretEditorModal";
import { VaultSnapshotModal } from "./VaultSnapshotModal";
import { VaultUnlockPanel } from "./VaultUnlockPanel";
import { VaultVersionHistoryDrawer } from "./VaultVersionHistoryDrawer";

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
  liveMode?: boolean;
  initialSealed?: boolean;
  initialInitialized?: boolean;
  initialStorageMode?: "PersistentRaft" | "LocalDevMemoryOnly";
  initialPolicyDrift?: boolean;
  initialOpenPositions?: number;
  initialEmergencyStopActive?: boolean;
  initialUnreachable?: boolean;
  initialSecrets?: VaultSecretRow[];
  onNotify?: (msg: string) => void;
  onOpenBrokerHub?: () => void;
  onVaultSealChange?: (sealed: boolean) => void;
}

const DEFAULT_SECRETS: VaultCatalogItemDto[] = [
  {
    secret_id: "broker_dhan",
    domain: "broker",
    display_name: "Dhan F&O Primary API Credentials",
    openbao_rel_path: "truefill/brokers/dhan",
    kv_version: 3,
    masked_preview: "••••7a2f",
    field_masks: { api_key: "••••7a2f" },
    fingerprint_hmac: "9f4a49c2",
    rotation_interval_days: 90,
    is_configured: true,
    freshness: "HEALTHY",
    last_test_status: "OK",
  },
  {
    secret_id: "broker_zerodha",
    domain: "broker",
    display_name: "Zerodha Kite Equity API Credentials",
    openbao_rel_path: "truefill/brokers/zerodha",
    kv_version: 2,
    masked_preview: "••••91bc",
    field_masks: { api_key: "••••91bc" },
    fingerprint_hmac: "18a9c42e",
    rotation_interval_days: 90,
    is_configured: true,
    freshness: "DUE_SOON",
    last_test_status: "OK",
  },
  {
    secret_id: "broker_fyers",
    domain: "broker",
    display_name: "Fyers Failover & MCX API Credentials",
    openbao_rel_path: "truefill/brokers/fyers",
    kv_version: 1,
    masked_preview: "••••100a",
    field_masks: { api_key: "••••100a" },
    fingerprint_hmac: "44f1a09b",
    rotation_interval_days: 90,
    is_configured: true,
    freshness: "HEALTHY",
    last_test_status: "OK",
  },
  {
    secret_id: "alert_telegram",
    domain: "alerting",
    display_name: "Telegram Bot Notification Token",
    openbao_rel_path: "truefill/alerting/telegram",
    kv_version: 0,
    masked_preview: "",
    field_masks: {},
    fingerprint_hmac: "",
    rotation_interval_days: 180,
    is_configured: false,
    freshness: "UNCONFIGURED",
    last_test_status: "UNCONFIGURED",
  },
  {
    secret_id: "alert_smtp",
    domain: "alerting",
    display_name: "SMTP Email Relay Credentials",
    openbao_rel_path: "truefill/alerting/smtp",
    kv_version: 1,
    masked_preview: "••••88b1",
    field_masks: { password: "••••88b1" },
    fingerprint_hmac: "88b1f290",
    rotation_interval_days: 180,
    is_configured: true,
    freshness: "HEALTHY",
    last_test_status: "OK",
  },
  {
    secret_id: "backup_rclone",
    domain: "backup",
    display_name: "Encrypted Backup Key",
    openbao_rel_path: "truefill/backup/rclone_crypt",
    kv_version: 1,
    masked_preview: "••••44e0",
    field_masks: { passphrase: "••••44e0" },
    fingerprint_hmac: "d7e344e0",
    rotation_interval_days: 180,
    is_configured: true,
    freshness: "HEALTHY",
    last_test_status: "OK",
  },
  {
    secret_id: "internal_auth_signing",
    domain: "internal",
    display_name: "Operator Auth Signing Master Key",
    openbao_rel_path: "truefill/internal/auth_signing",
    kv_version: 1,
    masked_preview: "••••3c91",
    field_masks: { key: "••••3c91" },
    fingerprint_hmac: "3c9188aa",
    rotation_interval_days: 180,
    is_configured: true,
    freshness: "HEALTHY",
    last_test_status: "OK",
  },
  {
    secret_id: "tls_transit_signer",
    domain: "tls",
    display_name: "Live Approval Signing Key",
    openbao_rel_path: "truefill/tls/transit_signer",
    kv_version: 1,
    masked_preview: "pub:ed25519:a91f",
    field_masks: {},
    fingerprint_hmac: "a91f00c2",
    rotation_interval_days: 180,
    is_configured: true,
    freshness: "HEALTHY",
    last_test_status: "OK",
  },
];

const POLICY_PLAIN_ENGLISH: Record<string, { label: string; badge: string }> = {
  autofactory: {
    label: "AI Strategy Lab (Overnight Research)",
    badge: "HARD-BLOCKED (0 ACCESS)",
  },
  live: { label: "Live Trading Engine & Market Feed", badge: "READ-ONLY BROKERS" },
  paper: { label: "Practice Trading Engine", badge: "ALERTS ONLY" },
  watchdog: { label: "Hardware Emergency Watchdog", badge: "CANCEL SESSIONS ONLY" },
  backup: { label: "Encrypted Backup Worker", badge: "BACKUP KEY ONLY" },
  "broker-hub-writer": { label: "Broker Hub Onboarding", badge: "WRITE-ONLY BROKERS" },
  "vault-admin": { label: "Vault Control Center", badge: "WRITE-ONLY ADMIN" },
};

const DEFAULT_POLICIES: VaultPolicyAuditItemDto[] = [
  "live",
  "watchdog",
  "autofactory",
  "paper",
  "backup",
  "broker-hub-writer",
  "vault-admin",
].map((name) => ({
  policy_name: name,
  expected_sha256: "canonical",
  actual_sha256: "canonical",
  compliant: true,
  drift_reason: "OK",
}));

function toCatalogItem(row: VaultSecretRow): VaultCatalogItemDto {
  return {
    ...row,
    openbao_rel_path: "",
    field_masks: {},
    fingerprint_hmac: "",
    rotation_interval_days: row.domain === "broker" ? 90 : 180,
    non_secret_meta: {},
  };
}

function formatBytes(bytes: number): string {
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
  if (bytes >= 1024) return `${Math.round(bytes / 1024)} KB`;
  return `${bytes} B`;
}

export function SecretVaultPage({
  liveMode = false,
  initialSealed = false,
  initialInitialized = true,
  initialStorageMode = "PersistentRaft",
  initialPolicyDrift = false,
  initialOpenPositions = 0,
  initialEmergencyStopActive = false,
  initialUnreachable = false,
  initialSecrets,
  onNotify,
  onOpenBrokerHub,
  onVaultSealChange,
}: SecretVaultPageProps) {
  const [loading, setLoading] = useState(liveMode);
  const [unreachable, setUnreachable] = useState(initialUnreachable);
  const [initialized, setInitialized] = useState(initialInitialized);
  const [sealed, setSealed] = useState(initialSealed);
  const [unlockProgress, setUnlockProgress] = useState(initialSealed ? 0 : 2);
  const [unlockThreshold, setUnlockThreshold] = useState(2);
  const [storageMode, setStorageMode] = useState<string>(initialStorageMode);
  const [openPositions, setOpenPositions] = useState(initialOpenPositions);
  const [emergencyStopActive, setEmergencyStopActive] = useState(initialEmergencyStopActive);

  const [policyDrift, setPolicyDrift] = useState(initialPolicyDrift);
  const [policies, setPolicies] = useState<VaultPolicyAuditItemDto[]>(
    liveMode
      ? []
      : initialPolicyDrift
        ? DEFAULT_POLICIES.map((p) =>
            p.policy_name === "autofactory"
              ? { ...p, compliant: false, drift_reason: "Unexpected read rule detected" }
              : p,
          )
        : DEFAULT_POLICIES,
  );
  const [secrets, setSecrets] = useState<VaultCatalogItemDto[]>(
    initialSecrets ? initialSecrets.map(toCatalogItem) : liveMode ? [] : DEFAULT_SECRETS,
  );
  const [domainFilter, setDomainFilter] = useState<string>("all");
  const [overdueOnly, setOverdueOnly] = useState(false);

  const [snapshots, setSnapshots] = useState<VaultSnapshotRunDto[]>([]);
  const [usbStatus, setUsbStatus] = useState<VaultUsbStatusDto | null>(null);
  const [auditEvents, setAuditEvents] = useState<VaultAuditEventDto[]>([]);
  const [auditFilter, setAuditFilter] = useState<string>("all");
  const [testResults, setTestResults] = useState<VaultSecretTestResultDto[] | null>(null);

  const [busy, setBusy] = useState(false);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  // Modals & drawers
  const [editingSecret, setEditingSecret] = useState<VaultCatalogItemDto | null>(null);
  const [historySecret, setHistorySecret] = useState<VaultCatalogItemDto | null>(null);
  const [historyVersions, setHistoryVersions] = useState<VaultVersionInfoDto[]>([]);
  const [historyLoading, setHistoryLoading] = useState(false);
  const [sealModalOpen, setSealModalOpen] = useState(false);
  const [snapshotModalMode, setSnapshotModalMode] = useState<"create" | "verify" | null>(null);
  const [activeSnapshot, setActiveSnapshot] = useState<VaultSnapshotRunDto | null>(null);
  const [verifySummary, setVerifySummary] = useState<string | null>(null);
  const [pendingStepUp, setPendingStepUp] = useState<{
    label: string;
    action: (code: string) => Promise<void>;
  } | null>(null);

  const notifyOk = useCallback(
    (msg: string) => {
      setStatusMessage(msg);
      setErrorMessage(null);
      onNotify?.(msg);
    },
    [onNotify],
  );

  const applyHealth = useCallback(
    (h: VaultHealthDto) => {
      setInitialized(h.initialized);
      setSealed(h.sealed);
      setUnlockProgress(h.seal_progress[0]);
      setUnlockThreshold(h.seal_progress[1] || 2);
      setStorageMode(h.storage_mode);
      setUnreachable(!h.reachable);
      setOpenPositions(h.open_positions_count ?? 0);
      setEmergencyStopActive(Boolean(h.emergency_stop_active));
      onVaultSealChange?.(h.sealed);
    },
    [onVaultSealChange],
  );

  const loadAll = useCallback(async () => {
    if (!liveMode) return;
    setLoading(true);
    try {
      const [hRes, sRes, pRes, snRes, uRes, aRes] = await Promise.allSettled([
        api.vaultHealth(),
        api.vaultListSecrets(),
        api.vaultListPolicies(),
        api.vaultListSnapshots(),
        api.vaultUsbStatus(),
        api.vaultAuditEvents({ action: auditFilter, limit: 40 }),
      ]);
      if (hRes.status === "fulfilled") applyHealth(hRes.value);
      else setUnreachable(true);
      if (sRes.status === "fulfilled") setSecrets(sRes.value);
      if (pRes.status === "fulfilled") {
        setPolicies(pRes.value.policies);
        setPolicyDrift(!pRes.value.all_compliant);
      }
      if (snRes.status === "fulfilled") setSnapshots(snRes.value);
      if (uRes.status === "fulfilled") setUsbStatus(uRes.value);
      if (aRes.status === "fulfilled") setAuditEvents(aRes.value);
    } finally {
      setLoading(false);
    }
  }, [applyHealth, auditFilter, liveMode]);

  useEffect(() => {
    void loadAll();
  }, [loadAll]);

  // Real-time WebSocket status sync
  useEffect(() => {
    if (!liveMode || typeof WebSocket === "undefined") return;
    const proto = window.location.protocol === "https:" ? "wss:" : "ws:";
    let ws: WebSocket | null = null;
    try {
      ws = new WebSocket(`${proto}//${window.location.host}/ws/v1/vault/status`);
      ws.onmessage = (ev) => {
        try {
          const parsed = JSON.parse(String(ev.data)) as {
            health?: {
              initialized: boolean;
              sealed: boolean;
              seal_progress: [number, number];
              total_shares?: number;
              storage_mode: string;
              version: string;
              reachable: boolean;
            };
            open_positions_count?: number;
            emergency_stop_active?: boolean;
          };
          if (parsed.health) {
            applyHealth({
              ...parsed.health,
              total_shares: parsed.health.total_shares ?? 3,
              open_positions_count: parsed.open_positions_count ?? openPositions,
              emergency_stop_active: parsed.emergency_stop_active ?? emergencyStopActive,
            });
          }
        } catch {
          // ignore malformed WS frame
        }
      };
    } catch {
      // non-fatal if WS unavailable
    }
    return () => {
      ws?.close();
    };
  }, [applyHealth, emergencyStopActive, liveMode, openPositions]);

  const overdueSecrets = useMemo(
    () => secrets.filter((s) => s.freshness === "OVERDUE"),
    [secrets],
  );
  const configuredCount = useMemo(
    () => secrets.filter((s) => s.is_configured).length,
    [secrets],
  );
  const filteredSecrets = useMemo(() => {
    return secrets.filter((s) => {
      if (overdueOnly && s.freshness !== "OVERDUE") return false;
      if (domainFilter !== "all" && s.domain !== domainFilter) return false;
      return true;
    });
  }, [domainFilter, overdueOnly, secrets]);

  const latestSnapshot = snapshots.length > 0 ? snapshots[snapshots.length - 1] : null;
  const autofactoryPolicy = policies.find((p) => p.policy_name === "autofactory");
  const autofactoryBlocked = autofactoryPolicy ? autofactoryPolicy.compliant : !policyDrift;

  const handleSaveSecret = async (
    secretId: string,
    fields: Record<string, string>,
    nonSecretMeta: Record<string, string>,
    phoneCode: string,
  ) => {
    setBusy(true);
    try {
      if (liveMode) {
        const updated = await api.vaultPutSecret(secretId, fields, phoneCode, nonSecretMeta);
        setSecrets((prev) => prev.map((r) => (r.secret_id === secretId ? updated : r)));
      } else {
        const firstVal = Object.values(fields)[0] ?? "";
        const preview = firstVal.length >= 8 ? `••••${firstVal.slice(-4)}` : "••••";
        setSecrets((prev) =>
          prev.map((r) =>
            r.secret_id === secretId
              ? {
                  ...r,
                  kv_version: r.kv_version + 1,
                  masked_preview: firstVal ? preview : r.masked_preview,
                  is_configured: true,
                  freshness: "HEALTHY",
                  last_test_status: "PENDING_TEST",
                }
              : r,
          ),
        );
      }
      setEditingSecret(null);
      notifyOk("Secret updated safely (write-only; value cleared from screen).");
    } catch (err) {
      setErrorMessage(err instanceof ApiProblemError ? err.detail : "Could not update secret.");
    } finally {
      setBusy(false);
    }
  };

  const handleTestOne = async (secretId: string) => {
    setBusy(true);
    try {
      if (liveMode) {
        const res = await api.vaultTestSecret(secretId);
        setSecrets((prev) =>
          prev.map((r) =>
            r.secret_id === secretId
              ? { ...r, last_test_status: res.passed ? "OK" : "FAILED" }
              : r,
          ),
        );
        notifyOk(`${secretId}: ${res.message}`);
      } else {
        setSecrets((prev) =>
          prev.map((r) =>
            r.secret_id === secretId
              ? { ...r, last_test_status: r.is_configured ? "OK" : "UNCONFIGURED" }
              : r,
          ),
        );
        notifyOk(`Safe read-only check completed for ${secretId}.`);
      }
    } catch (err) {
      setErrorMessage(err instanceof ApiProblemError ? err.detail : "Read-only check failed.");
    } finally {
      setBusy(false);
    }
  };

  const handleTestAll = async () => {
    setBusy(true);
    try {
      if (liveMode) {
        const results = await api.vaultTestAllSecrets();
        setTestResults(results);
        const passed = results.filter((r) => r.passed).length;
        notifyOk(`Tested all ${results.length} vault entries safely (${passed} passed).`);
        void loadAll();
      } else {
        const mockResults: VaultSecretTestResultDto[] = secrets.map((s) => ({
          secret_id: s.secret_id,
          passed: s.is_configured,
          message: s.is_configured ? "Read-only check OK" : "Not configured yet",
          latency_ms: 18,
          tested_at: new Date().toISOString(),
        }));
        setTestResults(mockResults);
        notifyOk(`Tested all ${secrets.length} vault entries safely (read-only checks).`);
      }
    } catch (err) {
      setErrorMessage(err instanceof ApiProblemError ? err.detail : "Bulk check failed.");
    } finally {
      setBusy(false);
    }
  };

  const handleOpenHistory = async (secret: VaultCatalogItemDto) => {
    setHistorySecret(secret);
    setHistoryLoading(true);
    try {
      if (liveMode) {
        const v = await api.vaultSecretVersions(secret.secret_id);
        setHistoryVersions(v);
      } else {
        const list: VaultVersionInfoDto[] = [];
        for (let i = 1; i <= Math.max(0, secret.kv_version); i += 1) {
          list.push({
            version: i,
            created_time: new Date(Date.now() - (secret.kv_version - i) * 86_400_000 * 14).toISOString(),
            deleted: false,
            destroyed: false,
          });
        }
        setHistoryVersions(list);
      }
    } catch {
      setHistoryVersions([]);
    } finally {
      setHistoryLoading(false);
    }
  };

  const handleRestoreVersion = (secretId: string, version: number) => {
    if (!liveMode) {
      setSecrets((prev) =>
        prev.map((r) => (r.secret_id === secretId ? { ...r, kv_version: version } : r)),
      );
      setHistorySecret(null);
      notifyOk(`Restored version ${version} for ${secretId}.`);
      return;
    }
    setPendingStepUp({
      label: `Restore Version ${version} for ${secretId}`,
      action: async (code) => {
        const updated = await api.vaultRollbackSecret(secretId, version, code);
        setSecrets((prev) => prev.map((r) => (r.secret_id === secretId ? updated : r)));
        setHistorySecret(null);
        notifyOk(`Restored version ${version} safely without exposing plaintext.`);
      },
    });
  };

  const handleRepairPolicies = () => {
    if (!liveMode) {
      setPolicyDrift(false);
      setPolicies((prev) => prev.map((p) => ({ ...p, compliant: true, drift_reason: "OK" })));
      notifyOk("Access rules repaired and verified across all service roles.");
      return;
    }
    setPendingStepUp({
      label: "Repair Access Rules Across All 7 Service Roles",
      action: async (code) => {
        const rep = await api.vaultRepairPolicies(code);
        setPolicies(rep.policies);
        setPolicyDrift(!rep.all_compliant);
        notifyOk("Access rules repaired and verified across all 7 service roles.");
      },
    });
  };

  const handleConfirmSeal = async (force: boolean, phoneCode: string) => {
    setBusy(true);
    try {
      if (liveMode) {
        const h = await api.vaultSeal(force, phoneCode);
        applyHealth(h);
      } else {
        if (openPositions > 0 && !(emergencyStopActive && force)) {
          setErrorMessage(
            `Cannot lock Secret Vault while ${openPositions} live position(s) are open. Use Emergency Stop first.`,
          );
          setSealModalOpen(false);
          return;
        }
        setSealed(true);
        setUnlockProgress(0);
      }
      setSealModalOpen(false);
      notifyOk("Secret Vault sealed safely.");
    } catch (err) {
      setErrorMessage(err instanceof ApiProblemError ? err.detail : "Could not seal Secret Vault.");
      setSealModalOpen(false);
    } finally {
      setBusy(false);
    }
  };

  const handleCreateSnapshot = async (
    passphrase: string,
    target: "usb_vault" | "local_staging",
    phoneCode: string,
  ) => {
    setBusy(true);
    try {
      const rec = await api.vaultCreateSnapshot(passphrase, target, phoneCode);
      setSnapshots((prev) => [...prev, rec]);
      setSnapshotModalMode(null);
      notifyOk(`Created and verified encrypted snapshot ${rec.file_name}.`);
    } catch (err) {
      setErrorMessage(err instanceof ApiProblemError ? err.detail : "Snapshot creation failed.");
    } finally {
      setBusy(false);
    }
  };

  const handleVerifySnapshot = async (snapshotId: string, passphrase: string) => {
    setBusy(true);
    try {
      const res = await api.vaultVerifySnapshot(snapshotId, passphrase);
      setVerifySummary(
        `Result: 100% Authentic · 0 Tampered Bits · Checksum ${res.blake3_hex.slice(0, 12)}…`,
      );
      setSnapshots((prev) =>
        prev.map((s) => (s.snapshot_id === snapshotId ? { ...s, verified_at: res.verified_at } : s)),
      );
    } catch (err) {
      setErrorMessage(err instanceof ApiProblemError ? err.detail : "Backup verification failed.");
    } finally {
      setBusy(false);
    }
  };

  const headerBadge = unreachable
    ? { label: "VAULT OFFLINE · FAIL-CLOSED", color: "var(--color-loss-text)", bg: "var(--color-loss-tint)", border: "var(--color-loss-border)" }
    : sealed
      ? { label: "VAULT LOCKED AFTER REBOOT", color: "var(--color-warn-text)", bg: "var(--color-warn-tint)", border: "var(--color-warn-border)" }
      : storageMode === "LocalDevMemoryOnly"
        ? { label: "TEMPORARY MEMORY MODE", color: "var(--color-warn-text)", bg: "var(--color-warn-tint)", border: "var(--color-warn-border)" }
        : { label: "UNLOCKED · ENCRYPTED DISK", color: "var(--color-profit-text)", bg: "var(--color-profit-tint)", border: "var(--color-profit-border)" };

  return (
    <div
      aria-label="Secret Vault Control Center"
      className="space-y-4 rounded-xl border border-[var(--color-border-subtle)] bg-[var(--color-bg-canvas)] p-4 text-[var(--color-text-primary)]"
    >
      {/* Header (16.1 / 16.7 / 16.8) */}
      <div className="flex flex-wrap items-start justify-between gap-3 rounded-xl border border-[var(--color-border-subtle)] bg-[var(--color-bg-surface)] p-4">
        <div className="min-w-0 space-y-1">
          <div className="flex flex-wrap items-center gap-2">
            <h1 className="text-lg font-bold tracking-tight">
              Secret Vault &amp; Key Control Center
            </h1>
            <span
              className="rounded-full border px-2.5 py-0.5 text-[10px] font-bold"
              style={{
                color: headerBadge.color,
                background: headerBadge.bg,
                borderColor: headerBadge.border,
              }}
            >
              {headerBadge.label}
            </span>
          </div>
          <p className="text-xs text-[var(--color-text-secondary)]">
            Manage every API key, alert token, backup password, and signing key in one write-only safe · Zero terminal commands needed.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <span className="rounded-full border border-[var(--color-border-strong)] px-2.5 py-1 text-xs">
            Status: {sealed ? `Locked (${unlockProgress}/${unlockThreshold})` : "Unlocked"}
          </span>
          <button
            type="button"
            onClick={() => void handleTestAll()}
            disabled={busy}
            className="rounded-lg border border-[var(--color-border-strong)] bg-[var(--color-bg-elevated)] px-3 py-1.5 text-xs hover:bg-[var(--color-bg-hover)] disabled:opacity-50"
          >
            Test All
          </button>
          <button
            type="button"
            onClick={() => {
              setVerifySummary(null);
              setSnapshotModalMode("create");
            }}
            disabled={busy || sealed}
            className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--color-border-strong)] bg-[var(--color-bg-elevated)] px-3 py-1.5 text-xs hover:bg-[var(--color-bg-hover)] disabled:opacity-50"
          >
            <Download className="h-3.5 w-3.5" />
            Create Encrypted Snapshot
          </button>
          <button
            type="button"
            onClick={() => setSealModalOpen(true)}
            disabled={busy || sealed}
            className="inline-flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-semibold disabled:opacity-50"
            style={{
              background: "var(--color-live-tint)",
              borderColor: "var(--color-live-border)",
              color: "var(--color-live-text)",
            }}
          >
            <Lock className="h-3.5 w-3.5" />
            Emergency Seal
          </button>
        </div>
      </div>

      {/* Warning Banners (16.4 & 16.6) */}
      {storageMode === "LocalDevMemoryOnly" && (
        <div
          role="alert"
          className="flex flex-wrap items-center justify-between gap-2 rounded-lg border p-3 text-xs"
          style={{
            background: "var(--color-warn-tint)",
            borderColor: "var(--color-warn-border)",
            color: "var(--color-warn-text)",
          }}
        >
          <span>
            Warning: Vault is running in temporary in-memory development mode. Live trading is blocked until persistent disk storage is enabled.
          </span>
          <button
            type="button"
            onClick={() => setInitialized(false)}
            className="rounded-lg border px-3 py-1 text-xs font-semibold"
            style={{
              borderColor: "var(--color-warn-border)",
              background: "var(--color-bg-elevated)",
            }}
          >
            Run Persistent Setup
          </button>
        </div>
      )}

      {overdueSecrets.length > 0 && (
        <div
          role="alert"
          className="flex flex-wrap items-center justify-between gap-2 rounded-lg border p-3 text-xs"
          style={{
            background: "var(--color-warn-tint)",
            borderColor: "var(--color-warn-border)",
            color: "var(--color-warn-text)",
          }}
        >
          <span>
            {overdueSecrets.length} secret(s) are past their 90-day rotation reminder. Current keys remain active until replaced.
          </span>
          <button
            type="button"
            onClick={() => setOverdueOnly((v) => !v)}
            className="rounded-lg border px-3 py-1 text-xs font-semibold"
            style={{
              borderColor: "var(--color-warn-border)",
              background: "var(--color-bg-elevated)",
            }}
          >
            {overdueOnly ? "Show All Keys" : "Review Overdue Keys"}
          </button>
        </div>
      )}

      {policyDrift && (
        <div
          role="alert"
          className="flex flex-wrap items-center justify-between gap-2 rounded-lg border p-3 text-xs"
          style={{
            background: "var(--color-loss-tint)",
            borderColor: "var(--color-loss-border)",
            color: "var(--color-loss-text)",
          }}
        >
          <span>
            Critical Alert: Access rule drift detected on automated research role. Live trading paused until repaired.
          </span>
          <button
            type="button"
            onClick={handleRepairPolicies}
            className="rounded-lg px-3 py-1.5 text-xs font-semibold text-white"
            style={{ background: "var(--color-live)" }}
          >
            Repair Access Rules
          </button>
        </div>
      )}

      {errorMessage && (
        <div
          role="alert"
          className="rounded-lg border p-3 text-xs"
          style={{
            background: "var(--color-loss-tint)",
            borderColor: "var(--color-loss-border)",
            color: "var(--color-loss-text)",
          }}
        >
          {errorMessage}
        </div>
      )}

      {statusMessage && (
        <div
          role="status"
          className="rounded-lg border p-3 text-xs"
          style={{
            background: "var(--color-profit-tint)",
            borderColor: "var(--color-profit-border)",
            color: "var(--color-profit-text)",
          }}
        >
          {statusMessage}
        </div>
      )}

      {/* Loading skeleton (16.4) */}
      {loading && (
        <div className="space-y-2 rounded-xl border border-[var(--color-border-subtle)] bg-[var(--color-bg-surface)] p-4">
          <p className="text-xs text-[var(--color-text-muted)]">
            Inspecting Secret Vault Health &amp; Version Metadata…
          </p>
          <div className="h-8 animate-pulse rounded bg-[var(--color-bg-elevated)]" />
          <div className="h-8 animate-pulse rounded bg-[var(--color-bg-elevated)]" />
          <div className="h-8 animate-pulse rounded bg-[var(--color-bg-elevated)]" />
        </div>
      )}

      {/* Unreachable Error State (16.4) */}
      {unreachable && !loading && (
        <div
          role="alert"
          className="flex flex-col items-center justify-center gap-2 rounded-xl border border-[var(--color-live-border)] bg-[var(--color-bg-surface)] p-6 text-center"
        >
          <AlertTriangle className="h-6 w-6 text-[var(--color-loss-text)]" />
          <p className="text-sm font-semibold">Secret Vault service is temporarily unreachable</p>
          <p className="max-w-lg text-xs text-[var(--color-text-secondary)]">
            Your local Vault container did not reply in time. Active trading sessions already in memory can still close open trades safely, but new logins and key edits are paused.
          </p>
          <button
            type="button"
            onClick={() => void loadAll()}
            className="mt-1 inline-flex items-center gap-1.5 rounded-lg px-4 py-2 text-xs font-semibold text-white"
            style={{ background: "var(--color-live)" }}
          >
            <RefreshCw className="h-3.5 w-3.5" />
            Retry Vault Health Check
          </button>
        </div>
      )}

      {/* Unlock & First-Time Persistent Setup Panel (16.2 & 16.7) */}
      <VaultUnlockPanel
        initialized={initialized}
        sealed={sealed}
        progress={unlockProgress}
        threshold={unlockThreshold}
        usbStatus={usbStatus}
        liveMode={liveMode}
        onUnlocked={(h, msg) => {
          applyHealth(h);
          notifyOk(msg);
          if (!h.sealed) void loadAll();
        }}
        onCheckUsb={() => {
          if (liveMode) {
            void api
              .vaultUsbStatus()
              .then((u) => {
                setUsbStatus(u);
                notifyOk(
                  u.mounted
                    ? `USB Vault mounted (${u.snapshot_count} snapshot(s)).`
                    : "USB Vault drive not detected yet.",
                );
              })
              .catch(() => setErrorMessage("Could not inspect USB Vault drive."));
          }
        }}
        onError={(msg) => setErrorMessage(msg)}
      />

      {/* 4-Column KPI Row (16.1) */}
      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
        <div className="rounded-xl border border-[var(--color-border-subtle)] bg-[var(--color-bg-surface)] p-3.5">
          <div className="flex items-center justify-between text-[10px] font-bold text-[var(--color-text-muted)]">
            <span>VAULT STATUS</span>
            <span style={{ color: sealed ? "var(--color-warn-text)" : "var(--color-profit-text)" }}>
              {storageMode === "LocalDevMemoryOnly" ? "Temp Memory" : "Encrypted Disk"}
            </span>
          </div>
          <p className="mt-1 text-xl font-bold">{sealed ? "Locked" : "Unlocked"}</p>
          <p className="mt-0.5 text-[11px] text-[var(--color-text-muted)]">
            {sealed
              ? "Enter recovery keys above to unlock"
              : "Persistent storage · Survives reboots safely"}
          </p>
        </div>

        <div className="rounded-xl border border-[var(--color-border-subtle)] bg-[var(--color-bg-surface)] p-3.5">
          <div className="flex items-center justify-between text-[10px] font-bold text-[var(--color-text-muted)]">
            <span>STORED SECRETS</span>
            <span style={{ color: overdueSecrets.length > 0 ? "var(--color-warn-text)" : "var(--color-text-secondary)" }}>
              {overdueSecrets.length} Overdue
            </span>
          </div>
          <p className="mt-1 text-xl font-bold">
            {configuredCount} / {secrets.length}
          </p>
          <p className="mt-0.5 text-[11px] text-[var(--color-text-muted)]">
            Brokers · Alerts · Backups · Signing Keys
          </p>
        </div>

        <div className="rounded-xl border border-[var(--color-border-subtle)] bg-[var(--color-bg-surface)] p-3.5">
          <div className="flex items-center justify-between text-[10px] font-bold text-[var(--color-text-muted)]">
            <span>AI ACCESS GUARD</span>
            <span style={{ color: autofactoryBlocked ? "var(--color-profit-text)" : "var(--color-loss-text)" }}>
              {autofactoryBlocked ? "Hard Deny" : "Drift Detected"}
            </span>
          </div>
          <p className="mt-1 text-xl font-bold">{autofactoryBlocked ? "Blocked" : "Alert"}</p>
          <p className="mt-0.5 text-[11px] text-[var(--color-text-muted)]">
            AI Strategy Lab has zero secret access
          </p>
        </div>

        <div className="rounded-xl border border-[var(--color-border-subtle)] bg-[var(--color-bg-surface)] p-3.5">
          <div className="flex items-center justify-between text-[10px] font-bold text-[var(--color-text-muted)]">
            <span>LATEST USB BACKUP</span>
            <span style={{ color: latestSnapshot?.verified_at ? "var(--color-info-text)" : "var(--color-text-muted)" }}>
              {latestSnapshot?.verified_at ? "Verified" : "Pending"}
            </span>
          </div>
          <p className="mt-1 text-xl font-bold">
            {latestSnapshot
              ? new Date(latestSnapshot.created_at).toISOString().slice(11, 16)
              : "None Yet"}
          </p>
          <p className="mt-0.5 text-[11px] text-[var(--color-text-muted)]">
            {latestSnapshot
              ? `${formatBytes(latestSnapshot.size_bytes)} encrypted snapshot`
              : `${usbStatus?.snapshot_count ?? 0} snapshots on USB`}
          </p>
        </div>
      </div>

      {/* Write-Only Secret Inventory (16.1 & 16.8) */}
      <section className="rounded-xl border border-[var(--color-border-subtle)] bg-[var(--color-bg-surface)] p-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="flex items-center gap-2 text-sm font-semibold">
              All Stored Secrets (Write-Only Inventory)
              <span
                className="rounded-full border px-2 py-0.5 text-[10px] font-bold"
                style={{
                  background: "var(--color-profit-tint)",
                  borderColor: "var(--color-profit-border)",
                  color: "var(--color-profit-text)",
                }}
              >
                WRITE-ONLY SAFE
              </span>
            </h2>
            <p className="mt-0.5 text-xs text-[var(--color-text-secondary)]">
              Plaintext secrets are never shown back in the browser · Verify any key with one-click safe checks.
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            {(["all", "broker", "alerting", "backup", "internal", "tls"] as const).map((dom) => (
              <button
                key={dom}
                type="button"
                onClick={() => {
                  setDomainFilter(dom);
                  setOverdueOnly(false);
                }}
                className={`rounded-md px-2 py-1 text-[11px] capitalize ${
                  domainFilter === dom && !overdueOnly
                    ? "bg-[var(--color-bg-active)] font-semibold text-white"
                    : "text-[var(--color-text-muted)] hover:bg-[var(--color-bg-elevated)]"
                }`}
              >
                {dom === "all" ? "All Domains" : dom}
              </button>
            ))}
            <button
              type="button"
              onClick={() => setEditingSecret(secrets[0] ?? null)}
              className="inline-flex items-center gap-1 rounded-lg bg-[var(--color-paper)] px-2.5 py-1.5 text-[11px] font-semibold text-white"
            >
              <Plus className="h-3.5 w-3.5" />
              Add / Update Secret
            </button>
          </div>
        </div>

        <div className="mt-3 grid gap-2.5 md:grid-cols-2">
          {filteredSecrets.map((row) => (
            <div
              key={row.secret_id}
              className="flex flex-col justify-between rounded-lg border border-[var(--color-border-subtle)] bg-[var(--color-bg-elevated)] p-3 text-xs"
            >
              <div className="flex items-start justify-between gap-2">
                <div className="min-w-0">
                  <p className="truncate font-semibold text-[var(--color-text-primary)]">
                    {row.display_name}
                  </p>
                  <p className="mt-0.5 font-mono text-[11px] text-[var(--color-text-secondary)]">
                    v{row.kv_version} · {row.is_configured ? row.masked_preview : "Not Configured"} ·{" "}
                    {row.last_test_status}
                  </p>
                </div>
                <span
                  className="shrink-0 rounded-full border px-2 py-0.5 text-[10px] font-semibold"
                  style={
                    row.freshness === "OVERDUE"
                      ? {
                          color: "var(--color-warn-text)",
                          borderColor: "var(--color-warn-border)",
                          background: "var(--color-warn-tint)",
                        }
                      : row.freshness === "HEALTHY"
                        ? {
                            color: "var(--color-profit-text)",
                            borderColor: "var(--color-profit-border)",
                            background: "var(--color-profit-tint)",
                          }
                        : {
                            color: "var(--color-text-muted)",
                            borderColor: "var(--color-border-strong)",
                          }
                  }
                >
                  {row.freshness}
                </span>
              </div>
              <div className="mt-3 flex flex-wrap gap-1.5">
                {row.domain === "broker" && onOpenBrokerHub && (
                  <button
                    type="button"
                    onClick={onOpenBrokerHub}
                    className="rounded border border-[var(--color-border-strong)] bg-[var(--color-bg-surface)] px-2 py-1 text-[11px] text-[var(--color-text-primary)]"
                  >
                    Open Broker Hub
                  </button>
                )}
                <button
                  type="button"
                  onClick={() => void handleTestOne(row.secret_id)}
                  className="inline-flex items-center gap-1 rounded border border-[var(--color-border-strong)] bg-[var(--color-bg-surface)] px-2 py-1 text-[11px]"
                >
                  <Check className="h-3 w-3" />
                  {row.domain === "tls" ? "Verify Signature" : "Test"}
                </button>
                <button
                  type="button"
                  onClick={() => setEditingSecret(row)}
                  className="rounded border border-[var(--color-border-strong)] bg-[var(--color-bg-surface)] px-2 py-1 text-[11px]"
                >
                  Update Secret
                </button>
                {row.kv_version > 1 && (
                  <button
                    type="button"
                    onClick={() => void handleOpenHistory(row)}
                    className="inline-flex items-center gap-1 rounded border border-[var(--color-border-strong)] px-2 py-1 text-[11px] text-[var(--color-info-text)]"
                  >
                    <History className="h-3 w-3" />
                    History
                  </button>
                )}
              </div>
            </div>
          ))}
        </div>
      </section>

      {/* Bulk 5-Domain Read-Only Health Results (16.6) */}
      {testResults && (
        <section className="rounded-xl border border-[var(--color-border-subtle)] bg-[var(--color-bg-surface)] p-4">
          <div className="flex items-center justify-between">
            <h2 className="text-sm font-semibold">
              Live Read-Only Secret Health Across All 5 Domains
            </h2>
            <span className="font-mono text-xs text-[var(--color-profit-text)]">
              {testResults.filter((r) => r.passed).length} / {testResults.length} Passed
            </span>
          </div>
          <div className="mt-3 grid gap-2 md:grid-cols-2">
            {testResults.map((r) => (
              <div
                key={r.secret_id}
                className="flex items-center justify-between rounded-lg bg-[var(--color-bg-surface-raised)] px-3 py-2 font-mono text-xs"
              >
                <span className="truncate text-[var(--color-text-body)]">{r.secret_id}</span>
                <span
                  style={{
                    color: r.passed ? "var(--color-profit-text)" : "var(--color-warn-text)",
                  }}
                >
                  {r.passed ? "OK" : "CHECK"}
                  {r.latency_ms !== undefined ? ` · ${r.latency_ms}ms` : ""}
                </span>
              </div>
            ))}
          </div>
        </section>
      )}

      {/* Bottom 3:2 Split: App Access Policies + Encrypted Vault Backups (16.1, 16.6, 16.8) */}
      <div className="grid gap-4 lg:grid-cols-[3fr_2fr]">
        <section className="rounded-xl border border-[var(--color-border-subtle)] bg-[var(--color-bg-surface)] p-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h2 className="text-sm font-semibold">App Access Policies (Who Can Read What)</h2>
              <p className="mt-0.5 text-xs text-[var(--color-text-secondary)]">
                Least-privilege isolation rules verified automatically across all 7 roles.
              </p>
            </div>
            <button
              type="button"
              onClick={handleRepairPolicies}
              className="inline-flex items-center gap-1.5 rounded-lg border border-[var(--color-border-strong)] bg-[var(--color-bg-elevated)] px-2.5 py-1 text-[11px]"
            >
              <ShieldCheck className="h-3.5 w-3.5" />
              {policyDrift ? "Repair Access Rules" : "Re-Verify Rules"}
            </button>
          </div>
          <div className="mt-3 space-y-1.5">
            {policies.map((p) => {
              const meta = POLICY_PLAIN_ENGLISH[p.policy_name] ?? {
                label: p.policy_name,
                badge: p.compliant ? "GUARDED" : "DRIFT",
              };
              const isAuto = p.policy_name === "autofactory";
              return (
                <div
                  key={p.policy_name}
                  className="flex flex-wrap items-center justify-between gap-2 rounded-lg border px-3 py-2 text-xs"
                  style={
                    !p.compliant
                      ? {
                          background: "var(--color-loss-tint)",
                          borderColor: "var(--color-loss-border)",
                        }
                      : isAuto
                        ? {
                            background: "var(--color-profit-tint)",
                            borderColor: "var(--color-profit-border)",
                          }
                        : {
                            background: "var(--color-bg-elevated)",
                            borderColor: "var(--color-border-subtle)",
                          }
                  }
                >
                  <span className={isAuto ? "font-bold text-[var(--color-profit-text)]" : "font-medium"}>
                    {meta.label}
                  </span>
                  <span
                    className="rounded-full border px-2 py-0.5 text-[10px] font-bold"
                    style={
                      !p.compliant
                        ? { color: "var(--color-loss-text)", borderColor: "var(--color-loss-border)" }
                        : { color: "var(--color-profit-text)", borderColor: "var(--color-profit-border)" }
                    }
                  >
                    {p.compliant ? meta.badge : "DRIFT DETECTED"}
                  </span>
                </div>
              );
            })}
          </div>
        </section>

        <section className="rounded-xl border border-[var(--color-border-subtle)] bg-[var(--color-bg-surface)] p-4">
          <div className="flex items-center justify-between gap-2">
            <div>
              <h2 className="text-sm font-semibold">Encrypted Vault Backups</h2>
              <p className="mt-0.5 text-xs text-[var(--color-text-secondary)]">
                Offline encrypted snapshots on USB Vault (max 14 kept).
              </p>
            </div>
            <span className="rounded-full border border-[var(--color-border-strong)] px-2 py-0.5 text-[10px]">
              {snapshots.length} / 14
            </span>
          </div>

          {snapshots.length === 0 ? (
            <div className="mt-3 flex flex-col items-center justify-center gap-2 rounded-lg border border-dashed border-[var(--color-border-strong)] bg-[var(--color-bg-elevated)] p-5 text-center text-xs">
              <p className="font-semibold">No encrypted Vault snapshots created yet</p>
              <p className="text-[var(--color-text-muted)]">
                Insert your TrueFillVault USB drive and create your first encrypted snapshot so a hardware failure never loses your setup.
              </p>
              <button
                type="button"
                onClick={() => {
                  setVerifySummary(null);
                  setSnapshotModalMode("create");
                }}
                disabled={sealed}
                className="mt-1 rounded-lg bg-[var(--color-paper)] px-3 py-1.5 text-xs font-semibold text-white disabled:opacity-50"
              >
                Create First USB Snapshot
              </button>
            </div>
          ) : (
            <div className="mt-3 space-y-2">
              {snapshots.slice(-4).reverse().map((snap) => (
                <div
                  key={snap.snapshot_id}
                  className="flex items-center justify-between gap-2 rounded-lg bg-[var(--color-bg-elevated)] px-3 py-2 font-mono text-[11px]"
                >
                  <div className="min-w-0">
                    <p className="truncate text-[var(--color-text-body)]">{snap.file_name}</p>
                    <p className="text-[10px] text-[var(--color-text-muted)]">
                      {formatBytes(snap.size_bytes)} · {snap.blake3_hex.slice(0, 10)}…
                    </p>
                  </div>
                  <button
                    type="button"
                    onClick={() => {
                      setActiveSnapshot(snap);
                      setVerifySummary(null);
                      setSnapshotModalMode("verify");
                    }}
                    className="shrink-0 rounded border border-[var(--color-border-strong)] px-2 py-1 text-[10px] text-[var(--color-info-text)]"
                  >
                    Verify
                  </button>
                </div>
              ))}
              {latestSnapshot && (
                <button
                  type="button"
                  onClick={() => {
                    setActiveSnapshot(latestSnapshot);
                    setVerifySummary(null);
                    setSnapshotModalMode("verify");
                  }}
                  className="w-full rounded-lg border border-[var(--color-border-strong)] bg-[var(--color-bg-elevated)] px-3 py-2 text-xs font-medium hover:bg-[var(--color-bg-hover)]"
                >
                  Verify Latest Backup
                </button>
              )}
            </div>
          )}
        </section>
      </div>

      {/* Redacted Lifecycle Audit Trail */}
      {auditEvents.length > 0 && (
        <section className="rounded-xl border border-[var(--color-border-subtle)] bg-[var(--color-bg-surface)] p-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h2 className="text-sm font-semibold">Vault Activity Audit Log (Redacted)</h2>
            <div className="flex flex-wrap gap-1">
              {["all", "PUT_SECRET", "ROLLBACK_SECRET", "SEAL", "UNSEAL", "CREATE_SNAPSHOT"].map(
                (act) => (
                  <button
                    key={act}
                    type="button"
                    onClick={() => setAuditFilter(act)}
                    className={`rounded px-2 py-0.5 text-[10px] ${
                      auditFilter === act
                        ? "bg-[var(--color-bg-active)] text-white"
                        : "text-[var(--color-text-muted)]"
                    }`}
                  >
                    {act === "all" ? "All" : act}
                  </button>
                ),
              )}
            </div>
          </div>
          <div className="mt-2 max-h-48 space-y-1 overflow-y-auto font-mono text-[11px]">
            {auditEvents.slice(0, 20).map((ev) => (
              <div
                key={ev.event_id}
                className="flex flex-wrap items-center justify-between gap-2 rounded bg-[var(--color-bg-elevated)] px-2.5 py-1.5"
              >
                <span className="font-semibold text-[var(--color-info-text)]">{ev.action}</span>
                <span className="text-[var(--color-text-body)]">{ev.detail_redacted}</span>
                <span className="text-[var(--color-text-muted)]">{ev.result_code}</span>
              </div>
            ))}
          </div>
        </section>
      )}

      {/* Plain-English Callout (16.1) */}
      <div
        className="flex items-start gap-2.5 rounded-xl border p-3.5 text-xs"
        style={{
          background: "var(--color-info-tint)",
          borderColor: "var(--color-info-border)",
        }}
      >
        <Info className="mt-0.5 h-4 w-4 shrink-0 text-[var(--color-info-text)]" />
        <div>
          <p className="font-semibold text-[var(--color-info-text)]">What this means in plain English</p>
          <p className="mt-0.5 text-[var(--color-text-body)]">
            Your Secret Vault keeps every broker key, alert bot token, and backup password encrypted on disk so no plain text file ever sits on your computer. The AI research lab is permanently locked out of this vault, and you can rotate, roll back, or back up any secret right here using your 6-Digit Phone Code.
          </p>
        </div>
      </div>

      {/* Modals & Drawers */}
      <VaultSecretEditorModal
        secret={editingSecret}
        busy={busy}
        onCancel={() => setEditingSecret(null)}
        onTest={(id) => void handleTestOne(id)}
        onSave={(id, fields, meta, code) => void handleSaveSecret(id, fields, meta, code)}
      />

      <VaultVersionHistoryDrawer
        secret={historySecret}
        versions={historyVersions}
        loading={historyLoading}
        onClose={() => setHistorySecret(null)}
        onRestoreVersion={handleRestoreVersion}
      />

      <VaultSealModal
        open={sealModalOpen}
        openPositionsCount={openPositions}
        emergencyStopActive={emergencyStopActive}
        busy={busy}
        onCancel={() => setSealModalOpen(false)}
        onConfirmSeal={(force, code) => void handleConfirmSeal(force, code)}
      />

      <VaultSnapshotModal
        mode={snapshotModalMode}
        snapshot={activeSnapshot}
        busy={busy}
        usbMounted={Boolean(usbStatus?.mounted)}
        verifySummary={verifySummary}
        onCancel={() => setSnapshotModalMode(null)}
        onCreate={(pass, target, code) => void handleCreateSnapshot(pass, target, code)}
        onVerify={(id, pass) => void handleVerifySnapshot(id, pass)}
      />

      <StepUpReAuthModal
        open={pendingStepUp !== null}
        actionLabel={pendingStepUp?.label ?? ""}
        onCancel={() => setPendingStepUp(null)}
        onConfirm={(code) => {
          const op = pendingStepUp;
          setPendingStepUp(null);
          if (!op) return;
          void op
            .action(code)
            .catch((err) =>
              setErrorMessage(err instanceof ApiProblemError ? err.detail : "Action failed."),
            );
        }}
      />
    </div>
  );
}
