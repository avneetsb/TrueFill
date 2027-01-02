import { useEffect, useState } from "react";
import {
  api,
  ApiProblemError,
  formatPaiseInr,
  type BrokerAuditEventItemDto,
  type BrokerDescriptorDto,
  type BrokerHubCardDto,
  type BrokerProbeReportResponseDto,
  type BrokerTimelineItemDto,
  type EgressIpCheckResponseDto,
} from "@/lib/api";
import { BrokerProbeDrawer } from "./BrokerProbeDrawer";
import { BrokerSetupWizardModal } from "./BrokerSetupWizardModal";
import { DisconnectBrokerModal } from "./DisconnectBrokerModal";
import { EgressIpStatusBanner } from "./EgressIpStatusBanner";
import { ExecutionModeModal } from "./ExecutionModeModal";
import { OAuthReconnectModal } from "./OAuthReconnectModal";

export interface BrokerHubPageProps {
  liveMode?: boolean;
  initialBrokers?: BrokerHubCardDto[];
  initialIpCheck?: EgressIpCheckResponseDto;
  initialAuditEvents?: BrokerAuditEventItemDto[];
  initialProbeHistory?: BrokerProbeReportResponseDto[];
  initialTimeline?: BrokerTimelineItemDto[];
  vaultDevMemoryMode?: boolean;
  openPositionsCount?: number;
  initialModal?: "none" | "setup" | "rotate" | "reconnect" | "probe" | "mode" | "disconnect";
  initialLoading?: boolean;
  initialError?: string | null;
  oauthCallbackNotice?: { connectedSlug?: string; error?: string } | null;
  viewportHint?: "desktop" | "tablet" | "mobile";
  onNavigateView?: (viewId: string) => void;
  onNotify?: (msg: string) => void;
}

const DEFAULT_BROKERS: BrokerHubCardDto[] = [
  {
    broker_account_id: "01960000-0000-7000-8000-000000000101",
    provider_slug: "dhan",
    display_name: "Dhan",
    role_badge: "F&O Primary",
    segment_lock_subtitle: "Locked to NSE & BSE Futures & Options (NFO/BFO)",
    slots_summary: "4 index chains + 16 F&O · Phone Code",
    execution_mode: "PAPER",
    vault_kv_version: 2,
    credentials_masked: { api_key: "••••7a2f", api_secret: "••••91c0" },
    client_id_masked: "••••9912",
    auth_state: "CONNECTED",
    token_issued_at: "2026-12-31T03:00:00Z",
    token_expires_at: "2027-01-01T00:30:00Z",
    last_probe_status: "PASS",
    last_probe_at: "2026-12-31T03:15:00Z",
    static_ip_verified: true,
    available_cash_paise: 85_000_050,
    collateral_margin_paise: 32_000_000,
    symbols_synced_count: 61_420,
    last_latency_ms: 28,
    rate_limit_used_pct: 22,
    rate_limit_strikes: 0,
    backfill_paused: false,
    order_tag_echo_ok: true,
    cash_ratio_bps: 7265,
    live_depth_label: "L5 + 20-Depth",
    funds_stale_secs: 4,
  },
  {
    broker_account_id: "01960000-0000-7000-8000-000000000102",
    provider_slug: "zerodha",
    display_name: "Zerodha Kite",
    role_badge: "Stocks Primary",
    segment_lock_subtitle: "Locked to NSE & BSE Cash Equities (Intraday MIS)",
    slots_summary: "20 stock slots · Protected by Phone Code",
    execution_mode: "PAPER",
    vault_kv_version: 1,
    credentials_masked: { api_key: "••••4e81", api_secret: "••••b310" },
    client_id_masked: "••••4410",
    auth_state: "CONNECTED",
    token_issued_at: "2026-12-31T03:02:00Z",
    token_expires_at: "2027-01-01T00:30:00Z",
    last_probe_status: "PASS",
    last_probe_at: "2026-12-31T03:15:00Z",
    static_ip_verified: true,
    available_cash_paise: 42_500_000,
    collateral_margin_paise: 15_000_000,
    symbols_synced_count: 18_410,
    last_latency_ms: 34,
    rate_limit_used_pct: 14,
    rate_limit_strikes: 0,
    backfill_paused: false,
    order_tag_echo_ok: true,
    cash_ratio_bps: 7391,
    live_depth_label: "L5 · 3,000/sock",
    funds_stale_secs: 4,
  },
  {
    broker_account_id: "01960000-0000-7000-8000-000000000103",
    provider_slug: "fyers",
    display_name: "Fyers",
    role_badge: "Commodities & Failover",
    segment_lock_subtitle: "Locked to MCX Commodities (Non-Agri MIS)",
    slots_summary: "12 MCX slots · Live quotes · Safe virtual fills",
    execution_mode: "PAPER",
    vault_kv_version: 1,
    credentials_masked: { api_key: "••••6c19", api_secret: "••••f902" },
    client_id_masked: "••••2088",
    auth_state: "RENEWAL_DUE",
    token_issued_at: null,
    token_expires_at: null,
    last_probe_status: "PASS",
    last_probe_at: "2026-12-31T03:10:00Z",
    static_ip_verified: true,
    available_cash_paise: 27_500_000,
    collateral_margin_paise: 10_000_000,
    symbols_synced_count: 4_380,
    last_latency_ms: 36,
    rate_limit_used_pct: 19,
    rate_limit_strikes: 0,
    backfill_paused: false,
    order_tag_echo_ok: true,
    cash_ratio_bps: 7333,
    live_depth_label: "L5 · Standard",
    funds_stale_secs: 6,
  },
];

const DEFAULT_IP_CHECK: EgressIpCheckResponseDto = {
  check_id: "01960000-0000-7000-8000-000000000201",
  observed_ipv4: "203.0.113.10",
  expected_sebi_ipv4: "203.0.113.10",
  source_a_ip: "203.0.113.10",
  source_b_ip: "203.0.113.10",
  is_match: true,
  checked_at: "2026-12-31T03:15:00Z",
};

const DEFAULT_PROBE: BrokerProbeReportResponseDto = {
  probe_id: "01960000-0000-7000-8000-000000000202",
  broker_account_id: "01960000-0000-7000-8000-000000000101",
  provider_slug: "dhan",
  overall_status: "PASS",
  latency_ms: 42,
  available_cash_paise: 85_000_050,
  collateral_margin_paise: 32_000_000,
  created_at: "2026-12-31T03:15:00Z",
  checks: [
    { check_no: 1, label: "Secret Vault Credentials", status: "PASS", detail: "Saved version v2 present", latency_ms: 4 },
    { check_no: 2, label: "Persistent Vault Disk", status: "PASS", detail: "Encrypted disk storage active", latency_ms: 5 },
    { check_no: 3, label: "Daily Session Token", status: "PASS", detail: "Valid until 06:00 IST cutoff", latency_ms: 1 },
    { check_no: 4, label: "Read-Only Profile", status: "PASS", detail: "Account verified read-only", latency_ms: 11 },
    { check_no: 5, label: "Live Cash & Margins", status: "PASS", detail: "Exact paise balance synced", latency_ms: 9 },
    { check_no: 6, label: "Exchange Segments", status: "PASS", detail: "NSE, NFO, BSE active", latency_ms: 2 },
    { check_no: 7, label: "API Speed & Headroom", status: "PASS", detail: "42 ms RTT · headroom OK", latency_ms: 42 },
    { check_no: 8, label: "SEBI Static IP Match", status: "PASS", detail: "203.0.113.10 verified", latency_ms: 12 },
  ],
};

