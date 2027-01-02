import { useCallback, useEffect, useState } from "react";
import { AlertTriangle, Fingerprint, Key, KeyRound, Laptop, Lock, Trash2 } from "lucide-react";
import {
  api,
  ApiProblemError,
  type ActiveSessionDto,
  type PasskeyItemDto,
  type SecurityEventCountsDto,
  type SecurityEventItemDto,
  type TotpRotateStartDto,
} from "@/lib/api";
import { QrCodeSvg } from "@/pages/auth/QrCodeSvg";
import { TotpCodeInput } from "@/pages/auth/TotpCodeInput";
import { StepUpReAuthModal } from "@/shell/StepUpReAuthModal";
import { ApiKeyModal } from "./ApiKeyModal";
import { AuditLogTab } from "./AuditLogTab";
import { ChangePasswordModal } from "./ChangePasswordModal";
import { PasskeyModal } from "./PasskeyModal";
import { RevokeOthersModal } from "./RevokeOthersModal";

export interface ActiveSessionItem {
  session_id: string;
  device_label: string;
  ip_addr: string;
  is_locked: boolean;
  is_current: boolean;
  last_seen_at: string;
}

export interface ApiKeyItem {
  key_id: string;
  label: string;
  key_prefix: string;
  scopes: string[];
  revoked_at?: string | null;
}

export interface SecurityEventRow {
  created_at: string;
  event_type: string;
  ip_addr: string;
  detail_redacted: string;
}

export interface SecuritySessionsPageProps {
  username?: string;
  liveMode?: boolean;
  needsTotpRepair?: boolean;
  failedLogins7d?: number;
  idleLockMinutes?: number;
  maxSessionHours?: number;
  initialSessions?: ActiveSessionItem[];
  initialApiKeys?: ApiKeyItem[];
  initialEvents?: SecurityEventRow[];
  colorblindPalette?: boolean;
  onToggleColorblind?: () => void;
  onNotify?: (msg: string) => void;
}

const DEFAULT_SESSIONS: ActiveSessionItem[] = [
  {
    session_id: "sess-mac-studio",
    device_label: "Mac Studio — Chrome",
    ip_addr: "127.0.0.1",
    is_locked: false,
    is_current: true,
    last_seen_at: "2026-12-30T09:15:00Z",
  },
  {
    session_id: "sess-ipad-desk",
    device_label: "iPad Pro — Safari",
    ip_addr: "192.168.1.44",
    is_locked: false,
    is_current: false,
    last_seen_at: "2026-12-30T09:05:00Z",
  },
];

const DEFAULT_EVENTS: SecurityEventRow[] = [
  {
    created_at: "2026-12-30T09:15:00Z",
    event_type: "SESSION_ISSUED",
    ip_addr: "127.0.0.1",
    detail_redacted: "Mac Studio sign-in verified",
  },
];

type SecTab = "sessions" | "signin_2fa" | "passkeys" | "api_keys" | "audit";

