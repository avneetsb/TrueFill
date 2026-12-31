import React, { useState } from "react";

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
}

export interface SecurityEventRow {
  created_at: string;
  event_type: string;
  ip_addr: string;
  detail_redacted: string;
}

export interface SecuritySessionsPageProps {
  initialSessions?: ActiveSessionItem[];
  initialApiKeys?: ApiKeyItem[];
  initialEvents?: SecurityEventRow[];
  colorblindPalette?: boolean;
  onToggleColorblind?: () => void;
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

export function SecuritySessionsPage({
  initialSessions = DEFAULT_SESSIONS,
  initialApiKeys = [],
  initialEvents = DEFAULT_EVENTS,
  colorblindPalette = false,
  onToggleColorblind,
}: SecuritySessionsPageProps) {
  const [sessions, setSessions] = useState<ActiveSessionItem[]>(initialSessions);
  const [apiKeys, setApiKeys] = useState<ApiKeyItem[]>(initialApiKeys);
  const [events] = useState<SecurityEventRow[]>(initialEvents);
  const [regeneratedCodes, setRegeneratedCodes] = useState<string[] | null>(null);
  const [newKeyLabel, setNewKeyLabel] = useState("");
  const [newKeyScope, setNewKeyScope] = useState("read:metrics");
  const [createdToken, setCreatedToken] = useState<string | null>(null);
  const [exportedCsv, setExportedCsv] = useState<string | null>(null);
  const [passkeyRegistered, setPasskeyRegistered] = useState(false);

  const remoteLockSession = (id: string) => {
    setSessions((prev) =>
      prev.map((s) => (s.session_id === id ? { ...s, is_locked: true } : s)),
    );
  };

  const revokeSession = (id: string) => {
    setSessions((prev) => prev.filter((s) => s.session_id !== id));
  };

  const handleRegenerateCodes = () => {
    setRegeneratedCodes(["NEW1-2026-ABCD", "NEW2-2026-EFGH", "NEW3-2026-JKLM"]);
  };

  const handleCreateReadOnlyKey = (e: React.FormEvent) => {
    e.preventDefault();
    if (!newKeyLabel.trim()) return;
    const token = "tf_ak_readonly_demo_once_only";
    setApiKeys((prev) => [
      ...prev,
      {
        key_id: `key-${prev.length + 1}`,
        label: newKeyLabel.trim(),
        key_prefix: token.slice(0, 12),
        scopes: [newKeyScope],
      },
    ]);
    setCreatedToken(token);
    setNewKeyLabel("");
  };

  const handleExportCsv = () => {
    const rows = [
      "created_at,event_type,ip_addr,detail_redacted",
      ...events.map((ev) => `${ev.created_at},${ev.event_type},${ev.ip_addr},"${ev.detail_redacted}"`),
    ];
    setExportedCsv(rows.join("\n"));
  };

  return (
    <div
      aria-label="Security and Sessions Console"
      className="space-y-4 rounded-xl border border-[#232730] bg-[#090C11] p-4 text-[#F3F5F8]"
    >
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[#232730] bg-[#0F141C] p-4">
        <div>
          <h1 className="text-lg font-semibold">Login, Auth &amp; Security</h1>
          <p className="text-xs text-[#A0A8B8]">
            Manage signed-in devices, Touch ID passkeys, read-only access tokens, and sign-in audit history.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => onToggleColorblind?.()}
            className="rounded-lg border border-[#323846] bg-[#181B22] px-3 py-1.5 text-xs text-[#F3F5F8]"
          >
            Colorblind Palette: {colorblindPalette ? "Okabe-Ito On" : "Standard"}
          </button>
          <button
            type="button"
            onClick={() => setPasskeyRegistered(true)}
            className="rounded-lg border border-[#323846] bg-[#181B22] px-3 py-1.5 text-xs text-[#F3F5F8]"
          >
            Register Touch ID Passkey
          </button>
          <button
            type="button"
            onClick={handleRegenerateCodes}
            className="rounded-lg bg-[#2563EB] px-3 py-1.5 text-xs font-medium text-white"
          >
            Regenerate Recovery Codes
          </button>
        </div>
      </div>

      {passkeyRegistered && (
        <div role="status" className="rounded-lg border border-emerald-500/40 bg-emerald-500/10 p-3 text-xs text-emerald-200">
          Mac Touch ID passkey registered for one-tap sign-in.
        </div>
      )}

      {regeneratedCodes && (
        <div
          role="dialog"
          aria-label="New One-Time Recovery Codes"
          className="rounded-xl border border-amber-500/40 bg-amber-500/10 p-4 text-xs text-amber-100"
        >
          <p className="font-semibold">New One-Time Recovery Codes (Shown Once)</p>
          <div className="mt-2 flex flex-wrap gap-2 font-mono">
            {regeneratedCodes.map((c) => (
              <span key={c} className="rounded border border-amber-500/40 bg-[#090C11] px-2 py-1">
                {c}
              </span>
            ))}
          </div>
        </div>
      )}

      <div className="grid gap-4 lg:grid-cols-2">
        <section className="rounded-xl border border-[#232730] bg-[#0F141C] p-4">
          <h2 className="text-sm font-semibold">Active Devices</h2>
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
                      onClick={() => remoteLockSession(s.session_id)}
                      className="rounded border border-[#323846] px-2 py-1 text-[11px]"
                    >
                      Remote Lock
                    </button>
                    <button
                      type="button"
                      onClick={() => revokeSession(s.session_id)}
                      className="rounded border border-rose-500/50 px-2 py-1 text-[11px] text-rose-200"
                    >
                      Sign Out Device
                    </button>
                  </div>
                )}
              </li>
            ))}
          </ul>
        </section>

        <section className="rounded-xl border border-[#232730] bg-[#0F141C] p-4">
          <h2 className="text-sm font-semibold">Read-Only Automation Keys</h2>
          <p className="mt-1 text-xs text-[#A0A8B8]">
            Strictly read-only access for status or tax scripts. Never allowed to place trades or edit secrets.
          </p>
          <form onSubmit={handleCreateReadOnlyKey} className="mt-3 flex flex-wrap gap-2">
            <input
              aria-label="Key Label"
              placeholder="Monitoring Script"
              value={newKeyLabel}
              onChange={(e) => setNewKeyLabel(e.target.value)}
              className="flex-1 rounded-lg border border-[#323846] bg-[#090C11] px-2.5 py-1.5 text-xs text-[#F3F5F8]"
            />
            <select
              aria-label="Read Scope"
              value={newKeyScope}
              onChange={(e) => setNewKeyScope(e.target.value)}
              className="rounded-lg border border-[#323846] bg-[#090C11] px-2 py-1.5 text-xs text-[#F3F5F8]"
            >
              <option value="read:overview">read:overview</option>
              <option value="read:logs">read:logs</option>
              <option value="read:metrics">read:metrics</option>
              <option value="read:portfolio">read:portfolio</option>
              <option value="read:tax">read:tax</option>
            </select>
            <button
              type="submit"
              className="rounded-lg bg-[#2563EB] px-3 py-1.5 text-xs font-medium text-white"
            >
              Create Key
            </button>
          </form>

          {createdToken && (
            <div className="mt-2 rounded border border-emerald-500/40 bg-emerald-500/10 p-2 font-mono text-[11px] text-emerald-200">
              One-Time Token: {createdToken}
            </div>
          )}

          <ul className="mt-3 space-y-1.5 text-xs">
            {apiKeys.map((k) => (
              <li
                key={k.key_id}
                className="flex items-center justify-between rounded border border-[#232730] bg-[#090C11] px-2.5 py-1.5"
              >
                <span>
                  {k.label} <span className="font-mono text-[#A0A8B8]">({k.key_prefix}...)</span>
                </span>
                <span className="text-[11px] text-[#93C5FD]">{k.scopes.join(", ")}</span>
              </li>
            ))}
          </ul>
        </section>
      </div>

      <section className="rounded-xl border border-[#232730] bg-[#0F141C] p-4">
        <div className="flex items-center justify-between">
          <h2 className="text-sm font-semibold">Security Audit History</h2>
          <button
            type="button"
            onClick={handleExportCsv}
            className="rounded-lg border border-[#323846] bg-[#181B22] px-3 py-1 text-xs text-[#F3F5F8]"
          >
            Export Audit CSV
          </button>
        </div>
        {exportedCsv && (
          <pre
            aria-label="Exported Security CSV"
            className="mt-2 overflow-x-auto rounded border border-[#232730] bg-[#090C11] p-2 font-mono text-[11px] text-[#A0A8B8]"
          >
            {exportedCsv}
          </pre>
        )}
        <ul className="mt-2 space-y-1 text-xs text-[#D5DCE6]">
          {events.map((ev, idx) => (
            <li key={`${ev.created_at}-${idx}`} className="flex justify-between border-b border-[#1C2029] py-1">
              <span>{ev.event_type} — {ev.detail_redacted}</span>
              <span className="font-mono text-[#A0A8B8]">{ev.ip_addr}</span>
            </li>
          ))}
        </ul>
      </section>
    </div>
  );
}