const DEFAULT_TIMELINE: BrokerTimelineItemDto[] = [
  { time_ist: "08:30 IST", label: "Auto-login unlocked Encrypted Vault", status_pill: "DONE", tone: "emerald" },
  { time_ist: "08:31 IST", label: "Zerodha, Dhan & Fyers 2FA sessions issued", status_pill: "2 / 3", tone: "amber" },
  { time_ist: "08:33 IST", label: "84,210 daily contracts & lot sizes synced", status_pill: "VERIFIED", tone: "emerald" },
  { time_ist: "08:45 IST", label: "Live cash & collateral fetched", status_pill: "FRESH", tone: "emerald" },
  { time_ist: "09:15 IST", label: "Live price feeds streaming", status_pill: "ACTIVE", tone: "blue" },
];

const DEFAULT_AUDIT: BrokerAuditEventItemDto[] = [
  {
    event_id: 1,
    broker_account_id: "01960000-0000-7000-8000-000000000101",
    action: "DAILY_SESSION_RENEWED",
    result_code: "OK",
    detail_redacted: "Dhan daily trading session refreshed with zero service restart",
    created_at: "2026-12-31T03:00:00Z",
  },
];

function extractErrorMsg(err: unknown, fallback: string): string {
  if (err instanceof ApiProblemError) {
    return `${err.detail} (${err.code || err.status})`;
  }
  if (err instanceof Error && err.message) {
    return err.message;
  }
  return fallback;
}

function brokerMonogram(slug: string): { letter: string; cls: string } {
  if (slug === "zerodha") return { letter: "Z", cls: "border-[#3B82F6]/45 bg-[#1D4ED8]/20 text-[#93C5FD]" };
  if (slug === "fyers") return { letter: "F", cls: "border-[#F59E0B]/45 bg-[#F59E0B]/20 text-[#FCD34D]" };
  return { letter: "D", cls: "border-[#10B981]/45 bg-[#10B981]/20 text-[#6EE7B7]" };
}

function formatExpiryCountdown(expiresAt?: string | null): string {
  if (!expiresAt) return "Renewal due";
  const ms = new Date(expiresAt).getTime() - Date.now();
  if (ms <= 0) return "Expired";
  const hrs = Math.floor(ms / 3_600_000);
  const mins = Math.floor((ms % 3_600_000) / 60_000);
  return `${hrs}h ${mins}m left`;
}

function orderTagEchoLabel(slug: string): string {
  if (slug === "zerodha") return "PASS (tag)";
  if (slug === "fyers") return "PASS (orderTag)";
  return "PASS (corrId)";
}