export function SecuritySessionsPage({
  username = "owner",
  liveMode = false,
  needsTotpRepair: initialRepair = false,
  failedLogins7d: initialFailed7d = 0,
  idleLockMinutes: initialIdleMins = 15,
  maxSessionHours: initialMaxHours = 12,
  initialSessions,
  initialApiKeys = [],
  initialEvents,
  colorblindPalette = false,
  onToggleColorblind,
  onNotify,
}: SecuritySessionsPageProps) {
  const resolvedSessions = initialSessions ?? (liveMode ? [] : DEFAULT_SESSIONS);
  const resolvedEvents = initialEvents ?? (liveMode ? [] : DEFAULT_EVENTS);

  const [activeTab, setActiveTab] = useState<SecTab>("sessions");
  const [sessions, setSessions] = useState<ActiveSessionItem[]>(resolvedSessions);
  const [passkeys, setPasskeys] = useState<PasskeyItemDto[]>([]);
  const [apiKeys, setApiKeys] = useState<ApiKeyItem[]>(initialApiKeys);
  const [events, setEvents] = useState<SecurityEventItemDto[]>(resolvedEvents);
  const [eventCounts, setEventCounts] = useState<SecurityEventCountsDto>({
    all: resolvedEvents.length,
    sign_ins: resolvedEvents.length,
    step_up: 0,
    failed_lockouts: 0,
    api_keys: 0,
  });
  const [auditCategory, setAuditCategory] = useState("all");
  const [exportedCsv, setExportedCsv] = useState<string | null>(null);
  const [needsTotpRepair, setNeedsTotpRepair] = useState(initialRepair);
  const [failedLogins7d, setFailedLogins7d] = useState(initialFailed7d);
  const [idleMins, setIdleMins] = useState(initialIdleMins);
  const [maxHours, setMaxHours] = useState(initialMaxHours);
  const [banner, setBanner] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  // Modals & step-up workflows
  const [showChangePassword, setShowChangePassword] = useState(false);
  const [showPasskeyModal, setShowPasskeyModal] = useState(false);
  const [showApiKeyModal, setShowApiKeyModal] = useState(false);
  const [showRevokeOthers, setShowRevokeOthers] = useState(false);
  const [regeneratedCodes, setRegeneratedCodes] = useState<string[] | null>(null);
  const [pendingStepUp, setPendingStepUp] = useState<{
    label: string;
    action: (code: string) => Promise<void>;
  } | null>(null);

  // TOTP re-pair / rotate wizard
  const [totpRotateData, setTotpRotateData] = useState<TotpRotateStartDto | null>(null);
  const [totpRepairPassword, setTotpRepairPassword] = useState("");
  const [totpVerifyCode, setTotpVerifyCode] = useState("");

  const loadAll = useCallback(async () => {
    if (!liveMode) return;
    try {
      const [meRes, sessRes, pkRes, keyRes, evRes] = await Promise.allSettled([
        api.me(),
        api.listSessions(),
        api.listPasskeys(),
        api.listApiKeys(),
        api.listSecurityEvents({ category: auditCategory, limit: 150 }),
      ]);
      if (meRes.status === "fulfilled") {
        setNeedsTotpRepair(Boolean(meRes.value.needs_totp_repair));
        setFailedLogins7d(meRes.value.failed_logins_7d ?? 0);
        if (meRes.value.idle_lock_minutes) setIdleMins(meRes.value.idle_lock_minutes);
        if (meRes.value.max_session_hours) setMaxHours(meRes.value.max_session_hours);
      }
      if (sessRes.status === "fulfilled") {
        setSessions(
          sessRes.value.map((s: ActiveSessionDto) => ({
            session_id: s.session_id,
            device_label: s.device_label,
            ip_addr: s.ip_addr,
            is_locked: s.is_locked,
            is_current: s.is_current,
            last_seen_at: s.last_seen_at,
          })),
        );
      }
      if (pkRes.status === "fulfilled") setPasskeys(pkRes.value);
      if (keyRes.status === "fulfilled") setApiKeys(keyRes.value);
      if (evRes.status === "fulfilled") {
        setEvents(evRes.value.events);
        setEventCounts(evRes.value.counts);
      }
    } catch {
      // Keep previous view data on transient failure
    }
  }, [auditCategory, liveMode]);

  useEffect(() => {
    void loadAll();
  }, [loadAll]);

  const showNotice = (msg: string) => {
    setBanner(msg);
    setError(null);
    onNotify?.(msg);
  };

  const remoteLockSession = async (id: string) => {
    if (liveMode) {
      try {
        await api.remoteLockSession(id);
      } catch (err) {
        setError(err instanceof ApiProblemError ? err.detail : "Could not lock device.");
        return;
      }
    }
    setSessions((prev) => prev.map((s) => (s.session_id === id ? { ...s, is_locked: true } : s)));
    showNotice("Device locked remotely.");
  };

  const revokeSession = async (id: string) => {
    if (liveMode) {
      try {
        await api.revokeSession(id);
      } catch (err) {
        setError(err instanceof ApiProblemError ? err.detail : "Could not sign out device.");
        return;
      }
    }
    setSessions((prev) => prev.filter((s) => s.session_id !== id));
    showNotice("Device signed out.");
  };

  const handleRegenerateCodes = () => {
    if (!liveMode) {
      setRegeneratedCodes(["NEW1-2026-ABCD", "NEW2-2026-EFGH", "NEW3-2026-JKLM"]);
      return;
    }
    setPendingStepUp({
      label: "Regenerate 10 One-Time Recovery Codes",
      action: async (code) => {
        const res = await api.regenerateRecoveryCodes(code);
        setRegeneratedCodes(res.recovery_codes);
        showNotice("Generated 10 fresh recovery codes. Save them offline now.");
      },
    });
  };

  const handleDeletePasskey = (credentialId: string) => {
    setPendingStepUp({
      label: "Remove Registered Passkey",
      action: async (code) => {
        await api.deletePasskey(credentialId, code);
        setPasskeys((prev) => prev.filter((p) => p.credential_id_b64 !== credentialId));
        showNotice("Passkey removed.");
      },
    });
  };

  const handleRevokeApiKey = async (keyId: string) => {
    try {
      await api.revokeApiKey(keyId);
      setApiKeys((prev) =>
        prev.map((k) =>
          k.key_id === keyId ? { ...k, revoked_at: new Date().toISOString() } : k,
        ),
      );
      showNotice("Read-only key revoked.");
    } catch (err) {
      setError(err instanceof ApiProblemError ? err.detail : "Could not revoke key.");
    }
  };

  const handleSaveSettings = () => {
    setPendingStepUp({
      label: `Update Session Timeouts (${idleMins}m idle / ${maxHours}h max)`,
      action: async (code) => {
        await api.updateSecuritySettings(idleMins, maxHours, code);
        showNotice("Session timeout settings updated.");
      },
    });
  };

  const handleStartTotpRepair = async () => {
    setError(null);
    if (needsTotpRepair) {
      if (!totpRepairPassword) {
        setError("Enter your current master password to pair a new phone app.");
        return;
      }
      try {
        const started = await api.totpRotateStart({ currentPassword: totpRepairPassword });
        setTotpRepairPassword("");
        setTotpRotateData(started);
      } catch (err) {
        setError(err instanceof ApiProblemError ? err.detail : "Could not start authenticator setup.");
      }
    } else {
      setPendingStepUp({
        label: "Pair Replacement Phone Authenticator App",
        action: async (code) => {
          const started = await api.totpRotateStart({ phoneCode: code });
          setTotpRotateData(started);
        },
      });
    }
  };

  const handleFinishTotpRepair = async () => {
    if (!totpRotateData || totpVerifyCode.length !== 6) return;
    try {
      await api.totpRotateFinish(totpRotateData.rotation_token, totpVerifyCode);
      setTotpRotateData(null);
      setTotpVerifyCode("");
      setNeedsTotpRepair(false);
      showNotice("Phone authenticator app updated successfully.");
    } catch (err) {
      setError(err instanceof ApiProblemError ? err.detail : "Code verification failed.");
    }
  };

  const handleExportCsv = async () => {
    if (liveMode) {
      try {
        const csv = await api.exportSecurityEventsCsv(auditCategory);
        setExportedCsv(csv);
        const blob = new Blob([csv], { type: "text/csv;charset=utf-8" });
        const url = URL.createObjectURL(blob);
        const a = document.createElement("a");
        a.href = url;
        a.download = "truefill-security-audit.csv";
        a.click();
        URL.revokeObjectURL(url);
        return;
      } catch (err) {
        setError(err instanceof Error ? err.message : "Audit export failed.");
      }
    }
    const rows = [
      "created_at,event_type,ip_addr,detail_redacted",
      ...events.map(
        (ev) => `${ev.created_at},${ev.event_type},${ev.ip_addr},"${ev.detail_redacted}"`,
      ),
    ];
    setExportedCsv(rows.join("\n"));
  };

  const otherSessionsCount = sessions.filter((s) => !s.is_current).length;
  const activeKeyCount = apiKeys.filter((k) => !k.revoked_at).length;

  return (
    <div
      aria-label="Security and Sessions Console"
      className="space-y-4 rounded-xl border border-[#232730] bg-[#090C11] p-4 text-[#F3F5F8]"
    >
      {/* Header bar */}
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[#232730] bg-[#0F141C] p-4">
        <div>
          <h1 className="text-lg font-semibold">Login, Auth &amp; Security</h1>
          <p className="text-xs text-[#A0A8B8]">
            Manage signed-in devices, Touch ID passkeys, read-only access tokens, and sign-in audit
            history.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => onToggleColorblind?.()}
            className="rounded-lg border border-[#323846] bg-[#181B22] px-3 py-1.5 text-xs text-[#F3F5F8] hover:bg-[#1F242E]"
          >
            Colorblind Palette: {colorblindPalette ? "Okabe-Ito On" : "Standard"}
          </button>
          <button
            type="button"
            onClick={() => setShowPasskeyModal(true)}
            className="inline-flex items-center gap-1.5 rounded-lg border border-[#323846] bg-[#181B22] px-3 py-1.5 text-xs text-[#F3F5F8] hover:bg-[#1F242E]"
          >
            <Fingerprint className="h-3.5 w-3.5 text-[#93C5FD]" />
            Register Touch ID Passkey
          </button>
          <button
            type="button"
            onClick={handleRegenerateCodes}
            className="rounded-lg bg-[#2563EB] px-3 py-1.5 text-xs font-medium text-white hover:bg-[#1D4ED8]"
          >
            Regenerate Recovery Codes
          </button>
        </div>
      </div>

      {/* Recovery-code sign-in warning banner */}
      {needsTotpRepair && (
        <div
          role="alert"
          className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-amber-500/50 bg-amber-500/10 p-4 text-xs text-amber-100"
        >
          <div className="flex items-start gap-2.5">
            <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-amber-400" />
            <div>
              <p className="font-semibold">Pair your replacement phone authenticator app</p>
              <p className="mt-0.5 text-amber-200/85">
                You signed in with a one-time backup code. Confirm your password below to scan a
                fresh QR code on your new phone.
              </p>
            </div>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <input
              type="password"
              aria-label="Password for authenticator re-pairing"
              placeholder="Current password"
              value={totpRepairPassword}
              onChange={(e) => setTotpRepairPassword(e.target.value)}
              className="rounded-lg border border-amber-500/40 bg-[#090C11] px-2.5 py-1.5 text-xs text-[#F3F5F8]"
            />
            <button
              type="button"
              onClick={() => void handleStartTotpRepair()}
              className="rounded-lg bg-amber-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-amber-500"
            >
              Re-Pair Phone Authenticator
            </button>
          </div>
        </div>
      )}

      {/* 4 KPI Summary Cards */}
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <div className="rounded-xl border border-[#232730] bg-[#0F141C] p-3.5">
          <p className="text-[11px] uppercase tracking-wider text-[#6E7788]">Active Sessions</p>
          <p className="mt-1 font-mono text-2xl font-semibold tabular-nums text-[#F3F5F8]">
            {sessions.length}
          </p>
        </div>
        <div className="rounded-xl border border-[#232730] bg-[#0F141C] p-3.5">
          <p className="text-[11px] uppercase tracking-wider text-[#6E7788]">Passkeys Registered</p>
          <p className="mt-1 font-mono text-2xl font-semibold tabular-nums text-[#F3F5F8]">
            {passkeys.length}
          </p>
        </div>
        <div className="rounded-xl border border-[#232730] bg-[#0F141C] p-3.5">
          <p className="text-[11px] uppercase tracking-wider text-[#6E7788]">
            Active Read-Only Keys
          </p>
          <p className="mt-1 font-mono text-2xl font-semibold tabular-nums text-[#F3F5F8]">
            {activeKeyCount}
          </p>
        </div>
        <div className="rounded-xl border border-[#232730] bg-[#0F141C] p-3.5">
          <p className="text-[11px] uppercase tracking-wider text-[#6E7788]">7-Day Failed Logins</p>
          <p
            className={`mt-1 font-mono text-2xl font-semibold tabular-nums ${
              failedLogins7d > 0 ? "text-amber-400" : "text-emerald-400"
            }`}
          >
            {failedLogins7d}
          </p>
        </div>
      </div>

      {banner && (
        <div
          role="status"
          className="rounded-lg border border-emerald-500/40 bg-emerald-500/10 px-3 py-2 text-xs text-emerald-200"
        >
          {banner}
        </div>
      )}
      {error && (
        <div
          role="alert"
          className="rounded-lg border border-rose-500/40 bg-rose-500/15 px-3 py-2 text-xs text-rose-200"
        >
          {error}
        </div>
      )}

      {regeneratedCodes && (
        <div
          role="dialog"
          aria-label="New One-Time Recovery Codes"
          className="rounded-xl border border-amber-500/40 bg-amber-500/10 p-4 text-xs text-amber-100"
        >
          <div className="flex items-center justify-between">
            <p className="font-semibold">New One-Time Recovery Codes (Shown Once)</p>
            <button
              type="button"
              onClick={() => setRegeneratedCodes(null)}
              className="rounded border border-amber-500/40 px-2 py-0.5 text-[11px]"
            >
              Dismiss
            </button>
          </div>
          <div className="mt-2 grid grid-cols-2 gap-2 font-mono sm:grid-cols-5">
            {regeneratedCodes.map((c) => (
              <span
                key={c}
                className="rounded border border-amber-500/40 bg-[#090C11] px-2 py-1 text-center"
              >
                {c}
              </span>
            ))}
          </div>
        </div>
      )}

      {totpRotateData && (
        <div className="space-y-3 rounded-xl border border-[#3B82F6]/40 bg-[#0F141C] p-4">
          <p className="text-sm font-semibold">Scan New Phone Authenticator QR Code</p>
          <div className="flex flex-col items-center gap-4 sm:flex-row">
            <QrCodeSvg value={totpRotateData.totp_otpauth_uri} size={152} />
            <div className="w-full space-y-2 text-xs">
              <p className="text-[#A0A8B8]">
                Manual Key:{" "}
                <code className="font-mono text-[#93C5FD]">{totpRotateData.totp_base32}</code>
              </p>
              <TotpCodeInput
                label="Verify 6-Digit Code from New Phone"
                inputAriaLabel="New Authenticator Code"
                value={totpVerifyCode}
                onChange={setTotpVerifyCode}
              />
              <div className="flex gap-2">
                <button
                  type="button"
                  onClick={() => void handleFinishTotpRepair()}
                  disabled={totpVerifyCode.length !== 6}
                  className="rounded-lg bg-[#2563EB] px-3 py-1.5 text-xs font-semibold text-white disabled:opacity-50"
                >
                  Confirm New Phone App
                </button>
                <button
                  type="button"
                  onClick={() => setTotpRotateData(null)}
                  className="rounded-lg border border-[#323846] px-3 py-1.5 text-xs text-[#A0A8B8]"
                >
                  Cancel
                </button>
              </div>
            </div>
          </div>
        </div>
      )}

      {/* 5 Section Tabs */}
      <div className="flex flex-wrap gap-1.5 border-b border-[#232730] pb-2" role="tablist">
        {(
          [
            ["sessions", "Active Sessions"],
            ["signin_2fa", "Sign-In & 2FA"],
            ["passkeys", "Passkeys"],
            ["api_keys", "Read-Only Automation Keys"],
            ["audit", "Security Audit Log"],
          ] as Array<[SecTab, string]>
        ).map(([id, label]) => (
          <button
            key={id}
            type="button"
            role="tab"
            aria-selected={activeTab === id}
            onClick={() => setActiveTab(id)}
            className={`rounded-lg px-3 py-1.5 text-xs font-medium transition-colors ${
              activeTab === id
                ? "bg-[#1D4ED8]/25 text-[#93C5FD]"
                : "text-[#A0A8B8] hover:bg-[#15181E] hover:text-[#F3F5F8]"
            }`}
          >
            {label}
          </button>
        ))}
      </div>

      {/* Tab 1: Active Sessions */}
      {activeTab === "sessions" && (
        <section className="rounded-xl border border-[#232730] bg-[#0F141C] p-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h2 className="flex items-center gap-2 text-sm font-semibold">
              <Laptop className="h-4 w-4 text-[#93C5FD]" />
              Active Devices
            </h2>
            {otherSessionsCount > 0 && (
              <button
                type="button"
                onClick={() => setShowRevokeOthers(true)}
                className="rounded-lg border border-rose-500/50 bg-rose-500/10 px-3 py-1 text-[11px] font-medium text-rose-200 hover:bg-rose-500/20"
              >
                Sign Out All Other Devices ({otherSessionsCount})
              </button>
            )}
          </div>
          <ul className="mt-3 space-y-2">
            {sessions.map((s) => (
              <li
                key={s.session_id}
                className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-[#232730] bg-[#090C11] p-3 text-xs"
              >
                <div>
                  <p className="font-medium">
                    {s.device_label} {s.is_current && "(This Device)"}
                  </p>
                  <p className="text-[#A0A8B8]">
                    {s.ip_addr} · {s.is_locked ? "Locked" : "Active"}
                  </p>
                </div>
                {!s.is_current && (
                  <div className="flex gap-2">
                    <button
                      type="button"
                      onClick={() => void remoteLockSession(s.session_id)}
                      className="rounded border border-[#323846] px-2.5 py-1 text-[11px] hover:bg-[#1F242E]"
                    >
                      Remote Lock
                    </button>
                    <button
                      type="button"
                      onClick={() => void revokeSession(s.session_id)}
                      className="rounded border border-rose-500/50 px-2.5 py-1 text-[11px] text-rose-200 hover:bg-rose-500/15"
                    >
                      Sign Out Device
                    </button>
                  </div>
                )}
              </li>
            ))}
          </ul>
        </section>
      )}

      {/* Tab 2: Sign-In & 2FA Settings */}
      {activeTab === "signin_2fa" && (
        <div className="grid gap-4 lg:grid-cols-2">
          <section className="space-y-3 rounded-xl border border-[#232730] bg-[#0F141C] p-4">
            <h2 className="flex items-center gap-2 text-sm font-semibold">
              <KeyRound className="h-4 w-4 text-[#93C5FD]" />
              Password &amp; Authenticator App
            </h2>
            <p className="text-xs text-[#A0A8B8]">
              Signing in always requires your master password plus an offline 6-digit phone code,
              or a Touch ID passkey.
            </p>
            <div className="flex flex-wrap gap-2">
              <button
                type="button"
                onClick={() => setShowChangePassword(true)}
                className="rounded-lg border border-[#323846] bg-[#181B22] px-3 py-2 text-xs text-[#F3F5F8] hover:bg-[#1F242E]"
              >
                Change Master Password
              </button>
              <button
                type="button"
                onClick={() => void handleStartTotpRepair()}
                className="rounded-lg border border-[#323846] bg-[#181B22] px-3 py-2 text-xs text-[#F3F5F8] hover:bg-[#1F242E]"
              >
                Re-Pair Phone Authenticator
              </button>
            </div>
          </section>

          <section className="space-y-3 rounded-xl border border-[#232730] bg-[#0F141C] p-4">
            <h2 className="flex items-center gap-2 text-sm font-semibold">
              <Lock className="h-4 w-4 text-[#93C5FD]" />
              Session Timeouts
            </h2>
            <div className="grid grid-cols-2 gap-3 text-xs">
              <label className="text-[#A0A8B8]">
                Auto-Lock (minutes)
                <input
                  type="number"
                  min={1}
                  max={240}
                  value={idleMins}
                  onChange={(e) => setIdleMins(Number(e.target.value))}
                  className="mt-1 w-full rounded-lg border border-[#323846] bg-[#090C11] px-2.5 py-2 text-xs text-[#F3F5F8]"
                />
              </label>
              <label className="text-[#A0A8B8]">
                Max Sign-In (hours)
                <input
                  type="number"
                  min={1}
                  max={24}
                  value={maxHours}
                  onChange={(e) => setMaxHours(Number(e.target.value))}
                  className="mt-1 w-full rounded-lg border border-[#323846] bg-[#090C11] px-2.5 py-2 text-xs text-[#F3F5F8]"
                />
              </label>
            </div>
            <button
              type="button"
              onClick={handleSaveSettings}
              className="rounded-lg bg-[#2563EB] px-3 py-1.5 text-xs font-medium text-white hover:bg-[#1D4ED8]"
            >
              Save Timeouts
            </button>
          </section>
        </div>
      )}

      {/* Tab 3: Passkeys */}
      {activeTab === "passkeys" && (
        <section className="rounded-xl border border-[#232730] bg-[#0F141C] p-4">
          <div className="flex items-center justify-between">
            <h2 className="flex items-center gap-2 text-sm font-semibold">
              <Fingerprint className="h-4 w-4 text-[#93C5FD]" />
              Registered Touch ID &amp; Hardware Passkeys
            </h2>
            <button
              type="button"
              onClick={() => setShowPasskeyModal(true)}
              className="rounded-lg bg-[#2563EB] px-3 py-1.5 text-xs font-medium text-white"
            >
              Add Passkey
            </button>
          </div>
          <ul className="mt-3 space-y-2 text-xs">
            {passkeys.map((pk) => (
              <li
                key={pk.credential_id_b64}
                className="flex items-center justify-between rounded-lg border border-[#232730] bg-[#090C11] p-3"
              >
                <div>
                  <p className="font-medium">{pk.label}</p>
                  <p className="text-[#A0A8B8]">
                    Uses: {pk.sign_count ?? 0}{" "}
                    {pk.last_used_at ? `· Last used ${pk.last_used_at.slice(0, 10)}` : ""}
                  </p>
                </div>
                <button
                  type="button"
                  onClick={() => handleDeletePasskey(pk.credential_id_b64)}
                  className="inline-flex items-center gap-1 rounded border border-rose-500/40 px-2.5 py-1 text-[11px] text-rose-200 hover:bg-rose-500/15"
                >
                  <Trash2 className="h-3 w-3" />
                  Remove
                </button>
              </li>
            ))}
            {passkeys.length === 0 && (
              <li className="rounded-lg border border-dashed border-[#232730] p-4 text-center text-[#6E7788]">
                No passkeys registered yet. Add Touch ID for faster sign-in and screen unlock.
              </li>
            )}
          </ul>
        </section>
      )}

      {/* Tab 4: Read-Only Automation Keys */}
      {activeTab === "api_keys" && (
        <section className="rounded-xl border border-[#232730] bg-[#0F141C] p-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h2 className="flex items-center gap-2 text-sm font-semibold">
                <Key className="h-4 w-4 text-[#93C5FD]" />
                Read-Only Automation Keys
              </h2>
              <p className="mt-0.5 text-xs text-[#A0A8B8]">
                Strictly read-only access for status or tax scripts. Never allowed to place trades
                or edit secrets.
              </p>
            </div>
            <button
              type="button"
              onClick={() => setShowApiKeyModal(true)}
              className="rounded-lg bg-[#2563EB] px-3 py-1.5 text-xs font-medium text-white"
            >
              Create Key
            </button>
          </div>
          <ul className="mt-3 space-y-2 text-xs">
            {apiKeys.map((k) => (
              <li
                key={k.key_id}
                className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-[#232730] bg-[#090C11] px-3 py-2.5"
              >
                <div>
                  <span className="font-medium">{k.label}</span>{" "}
                  <span className="font-mono text-[#A0A8B8]">({k.key_prefix}...)</span>
                  <p className="text-[11px] text-[#93C5FD]">{k.scopes.join(", ")}</p>
                </div>
                {k.revoked_at ? (
                  <span className="rounded bg-[#1C2029] px-2 py-0.5 text-[10px] text-[#6E7788]">
                    Revoked
                  </span>
                ) : (
                  <button
                    type="button"
                    onClick={() => void handleRevokeApiKey(k.key_id)}
                    className="rounded border border-rose-500/40 px-2.5 py-1 text-[11px] text-rose-200 hover:bg-rose-500/15"
                  >
                    Revoke
                  </button>
                )}
              </li>
            ))}
            {apiKeys.length === 0 && (
              <li className="rounded-lg border border-dashed border-[#232730] p-4 text-center text-[#6E7788]">
                No read-only automation keys created yet.
              </li>
            )}
          </ul>
        </section>
      )}

      {/* Tab 5: Audit Log */}
      {activeTab === "audit" && (
        <AuditLogTab
          events={events}
          counts={eventCounts}
          category={auditCategory}
          onCategoryChange={setAuditCategory}
          onExportCsv={() => void handleExportCsv()}
          exportedCsv={exportedCsv}
        />
      )}

      {/* Modals */}
      <ChangePasswordModal
        open={showChangePassword}
        onClose={() => setShowChangePassword(false)}
        onChanged={(revokedCount) => {
          setShowChangePassword(false);
          showNotice(`Master password updated. Signed out ${revokedCount} other device(s).`);
          void loadAll();
        }}
      />
      <PasskeyModal
        open={showPasskeyModal}
        username={username}
        onClose={() => setShowPasskeyModal(false)}
        onRegistered={(pk) => {
          setShowPasskeyModal(false);
          setPasskeys((prev) => [pk, ...prev]);
          showNotice(`Passkey "${pk.label}" registered.`);
        }}
      />
      <ApiKeyModal
        open={showApiKeyModal}
        onClose={() => setShowApiKeyModal(false)}
        onCreated={(created) => {
          setApiKeys((prev) => [
            {
              key_id: created.key_id,
              label: created.label,
              key_prefix: created.key_prefix,
              scopes: created.scopes,
            },
            ...prev,
          ]);
          showNotice(`Created read-only key "${created.label}".`);
        }}
      />
      <RevokeOthersModal
        open={showRevokeOthers}
        otherCount={otherSessionsCount}
        onClose={() => setShowRevokeOthers(false)}
        onRevoked={(count) => {
          setShowRevokeOthers(false);
          setSessions((prev) => prev.filter((s) => s.is_current));
          showNotice(`Signed out ${count} other device(s).`);
        }}
      />
      <StepUpReAuthModal
        open={Boolean(pendingStepUp)}
        actionLabel={pendingStepUp?.label ?? ""}
        onCancel={() => setPendingStepUp(null)}
        onConfirm={(code) => {
          const item = pendingStepUp;
          setPendingStepUp(null);
          if (item) {
            void item.action(code).catch((err) => {
              setError(err instanceof ApiProblemError ? err.detail : "Verification failed.");
            });
          }
        }}
      />
    </div>
  );
}