export function BrokerHubPage({
  liveMode = false,
  initialBrokers,
  initialIpCheck,
  initialAuditEvents,
  initialProbeHistory,
  initialTimeline,
  vaultDevMemoryMode: initialDevVault = false,
  openPositionsCount = 0,
  initialModal = "none",
  initialLoading = false,
  initialError = null,
  oauthCallbackNotice = null,
  viewportHint = "desktop",
  onNavigateView,
  onNotify,
}: BrokerHubPageProps) {
  const emptyIpCheck: EgressIpCheckResponseDto = {
    check_id: "",
    observed_ipv4: "Not checked",
    expected_sebi_ipv4: "Not configured",
    source_a_ip: "—",
    source_b_ip: "—",
    is_match: false,
    checked_at: "",
  };
  const resolvedBrokers = initialBrokers ?? (liveMode ? [] : DEFAULT_BROKERS);
  const resolvedIpCheck = initialIpCheck ?? (liveMode ? emptyIpCheck : DEFAULT_IP_CHECK);
  const resolvedAuditEvents = initialAuditEvents ?? (liveMode ? [] : DEFAULT_AUDIT);
  const resolvedProbeHistory = initialProbeHistory ?? (liveMode ? [] : [DEFAULT_PROBE]);
  const resolvedTimeline = initialTimeline ?? (liveMode ? [] : DEFAULT_TIMELINE);

  const [brokers, setBrokers] = useState<BrokerHubCardDto[]>(resolvedBrokers);
  const [descriptors, setDescriptors] = useState<BrokerDescriptorDto[]>([]);
  const [ipCheck, setIpCheck] = useState<EgressIpCheckResponseDto>(resolvedIpCheck);
  const [auditEvents, setAuditEvents] = useState<BrokerAuditEventItemDto[]>(resolvedAuditEvents);
  const [probeHistory, setProbeHistory] =
    useState<BrokerProbeReportResponseDto[]>(resolvedProbeHistory);
  const [timeline, setTimeline] = useState<BrokerTimelineItemDto[]>(resolvedTimeline);
  const [devVaultMode, setDevVaultMode] = useState<boolean>(initialDevVault);
  const [selectedSlug, setSelectedSlug] = useState<string>(resolvedBrokers[0]?.provider_slug ?? "dhan");
  const [activeModal, setActiveModal] = useState<
    "none" | "setup" | "rotate" | "reconnect" | "probe" | "mode" | "disconnect"
  >(initialModal);
  const [totpPreview, setTotpPreview] = useState<{ code: string; remaining_secs: number }>({
    code: "482910",
    remaining_secs: 24,
  });
  const [oauthExpiresAt, setOauthExpiresAt] = useState<string | null>(null);
  const [statusBanner, setStatusBanner] = useState<string | null>(
    oauthCallbackNotice?.connectedSlug
      ? `Daily sign-in completed for ${oauthCallbackNotice.connectedSlug}. Live feed resuming cleanly.`
      : null,
  );
  const [modalError, setModalError] = useState<string | null>(null);
  const [dryRunMsg, setDryRunMsg] = useState<string | null>(null);
  const [loading, setLoading] = useState<boolean>(initialLoading);
  const [loadError, setLoadError] = useState<string | null>(initialError);
  const [expiredLinkBanner, setExpiredLinkBanner] = useState<boolean>(
    Boolean(oauthCallbackNotice?.error),
  );
  const [showAuditLog, setShowAuditLog] = useState<boolean>(true);
  const [busy, setBusy] = useState(false);

  const selectedBroker =
    brokers.find((b) => b.provider_slug === selectedSlug) ?? brokers[0] ?? null;
  const connectedCount = brokers.filter((b) => b.auth_state === "CONNECTED").length;
  const configuredCount = brokers.filter((b) => b.vault_kv_version > 0).length;
  const allUnconfigured = brokers.length > 0 && configuredCount === 0;
  const staleBrokers = brokers.filter((b) => (b.funds_stale_secs ?? 0) > 30);
  const failedProbeBrokers = brokers.filter(
    (b) => b.last_probe_status === "FAIL" || b.order_tag_echo_ok === false,
  );
  const fyersCard = brokers.find((b) => b.provider_slug === "fyers");
  const showRateBrake =
    fyersCard != null &&
    ((fyersCard.rate_limit_used_pct ?? 0) >= 75 || (fyersCard.rate_limit_strikes ?? 0) > 0);
  const priorityRenewBroker =
    brokers.find((b) => b.auth_state !== "CONNECTED") ?? brokers[0] ?? null;

  const announce = (msg: string) => {
    setStatusBanner(msg);
    onNotify?.(msg);
  };

  const hydrateFromApi = async () => {
    setLoading(true);
    setLoadError(null);
    try {
      const [listRes, catRes, auditRes] = await Promise.all([
        api.listBrokerCards(),
        api.brokerCatalog().catch(() => ({ providers: [] })),
        api.brokerAuditEvents(25).catch(() => ({ events: [], limit: 25, offset: 0 })),
      ]);
      setBrokers(listRes.brokers);
      setDevVaultMode(listRes.dev_memory_vault_warning);
      if (listRes.latest_egress_ip) setIpCheck(listRes.latest_egress_ip);
      if (listRes.timeline && listRes.timeline.length > 0) setTimeline(listRes.timeline);
      if (catRes.providers.length > 0) setDescriptors(catRes.providers);
      if (auditRes.events.length > 0) setAuditEvents(auditRes.events);
    } catch (err) {
      setLoadError(extractErrorMsg(err, "Could not reach broker login service."));
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    if (!liveMode) return;
    void hydrateFromApi();

    if (typeof window === "undefined" || typeof WebSocket === "undefined") return;
    const proto = window.location.protocol === "https:" ? "wss:" : "ws:";
    const wsUrl = `${proto}//${window.location.host}/ws/v1/brokers/auth-events`;
    let ws: WebSocket | null = null;
    try {
      ws = new WebSocket(wsUrl);
      ws.onmessage = (ev) => {
        try {
          const msg = JSON.parse(String(ev.data)) as {
            brokers?: BrokerHubCardDto[];
            egress_ip?: EgressIpCheckResponseDto | null;
            dev_memory_vault_warning?: boolean;
            timeline?: BrokerTimelineItemDto[];
          };
          if (Array.isArray(msg.brokers)) setBrokers(msg.brokers);
          if (msg.egress_ip) setIpCheck(msg.egress_ip);
          if (typeof msg.dev_memory_vault_warning === "boolean") {
            setDevVaultMode(msg.dev_memory_vault_warning);
          }
          if (Array.isArray(msg.timeline) && msg.timeline.length > 0) {
            setTimeline(msg.timeline);
          }
        } catch {
          // Ignore malformed frame
        }
      };
    } catch {
      // WS optional fallback to REST
    }
    return () => {
      try {
        ws?.close();
      } catch {
        // ignore close errors
      }
    };
  }, [liveMode]);

  const openModalFor = (
    slug: string,
    modal: "setup" | "rotate" | "reconnect" | "probe" | "mode" | "disconnect",
  ) => {
    setSelectedSlug(slug);
    setModalError(null);
    setDryRunMsg(null);
    setActiveModal(modal);
    if (modal === "probe" && liveMode) {
      void api
        .brokerProbeHistory(slug, 10)
        .then((res) => {
          if (res.history.length > 0) setProbeHistory(res.history);
        })
        .catch(() => {});
    }
  };

  const handleVerifyIp = async () => {
    setBusy(true);
    try {
      const latest = await api.verifyEgressIp();
      setIpCheck(latest);
      setBrokers((prev) => prev.map((b) => ({ ...b, static_ip_verified: latest.is_match })));
      announce(`Static IP verified: ${latest.observed_ipv4 || "check failed"}`);
    } catch (err) {
      announce(extractErrorMsg(err, "Static IP re-check failed."));
    } finally {
      setBusy(false);
    }
  };

  const handleRefreshAllFunds = async () => {
    setBusy(true);
    try {
      const results = await Promise.allSettled(
        brokers.map((b) => api.refreshBrokerFunds(b.provider_slug)),
      );
      setBrokers((prev) =>
        prev.map((b, i) => {
          const r = results[i];
          if (r && r.status === "fulfilled") {
            return {
              ...b,
              available_cash_paise: r.value.available_cash_paise,
              collateral_margin_paise: r.value.collateral_margin_paise,
              funds_updated_at: r.value.refreshed_at,
              funds_stale_secs: 0,
            };
          }
          return b;
        }),
      );
      announce("Live cash & collateral balances refreshed across all brokers.");
    } finally {
      setBusy(false);
    }
  };

  const handleSyncAllSymbols = async () => {
    setBusy(true);
    try {
      const results = await Promise.allSettled(
        brokers.map((b) => api.syncBrokerSymbols(b.provider_slug)),
      );
      let total = 0;
      setBrokers((prev) =>
        prev.map((b, i) => {
          const r = results[i];
          if (r && r.status === "fulfilled") {
            total += r.value.symbols_synced;
            return {
              ...b,
              symbols_synced_count: r.value.symbols_synced,
              symbols_synced_at: r.value.synced_at,
            };
          }
          total += b.symbols_synced_count ?? 0;
          return b;
        }),
      );
      announce(`Contract master synced (${total.toLocaleString("en-IN")} total symbols).`);
    } finally {
      setBusy(false);
    }
  };

  const handlePreviewTotp = async (seed: string) => {
    if (!seed.trim()) return;
    try {
      const res = await api.previewBrokerTotp(seed.trim());
      setTotpPreview(res);
      setModalError(null);
    } catch (err) {
      setModalError(extractErrorMsg(err, "Invalid authenticator setup key."));
    }
  };

  const handleDryRun = async (slug: string, fields: Record<string, string>) => {
    setModalError(null);
    setDryRunMsg(null);
    try {
      const res = await api.dryRunBrokerCredentials(slug, fields);
      if (res.totp_preview_code && res.totp_remaining_secs) {
        setTotpPreview({ code: res.totp_preview_code, remaining_secs: res.totp_remaining_secs });
      }
      if (res.ok) {
        setDryRunMsg(res.message);
      } else {
        setModalError(res.message);
      }
    } catch (err) {
      setModalError(extractErrorMsg(err, "Dry-run check failed."));
    }
  };

  const handleSaveCredentials = async (
    slug: string,
    fields: Record<string, string>,
    isRotation: boolean,
    phoneCode: string,
  ) => {
    setModalError(null);
    try {
      const updated = await api.putBrokerCredentials(slug, fields, isRotation, phoneCode);
      setBrokers((prev) =>
        prev.map((b) =>
          b.provider_slug === slug
            ? {
                ...b,
                vault_kv_version: updated.vault_kv_version,
                credentials_masked: { ...b.credentials_masked, ...updated.credentials_masked },
                client_id_masked: updated.credentials_masked.client_id ?? b.client_id_masked,
                auth_state: b.auth_state === "UNCONFIGURED" ? "RENEWAL_DUE" : b.auth_state,
              }
            : b,
        ),
      );
      setActiveModal("none");
      announce(`Saved ${isRotation ? "rotated" : "new"} credentials for ${slug} (write-only).`);
    } catch (err) {
      setModalError(extractErrorMsg(err, "Failed saving credentials to Encrypted Vault."));
    }
  };

  const handleStartSignIn = async (slug: string) => {
    setModalError(null);
    try {
      const res = await api.initiateBrokerSession(slug);
      setOauthExpiresAt(res.expires_at ?? new Date(Date.now() + 300_000).toISOString());
      setExpiredLinkBanner(false);
      if (typeof window !== "undefined" && res.authorize_url) {
        window.open(res.authorize_url, "_blank", "noopener,noreferrer");
      }
      announce(`Opened 1-click sign-in window for ${slug}. Link valid for 5 minutes.`);
    } catch (err) {
      setModalError(extractErrorMsg(err, "Could not initiate broker sign-in."));
    }
  };

  const handleManualPaste = async (slug: string, pasted: string) => {
    setModalError(null);
    try {
      const done = await api.completeManualBrokerSession(slug, pasted);
      setBrokers((prev) =>
        prev.map((b) =>
          b.provider_slug === slug
            ? {
                ...b,
                vault_kv_version: done.vault_kv_version,
                token_expires_at: done.token_expires_at,
                auth_state: "CONNECTED",
              }
            : b,
        ),
      );
      setExpiredLinkBanner(false);
      setActiveModal("none");
      announce(`Manual CAPTCHA recovery completed for ${slug}.`);
    } catch (err) {
      const msg = extractErrorMsg(err, "Manual sign-in failed.");
      if (msg.toLowerCase().includes("expired")) setExpiredLinkBanner(true);
      setModalError(msg);
    }
  };

  const handleRunProbe = async () => {
    if (!selectedBroker) return;
    setBusy(true);
    try {
      const report = await api.probeBroker(selectedBroker.provider_slug);
      setProbeHistory((prev) => [report, ...prev]);
      setBrokers((prev) =>
        prev.map((b) =>
          b.provider_slug === selectedBroker.provider_slug
            ? {
                ...b,
                last_probe_status: report.overall_status,
                last_probe_at: report.created_at,
                last_latency_ms: report.latency_ms,
                available_cash_paise: report.available_cash_paise,
                collateral_margin_paise: report.collateral_margin_paise,
              }
            : b,
        ),
      );
      announce(
        `8-point read-only check completed (${report.overall_status}) for ${selectedBroker.display_name}.`,
      );
    } catch (err) {
      announce(extractErrorMsg(err, "Read-only connection check failed."));
    } finally {
      setBusy(false);
    }
  };

  const handleConfirmMode = async (slug: string, mode: string, phoneCode: string) => {
    setModalError(null);
    try {
      const updated = await api.setBrokerExecutionMode(slug, mode, phoneCode);
      setBrokers((prev) =>
        prev.map((b) =>
          b.provider_slug === slug ? { ...b, execution_mode: updated.execution_mode } : b,
        ),
      );
      setActiveModal("none");
      announce(`Updated trading mode for ${slug} to ${updated.execution_mode}.`);
    } catch (err) {
      setModalError(extractErrorMsg(err, "Execution mode update blocked."));
    }
  };

  const handleConfirmDisconnect = async (slug: string, phoneCode: string) => {
    setModalError(null);
    try {
      await api.deleteBrokerCredentials(slug, phoneCode);
      setBrokers((prev) =>
        prev.map((b) =>
          b.provider_slug === slug
            ? {
                ...b,
                auth_state: "WIPED",
                vault_kv_version: 0,
                credentials_masked: {},
                client_id_masked: "",
                execution_mode: "PAPER",
              }
            : b,
        ),
      );
      setAuditEvents((prev) => [
        {
          event_id: prev.length + 1,
          broker_account_id: selectedBroker?.broker_account_id ?? slug,
          action: "CREDENTIALS_WIPED",
          result_code: "OK",
          detail_redacted: `Broker credentials cleared for ${slug}`,
          created_at: new Date().toISOString(),
        },
        ...prev,
      ]);
      setActiveModal("none");
      announce(`Disconnected and wiped credentials for ${slug}.`);
    } catch (err) {
      setModalError(extractErrorMsg(err, "Disconnect blocked."));
    }
  };

  const handleToggleBackfillPause = async (slug: string, nextPaused: boolean) => {
    try {
      await api.toggleBrokerBackfillPause(slug, nextPaused);
      setBrokers((prev) =>
        prev.map((b) => (b.provider_slug === slug ? { ...b, backfill_paused: nextPaused } : b)),
      );
      announce(
        nextPaused
          ? `Paused historical backfill on ${slug} to reserve order headroom.`
          : `Resumed historical backfill on ${slug}.`,
      );
    } catch (err) {
      announce(extractErrorMsg(err, "Could not update backfill safety brake."));
    }
  };

  const totalSyncedSymbols = brokers.reduce((acc, b) => acc + (b.symbols_synced_count ?? 0), 0);

  return (
    <section
      aria-label="Broker Integration Hub"
      data-viewport-layout={viewportHint}
      className="space-y-5 text-[#F3F5F8]"
    >
      {/* 15.1 Desktop Header */}
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="space-y-1">
          <div className="flex flex-wrap items-center gap-2.5">
            <h2 className="text-xl font-semibold tracking-tight">Broker Hub &amp; Daily Login</h2>
            <span
              className={`rounded-full border px-2.5 py-0.5 font-mono text-[11px] font-semibold ${
                connectedCount === brokers.length && brokers.length > 0
                  ? "border-[#10B981]/40 bg-[#10B981]/15 text-[#6EE7B7]"
                  : "border-[#F59E0B]/40 bg-[#F59E0B]/15 text-[#FCD34D]"
              }`}
            >
              {connectedCount === brokers.length && brokers.length > 0
                ? "ALL 3 BROKERS LOGGED IN"
                : `${connectedCount} / ${brokers.length} BROKERS ONLINE`}
            </span>
          </div>
          <p className="text-xs text-[#A0A8B8]">
            Connect Zerodha, Dhan, and Fyers directly inside TrueFill · Encrypted Vault storage ·
            One-click daily login &amp; SEBI static IP guard
          </p>
        </div>

        <div className="flex flex-wrap gap-2">
          <button
            type="button"
            onClick={() => void handleRefreshAllFunds()}
            disabled={busy}
            className="rounded-lg border border-[#323846] bg-[#121418] px-3 py-1.5 text-xs font-medium text-[#D5DCE6] hover:bg-[#1F242E] disabled:opacity-50"
          >
            Refresh Live Funds
          </button>
          <button
            type="button"
            onClick={() => void handleSyncAllSymbols()}
            disabled={busy}
            className="rounded-lg border border-[#323846] bg-[#121418] px-3 py-1.5 text-xs font-medium text-[#D5DCE6] hover:bg-[#1F242E] disabled:opacity-50"
          >
            Sync All Symbols
          </button>
          <button
            type="button"
            onClick={() => openModalFor(selectedSlug, "setup")}
            className="rounded-lg bg-[#1D4ED8] px-3.5 py-1.5 text-xs font-semibold text-white hover:bg-[#3B82F6]"
          >
            + Configure Broker
          </button>
        </div>
      </div>

      {/* 15.5 Loading Skeleton (Layout reserved · 0 jump) */}
      {loading && (
        <div
          aria-busy="true"
          className="rounded-xl border border-[#232730] bg-[#121418] p-4"
        >
          <div className="mb-3 flex items-center justify-between text-xs">
            <span className="font-medium text-[#93C5FD]">
              Loading State — Checking Encrypted Vault &amp; Live Broker Sessions...
            </span>
            <span className="font-mono text-[#6E7788]">Layout reserved · 0 jump</span>
          </div>
          <div className="grid gap-3 sm:grid-cols-4">
            {[1, 2, 3, 4].map((n) => (
              <div
                key={n}
                className="h-20 animate-pulse rounded-lg border border-[#232730] bg-[#181B22]"
              />
            ))}
          </div>
        </div>
      )}

      {/* 15.5 Recoverable Error & Expired 5m Link Cards */}
      {(loadError || expiredLinkBanner) && (
        <div className="grid gap-4 md:grid-cols-2">
          {loadError && (
            <div
              role="alert"
              className="flex flex-col items-center justify-center rounded-xl border border-[#E11D48]/40 bg-[#121418] p-6 text-center"
            >
              <h3 className="text-sm font-semibold text-[#F3F5F8]">
                Could not reach broker login service
              </h3>
              <p className="mt-1 max-w-sm text-xs text-[#A0A8B8]">{loadError}</p>
              <span className="mt-2 rounded-full border border-[#E11D48]/40 bg-[#BE123C]/15 px-2.5 py-0.5 font-mono text-[10px] font-semibold text-[#FDA4AF]">
                GATEWAY TIMEOUT · RETRY SAFE
              </span>
              <button
                type="button"
                onClick={() => void hydrateFromApi()}
                className="mt-3 rounded-lg bg-[#BE123C] px-3.5 py-1.5 text-xs font-semibold text-white hover:bg-[#E11D48]"
              >
                Retry Connection Check
              </button>
            </div>
          )}

          {expiredLinkBanner && (
            <div
              role="alert"
              className="flex flex-col items-center justify-center rounded-xl border border-dashed border-[#F59E0B]/50 bg-[#121418] p-6 text-center"
            >
              <h3 className="text-sm font-semibold text-[#F3F5F8]">
                One-click login link expired safely
              </h3>
              <p className="mt-1 max-w-sm text-xs text-[#A0A8B8]">
                For your security, each broker login link expires after 5 minutes and can only be
                used once. Start a fresh login to reconnect.
              </p>
              <span className="mt-2 rounded-full border border-[#F59E0B]/40 bg-[#F59E0B]/15 px-2.5 py-0.5 font-mono text-[10px] font-semibold text-[#FCD34D]">
                LOGIN SESSION EXPIRED (5m)
              </span>
              <button
                type="button"
                onClick={() => openModalFor(priorityRenewBroker?.provider_slug ?? "dhan", "reconnect")}
                className="mt-3 rounded-lg bg-[#F59E0B] px-3.5 py-1.5 text-xs font-semibold text-[#0A0B0D] hover:bg-amber-400"
              >
                Start Fresh Broker Login
              </button>
            </div>
          )}
        </div>
      )}

      {/* 15.5 Welcome — First-Time 0/3 Onboarding Hero */}
      {allUnconfigured && (
        <div className="rounded-xl border border-[#3B82F6]/35 bg-[#121418] p-5">
          <div className="mb-3 flex flex-wrap items-center gap-2">
            <h3 className="text-base font-semibold">
              Welcome — Connect Your 3 Indian Brokers in Under 5 Minutes
            </h3>
            <span className="rounded-full border border-[#3B82F6]/40 bg-[#1D4ED8]/15 px-2 py-0.5 font-mono text-[10px] font-semibold text-[#93C5FD]">
              FIRST-TIME SETUP · 0 / 3 SET UP
            </span>
          </div>
          <p className="mb-4 text-xs text-[#A0A8B8]">
            No config files or terminal commands required · Paper Practice works right away even
            before connecting any broker.
          </p>
          <div className="grid gap-3 md:grid-cols-3">
            {brokers.map((b) => (
              <div
                key={`onboard-${b.provider_slug}`}
                className="flex flex-col justify-between rounded-lg border border-[#232730] bg-[#0E1014] p-3.5"
              >
                <div>
                  <div className="flex items-center justify-between">
                    <span className="text-sm font-semibold">{b.display_name}</span>
                    <span className="rounded-full border border-[#323846] px-2 py-0.5 font-mono text-[10px] text-[#A0A8B8]">
                      NOT SET UP
                    </span>
                  </div>
                  <p className="mt-1 text-xs text-[#A0A8B8]">
                    {b.segment_lock_subtitle || b.role_badge}
                  </p>
                </div>
                <button
                  type="button"
                  onClick={() => openModalFor(b.provider_slug, "setup")}
                  className="mt-3 w-full rounded-lg bg-[#1D4ED8] py-1.5 text-xs font-semibold text-white hover:bg-[#3B82F6]"
                >
                  + Set Up {b.display_name}
                </button>
              </div>
            ))}
          </div>
        </div>
      )}

      {/* 15.1 & 15.4 Static IP & Dev Vault Banners */}
      <EgressIpStatusBanner
        ipCheck={ipCheck}
        vaultDevMemoryMode={devVaultMode}
        verifying={busy}
        onVerify={() => void handleVerifyIp()}
        onOpenVault={onNavigateView ? () => onNavigateView("vault") : undefined}
      />

      {statusBanner && (
        <div
          role="status"
          className="rounded-lg border border-[#3B82F6]/40 bg-[#1D4ED8]/15 px-4 py-2 text-xs text-[#93C5FD]"
        >
          {statusBanner}
        </div>
      )}

      {/* 15.4 Conditional Edge-Case Safety Guard Cards */}
      {(showRateBrake || failedProbeBrokers.length > 0 || staleBrokers.length > 0) && (
        <div className="grid gap-4 md:grid-cols-2">
          {showRateBrake && fyersCard && (
            <div className="rounded-xl border border-[#F59E0B]/40 bg-[#121418] p-4 text-xs">
              <div className="mb-2 flex items-center justify-between">
                <span className="font-semibold text-[#FCD34D]">
                  Fyers API Rate-Limit Safety Brake · {fyersCard.rate_limit_used_pct ?? 0}% ·{" "}
                  {fyersCard.rate_limit_strikes ?? 0}/3 STRIKES
                </span>
                <button
                  type="button"
                  onClick={() =>
                    void handleToggleBackfillPause("fyers", !fyersCard.backfill_paused)
                  }
                  className="rounded-md border border-[#323846] px-2.5 py-1 text-[11px] text-[#F3F5F8] hover:bg-[#1F242E]"
                >
                  {fyersCard.backfill_paused ? "Resume Backfill" : "Pause Backfill"}
                </button>
              </div>
              <div className="h-2 w-full overflow-hidden rounded-full bg-[#1C2029]">
                <div
                  className="h-full bg-[#F59E0B]"
                  style={{ width: `${Math.min(100, fyersCard.rate_limit_used_pct ?? 0)}%` }}
                />
              </div>
              <p className="mt-2 text-[11px] text-[#A0A8B8]">
                80% auto-throttle engaged to prevent 3-strike full-day API ban. 20% quota stays
                reserved for emergency exits and cancels.
              </p>
            </div>
          )}

          {failedProbeBrokers.length > 0 && (
            <div className="rounded-xl border border-[#E11D48]/40 bg-[#121418] p-4 text-xs">
              <div className="mb-2 flex items-center justify-between">
                <span className="font-semibold text-[#FDA4AF]">
                  Capability Check Failed — {failedProbeBrokers[0]?.display_name}
                </span>
                <button
                  type="button"
                  onClick={() => openModalFor(failedProbeBrokers[0]!.provider_slug, "probe")}
                  className="rounded-md border border-[#323846] px-2.5 py-1 text-[11px] text-[#F3F5F8] hover:bg-[#1F242E]"
                >
                  Run Diagnostics
                </button>
              </div>
              <p className="text-[11px] text-[#A0A8B8]">
                Live money orders stay blocked until order-tag echo &amp; all 8 read-only checks
                pass cleanly.
              </p>
            </div>
          )}

          {staleBrokers.length > 0 && (
            <div className="rounded-xl border border-[#F59E0B]/40 bg-[#121418] p-4 text-xs md:col-span-2">
              <div className="mb-2 flex flex-wrap items-center justify-between gap-2">
                <span className="font-semibold text-[#FCD34D]">
                  Outdated Live Broker Balance (&gt; 30 Seconds Old)
                </span>
                <button
                  type="button"
                  onClick={() => void handleRefreshAllFunds()}
                  className="rounded-md bg-[#1D4ED8] px-3 py-1 text-[11px] font-semibold text-white hover:bg-[#3B82F6]"
                >
                  Force Refresh Balance
                </button>
              </div>
              <div className="grid gap-2 sm:grid-cols-3">
                {staleBrokers.map((sb) => (
                  <div
                    key={`stale-${sb.provider_slug}`}
                    className="rounded-lg border border-dashed border-[#F59E0B]/50 bg-[#0E1014] p-2.5"
                  >
                    <div className="text-[11px] text-[#FCD34D]">
                      {sb.display_name} (OUTDATED {sb.funds_stale_secs}s)
                    </div>
                    <div className="font-mono text-sm line-through opacity-75">
                      {formatPaiseInr(sb.available_cash_paise)}
                    </div>
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>
      )}

      {/* 15.1 Desktop 4 KPI Summary Tiles */}
      <div className="hidden gap-3 sm:grid sm:grid-cols-2 lg:grid-cols-4">
        <div className="rounded-xl border border-[#232730] bg-[#121418] p-3.5">
          <div className="flex items-center justify-between text-[10px] font-medium uppercase tracking-wide text-[#A0A8B8]">
            <span>Connected Brokers</span>
            <span className="text-[#6EE7B7]">
              {brokers.length > 0 ? Math.round((connectedCount / brokers.length) * 100) : 0}% live
            </span>
          </div>
          <div className="mt-1 font-mono text-2xl font-semibold text-[#6EE7B7] tabular-nums">
            {connectedCount} / {brokers.length} Online
          </div>
          <div className="mt-1 text-[11px] text-[#6E7788]">Zerodha EQ · Dhan F&amp;O · Fyers MCX</div>
        </div>

        <div className="rounded-xl border border-[#232730] bg-[#121418] p-3.5">
          <div className="flex items-center justify-between text-[10px] font-medium uppercase tracking-wide text-[#A0A8B8]">
            <span>Daily Sessions Valid</span>
            <span className="text-[#93C5FD]">Auto 08:30</span>
          </div>
          <div className="mt-1 font-mono text-2xl font-semibold text-[#F3F5F8] tabular-nums">
            {formatExpiryCountdown(selectedBroker?.token_expires_at)}
          </div>
          <div className="mt-1 text-[11px] text-[#6E7788]">Renews daily before 08:45 IST</div>
        </div>

        <div className="rounded-xl border border-[#232730] bg-[#121418] p-3.5">
          <div className="flex items-center justify-between text-[10px] font-medium uppercase tracking-wide text-[#A0A8B8]">
            <span>Whitelisted Static IP</span>
            <span className={ipCheck.is_match ? "text-[#6EE7B7]" : "text-[#FDA4AF]"}>
              {ipCheck.is_match ? "SEBI OK" : "MISMATCH"}
            </span>
          </div>
          <div className="mt-1 font-mono text-xl font-semibold text-[#6EE7B7] tabular-nums">
            {ipCheck.observed_ipv4 || "Unverified"}
          </div>
          <div className="mt-1 text-[11px] text-[#6E7788]">Dual-source egress consensus</div>
        </div>

        <div className="rounded-xl border border-[#232730] bg-[#121418] p-3.5">
          <div className="flex items-center justify-between text-[10px] font-medium uppercase tracking-wide text-[#A0A8B8]">
            <span>Encrypted Vault</span>
            <span className={devVaultMode ? "text-[#FCD34D]" : "text-[#93C5FD]"}>
              {devVaultMode ? "Memory Dev" : "Disk Persist"}
            </span>
          </div>
          <div className="mt-1 font-mono text-2xl font-semibold text-[#93C5FD]">
            {devVaultMode ? "Dev Memory" : "Unlocked"}
          </div>
          <div className="mt-1 text-[11px] text-[#6E7788]">Write-only secrets · Never in browser</div>
        </div>
      </div>

      {/* 15.9 Mobile 390px 1-Tap Quick Reconnect Checklist */}
      <div
        data-testid="mobile-morning-checklist"
        className={`space-y-2.5 rounded-xl border border-[#232730] bg-[#121418] p-3.5 ${
          viewportHint === "mobile" ? "block" : "sm:hidden"
        }`}
      >
        <div className="flex items-center justify-between">
          <h3 className="text-xs font-semibold uppercase tracking-wide text-[#A0A8B8]">
            08:45 IST Mobile Quick Reconnect
          </h3>
          <span className="rounded-full border border-[#10B981]/40 bg-[#10B981]/15 px-2 py-0.5 font-mono text-[10px] text-[#6EE7B7]">
            IP {ipCheck.observed_ipv4}
          </span>
        </div>

        {priorityRenewBroker && (
          <div className="space-y-2 rounded-lg border border-[#F59E0B]/50 bg-[#F59E0B]/10 p-3">
            <div className="flex items-center justify-between">
              <span className="text-xs font-semibold">{priorityRenewBroker.display_name}</span>
              <span className="rounded-full bg-[#F59E0B]/20 px-2 py-0.5 font-mono text-[10px] text-[#FCD34D]">
                Renew 08:45
              </span>
            </div>
            <p className="text-[11px] text-[#D5DCE6]">
              Daily 24h broker login needed before market open (zero restart).
            </p>
            <button
              type="button"
              onClick={() => openModalFor(priorityRenewBroker.provider_slug, "reconnect")}
              className="w-full rounded-lg bg-[#1D4ED8] py-2 text-xs font-semibold text-white hover:bg-[#3B82F6]"
            >
              1-Tap Daily Sign-In
            </button>
          </div>
        )}

        <div className="space-y-2">
          {brokers.map((b) => (
            <div
              key={`mob-${b.provider_slug}`}
              className="flex items-center justify-between rounded-lg border border-[#232730] bg-[#0E1014] px-3 py-2 text-xs"
            >
              <div>
                <div className="font-medium">{b.display_name}</div>
                <div className="font-mono text-[10px] text-[#6EE7B7]">
                  {b.auth_state} · {formatExpiryCountdown(b.token_expires_at)}
                </div>
              </div>
              <button
                type="button"
                onClick={() => openModalFor(b.provider_slug, "reconnect")}
                className="rounded-md bg-[#10B981]/20 px-2.5 py-1 text-[11px] font-semibold text-[#6EE7B7]"
              >
                1-Tap Renew
              </button>
            </div>
          ))}
        </div>
      </div>

      {/* 15.10 Tablet 768px 3-Broker Split */}
      {viewportHint === "tablet" && (
        <div className="grid gap-4 md:grid-cols-2">
          <div className="space-y-2.5 rounded-xl border border-[#232730] bg-[#121418] p-4">
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-semibold">Configured Indian Brokers</h3>
              <span className="rounded-full border border-[#10B981]/40 bg-[#10B981]/15 px-2 py-0.5 font-mono text-[10px] text-[#6EE7B7]">
                Hot-Reload
              </span>
            </div>
            {brokers.map((b) => (
              <div
                key={`tab-${b.provider_slug}`}
                className="flex items-center justify-between rounded-lg border border-[#232730] bg-[#0E1014] px-3 py-2.5 text-xs"
              >
                <div>
                  <div className="font-semibold">{b.display_name}</div>
                  <div className="font-mono text-[11px] text-[#6EE7B7]">
                    {b.client_id_masked || "Not set"} · {formatExpiryCountdown(b.token_expires_at)}
                  </div>
                </div>
                <div className="flex gap-1.5">
                  <button
                    type="button"
                    onClick={() => openModalFor(b.provider_slug, "probe")}
                    className="rounded border border-[#323846] px-2.5 py-1 text-[11px] hover:bg-[#1F242E]"
                  >
                    Probe
                  </button>
                  <button
                    type="button"
                    onClick={() => openModalFor(b.provider_slug, "reconnect")}
                    className="rounded bg-[#1D4ED8] px-2.5 py-1 text-[11px] font-semibold text-white"
                  >
                    Re-Login
                  </button>
                </div>
              </div>
            ))}
          </div>

          <div className="space-y-2.5 rounded-xl border border-[#232730] bg-[#121418] p-4 text-xs">
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-semibold">8-Point Read-Only Probe &amp; Static IP</h3>
              <span className="rounded-full border border-[#3B82F6]/40 bg-[#1D4ED8]/15 px-2 py-0.5 font-mono text-[10px] text-[#93C5FD]">
                8/8 Pass
              </span>
            </div>
            <p className="text-[#A0A8B8]">Zero order calls sent during test.</p>
            <div className="space-y-2 rounded-lg border border-[#232730] bg-[#0E1014] p-3 font-mono">
              <div className="flex justify-between">
                <span className="text-[#A0A8B8]">SEBI Static IPv4</span>
                <span className="text-[#6EE7B7]">{ipCheck.observed_ipv4} Match</span>
              </div>
              <div className="flex justify-between">
                <span className="text-[#A0A8B8]">Profile &amp; Funds Read</span>
                <span className="text-[#6EE7B7]">{selectedBroker?.last_latency_ms ?? 28} ms · OK</span>
              </div>
              <div className="flex justify-between">
                <span className="text-[#A0A8B8]">Segment Entitlements</span>
                <span className="text-[#6EE7B7]">NSE/NFO/BSE/MCX</span>
              </div>
            </div>
          </div>
        </div>
      )}

      {/* 15.1 Desktop 3-Broker Segment-Locked Cards */}
      <div
        className={`grid gap-4 ${
          viewportHint === "tablet" ? "hidden" : "md:grid-cols-2 lg:grid-cols-3"
        }`}
      >
        {brokers.map((b) => {
          const mono = brokerMonogram(b.provider_slug);
          const isLiveArmed = b.execution_mode === "LIVE_ARMED";
          const cashPct = b.cash_ratio_bps != null ? (b.cash_ratio_bps / 100).toFixed(1) : "50.0";
          return (
            <article
              key={b.provider_slug}
              className="flex flex-col justify-between rounded-xl border border-[#232730] bg-[#121418] p-4"
            >
              <div className="space-y-3">
                <div className="flex items-start justify-between gap-2">
                  <div className="flex items-center gap-2.5">
                    <span
                      className={`flex h-7 w-7 items-center justify-center rounded-md border font-mono text-xs font-bold ${mono.cls}`}
                    >
                      {mono.letter}
                    </span>
                    <div>
                      <h3 className="text-sm font-semibold">{b.display_name}</h3>
                      <span className="text-[11px] text-[#A0A8B8]">
                        {b.segment_lock_subtitle || b.role_badge}
                      </span>
                    </div>
                  </div>
                  <span
                    className={`shrink-0 rounded-full border px-2 py-0.5 font-mono text-[10px] font-semibold ${
                      b.auth_state === "CONNECTED"
                        ? "border-[#10B981]/40 bg-[#10B981]/15 text-[#6EE7B7]"
                        : "border-[#F59E0B]/40 bg-[#F59E0B]/15 text-[#FCD34D]"
                    }`}
                  >
                    {b.auth_state === "CONNECTED"
                      ? `LOGGED IN · ${b.last_latency_ms || 30}ms`
                      : b.auth_state}
                  </span>
                </div>

                <div className="space-y-1.5 rounded-lg border border-[#232730] bg-[#0E1014] p-3 text-xs">
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[#A0A8B8]">Client ID &amp; API Key</span>
                    <span className="font-mono text-[#F3F5F8]">
                      {b.client_id_masked || "Not set"} · {b.credentials_masked.api_key ?? "••••"}
                    </span>
                  </div>
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[#A0A8B8]">Daily Session</span>
                    <span className="font-mono text-[#6EE7B7]">
                      {formatExpiryCountdown(b.token_expires_at)} · Auto 08:30
                    </span>
                  </div>
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[#A0A8B8]">Live Cash / Collateral</span>
                    <span className="font-mono font-semibold tabular-nums text-[#F3F5F8]">
                      {formatPaiseInr(b.available_cash_paise)} · {cashPct}% Cash
                    </span>
                  </div>
                  <div className="flex items-center justify-between gap-2">
                    <span className="text-[#A0A8B8]">
                      {b.provider_slug === "fyers" ? "API Rate Brake" : "API Speed Limit"}
                    </span>
                    <span className="font-mono text-[#D5DCE6]">
                      {b.rate_limit_used_pct ?? 18}% · {b.live_depth_label || "L5"}
                    </span>
                  </div>
                </div>

                {/* Clickable Execution Mode Banner */}
                <button
                  type="button"
                  onClick={() => openModalFor(b.provider_slug, "mode")}
                  className={`flex w-full items-center justify-between rounded-lg border px-3 py-2 text-left text-xs transition-colors ${
                    isLiveArmed
                      ? "border-[#E11D48]/45 bg-[#BE123C]/15 hover:bg-[#BE123C]/25"
                      : "border-[#3B82F6]/35 bg-[#1D4ED8]/15 hover:bg-[#1D4ED8]/25"
                  }`}
                >
                  <div>
                    <div
                      className={`font-semibold ${
                        isLiveArmed ? "text-[#FDA4AF]" : "text-[#93C5FD]"
                      }`}
                    >
                      Execution Mode: {isLiveArmed ? "Live Money" : b.execution_mode === "LIVE_DISABLED" ? "Live Disabled" : "Paper Practice"}
                    </div>
                    <div className="text-[11px] text-[#A0A8B8]">
                      {b.slots_summary || "Protected by Phone Code"}
                    </div>
                  </div>
                  <span
                    className={`rounded-full px-2 py-0.5 font-mono text-[10px] font-semibold ${
                      isLiveArmed
                        ? "bg-[#BE123C]/30 text-[#FDA4AF]"
                        : "bg-[#1D4ED8]/30 text-[#93C5FD]"
                    }`}
                  >
                    {isLiveArmed ? "LIVE ON" : b.execution_mode}
                  </span>
                </button>
              </div>

              <div className="mt-3 space-y-2">
                <button
                  type="button"
                  onClick={() => openModalFor(b.provider_slug, "reconnect")}
                  className="w-full rounded-lg bg-[#1D4ED8] py-2 text-xs font-semibold text-white hover:bg-[#3B82F6]"
                >
                  Re-Login with {b.display_name}
                </button>
                <div className="flex flex-wrap gap-1.5">
                  <button
                    type="button"
                    onClick={() => openModalFor(b.provider_slug, "probe")}
                    className="rounded-md border border-[#323846] px-2.5 py-1 text-[11px] text-[#D5DCE6] hover:bg-[#1F242E]"
                  >
                    Test Connection
                  </button>
                  <button
                    type="button"
                    onClick={() =>
                      openModalFor(b.provider_slug, b.vault_kv_version > 0 ? "rotate" : "setup")
                    }
                    className="rounded-md border border-[#323846] px-2.5 py-1 text-[11px] text-[#D5DCE6] hover:bg-[#1F242E]"
                  >
                    {b.vault_kv_version > 0 ? "Rotate Keys" : "Configure Vault"}
                  </button>
                  <button
                    type="button"
                    onClick={() => openModalFor(b.provider_slug, "mode")}
                    className="rounded-md border border-[#3B82F6]/35 px-2.5 py-1 text-[11px] text-[#93C5FD] hover:bg-[#1D4ED8]/20"
                  >
                    Switch Mode
                  </button>
                  <button
                    type="button"
                    onClick={() => openModalFor(b.provider_slug, "disconnect")}
                    className="rounded-md border border-[#E11D48]/35 px-2.5 py-1 text-[11px] text-[#FDA4AF] hover:bg-[#BE123C]/20"
                  >
                    Disconnect
                  </button>
                </div>
              </div>
            </article>
          );
        })}
      </div>

      {/* 15.1 Bottom 2-Column Split: Capabilities Matrix & Morning Login Timeline */}
      <div className="grid gap-4 lg:grid-cols-12">
        <div className="rounded-xl border border-[#232730] bg-[#121418] p-4 lg:col-span-8">
          <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
            <div>
              <h3 className="text-sm font-semibold">
                SEBI Static IP &amp; Verified Broker Capabilities
              </h3>
              <p className="text-[11px] text-[#A0A8B8]">
                Every live order exits through one fixed whitelisted IPv4 address · Checked before
                market open
              </p>
            </div>
            <button
              type="button"
              onClick={() => void handleVerifyIp()}
              className="rounded-lg border border-[#323846] px-3 py-1 text-[11px] font-medium text-[#D5DCE6] hover:bg-[#1F242E]"
            >
              Run Live IP Check
            </button>
          </div>

          <div className="overflow-x-auto">
            <table className="w-full min-w-[520px] text-left text-xs">
              <thead className="border-b border-[#232730] text-[10px] uppercase tracking-wide text-[#6E7788]">
                <tr>
                  <th className="py-2 pr-3">Broker</th>
                  <th className="py-2 pr-3">Order Tag Echo</th>
                  <th className="py-2 pr-3">50:50 Cash Split</th>
                  <th className="py-2 pr-3">Live Depth Feed</th>
                  <th className="py-2">Symbols Synced</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-[#1C2029] font-mono text-[11px]">
                {brokers.map((b) => (
                  <tr key={`cap-${b.provider_slug}`}>
                    <td className="py-2 pr-3 font-sans font-medium text-[#F3F5F8]">
                      {b.display_name}
                    </td>
                    <td
                      className={`py-2 pr-3 ${
                        b.order_tag_echo_ok === false ? "text-[#FDA4AF]" : "text-[#6EE7B7]"
                      }`}
                    >
                      {b.order_tag_echo_ok === false ? "FAIL" : orderTagEchoLabel(b.provider_slug)}
                    </td>
                    <td className="py-2 pr-3 text-[#6EE7B7]">
                      {(b.cash_ratio_bps ?? 5000) >= 5000 ? "PASS" : "WARN"}
                    </td>
                    <td className="py-2 pr-3 text-[#D5DCE6]">{b.live_depth_label || "L5"}</td>
                    <td className="py-2 text-[#A0A8B8]">
                      {(b.symbols_synced_count ?? 0).toLocaleString("en-IN")}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <div className="mt-2 text-[11px] text-[#6E7788]">
            Total synced daily contracts:{" "}
            <span className="font-mono text-[#D5DCE6]">
              {totalSyncedSymbols.toLocaleString("en-IN")}
            </span>
          </div>
        </div>

        <div className="rounded-xl border border-[#232730] bg-[#121418] p-4 lg:col-span-4">
          <div className="mb-3 flex items-center justify-between">
            <h3 className="text-sm font-semibold">Today&apos;s Morning Login &amp; Sync Timeline</h3>
            <span className="rounded-full border border-[#10B981]/35 bg-[#10B981]/10 px-2 py-0.5 font-mono text-[10px] text-[#6EE7B7]">
              ON SCHEDULE
            </span>
          </div>
          <ul className="space-y-2 text-xs">
            {timeline.map((step) => (
              <li
                key={`${step.time_ist}-${step.label}`}
                className="flex items-center justify-between gap-2 rounded-lg border border-[#232730] bg-[#0E1014] px-3 py-2"
              >
                <div className="flex items-center gap-2">
                  <span className="shrink-0 font-mono text-[10px] text-[#93C5FD]">
                    {step.time_ist}
                  </span>
                  <span className="text-[11px] text-[#D5DCE6]">{step.label}</span>
                </div>
                <span
                  className={`shrink-0 rounded-full px-2 py-0.5 font-mono text-[10px] font-semibold ${
                    step.tone === "emerald"
                      ? "bg-[#10B981]/15 text-[#6EE7B7]"
                      : step.tone === "blue"
                        ? "bg-[#1D4ED8]/20 text-[#93C5FD]"
                        : "bg-[#F59E0B]/15 text-[#FCD34D]"
                  }`}
                >
                  {step.status_pill}
                </span>
              </li>
            ))}
          </ul>
        </div>
      </div>

      {/* 15.1 Plain-English Explainer Callout */}
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[#3B82F6]/30 bg-[#1D4ED8]/10 px-4 py-3 text-xs">
        <div className="max-w-3xl space-y-0.5">
          <div className="font-semibold text-[#93C5FD]">What this means in plain English</div>
          <p className="text-[#D5DCE6]/85">
            TrueFill logs into Zerodha, Dhan, and Fyers automatically every trading morning at
            08:30 IST using credentials sealed inside your local Encrypted Vault. Each broker stays
            locked to its own market segment so strategies never route an order to the wrong
            account. If a broker ever shows a login puzzle, you can reconnect in one click right
            here without restarting TrueFill.
          </p>
        </div>
        <button
          type="button"
          onClick={() => setShowAuditLog((v) => !v)}
          className="shrink-0 rounded-lg border border-[#3B82F6]/40 px-3 py-1.5 text-xs font-medium text-[#93C5FD] hover:bg-[#1D4ED8]/20"
        >
          {showAuditLog ? "Hide Login Audit Log" : "View Login Audit Log"}
        </button>
      </div>

      {/* Active Modals & Drawers */}
      <BrokerSetupWizardModal
        open={activeModal === "setup" || activeModal === "rotate"}
        broker={selectedBroker}
        allBrokers={brokers}
        descriptors={descriptors}
        staticIp={ipCheck.observed_ipv4 || ipCheck.expected_sebi_ipv4}
        isRotation={activeModal === "rotate"}
        previewCode={totpPreview.code}
        previewRemainingSecs={totpPreview.remaining_secs}
        errorMessage={modalError}
        dryRunMessage={dryRunMsg}
        onSelectBroker={(slug) => setSelectedSlug(slug)}
        onPreviewTotp={(seed) => void handlePreviewTotp(seed)}
        onDryRun={(slug, fields) => void handleDryRun(slug, fields)}
        onSave={(slug, fields, rot, code) => void handleSaveCredentials(slug, fields, rot, code)}
        onClose={() => setActiveModal("none")}
      />

      <OAuthReconnectModal
        open={activeModal === "reconnect"}
        broker={selectedBroker}
        healthyPeers={brokers.filter(
          (b) => b.provider_slug !== selectedBroker?.provider_slug && b.auth_state === "CONNECTED",
        )}
        errorMessage={modalError}
        stateExpiresAt={oauthExpiresAt}
        onStartBrowserSignIn={(slug) => void handleStartSignIn(slug)}
        onCompleteManualPaste={(slug, pasted) => void handleManualPaste(slug, pasted)}
        onClose={() => setActiveModal("none")}
      />

      <BrokerProbeDrawer
        open={activeModal === "probe"}
        brokerName={selectedBroker?.display_name ?? "Broker"}
        latestProbe={probeHistory[0] ?? null}
        history={probeHistory}
        running={busy}
        onRunProbe={() => void handleRunProbe()}
        onClose={() => setActiveModal("none")}
      />

      <ExecutionModeModal
        open={activeModal === "mode"}
        broker={selectedBroker}
        vaultDevMemoryMode={devVaultMode}
        errorMessage={modalError}
        onConfirmMode={(slug, mode, code) => void handleConfirmMode(slug, mode, code)}
        onClose={() => setActiveModal("none")}
      />

      <DisconnectBrokerModal
        open={activeModal === "disconnect"}
        broker={selectedBroker}
        openPositionsCount={openPositionsCount}
        errorMessage={modalError}
        onConfirmDisconnect={(slug, code) => void handleConfirmDisconnect(slug, code)}
        onClose={() => setActiveModal("none")}
      />

      {/* Redacted Audit Log */}
      {showAuditLog && (
        <div className="rounded-xl border border-[#232730] bg-[#121418] p-4">
          <h3 className="mb-2 text-sm font-semibold">Recent Broker Activity Log (Redacted)</h3>
          <ul className="space-y-1.5 text-xs">
            {auditEvents.map((ev) => (
              <li
                key={ev.event_id}
                className="flex flex-wrap items-center justify-between gap-2 rounded-md border border-[#232730] bg-[#0E1014] px-3 py-2"
              >
                <span className="font-mono text-[#6EE7B7]">{ev.action}</span>
                <span className="text-[#D5DCE6]">{ev.detail_redacted}</span>
                <span className="font-mono text-[#6E7788]">{ev.created_at}</span>
              </li>
            ))}
          </ul>
        </div>
      )}
    </section>
  );
}
