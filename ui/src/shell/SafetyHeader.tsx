import { useCallback, useEffect, useState } from "react";
import {
  AlertOctagon,
  Bell,
  Lock,
  LogOut,
  Menu,
  Moon,
  Palette,
  RefreshCw,
  Search,
  Sun,
} from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  api,
  formatBpsPct,
  formatPaiseInr,
  type HeaderSnapshotDto,
  type RearmPreflightResponseDto,
} from "@/lib/api";
import { TotpCodeInput } from "@/pages/auth/TotpCodeInput";
import { TrueFillLogo } from "./TrueFillLogo";

export type TradingMode = "LIVE" | "PAPER" | "KILLED";

export interface BrokerLatencyDot {
  name: "Dhan" | "Zerodha" | "Fyers";
  latencyMs: number;
  connected: boolean;
}

export interface SafetyHeaderMetrics {
  mode: TradingMode;
  mtmPaise: number;
  netDelta: string;
  netGamma: string;
  netVega: string;
  marginUsedBps: number;
  cashRatioBps: number; // < 5200 (< 52%) highlights crimson warning
  regimeLabel: string;
  brokers: BrokerLatencyDot[];
  unackedAlerts: number;
  feedAgeMs: number; // > 3000 displays STALE DATA / DATA PAUSED ribbon
  killedReason?: string | null;
  premarketRiskStatus?: "DERIVED" | "STALE_FAIL_CLOSED";
  premarketRemainingLossPaise?: number;
  casLockoutActive?: boolean;
  casLockoutMessage?: string;
}

/** Window event carrying a fresh `HeaderSnapshotDto` (dispatched by the stream client). */
export const HEADER_SNAPSHOT_EVENT = "tf:header-snapshot";
const HYDRATION_POLL_MS = 2_000;

function fixedDecimal1e4(v: number): string {
  const n = BigInt(Math.trunc(v));
  const neg = n < 0n;
  const abs = neg ? -n : n;
  const frac = ((abs % 10_000n) / 100n).toString().padStart(2, "0");
  return `${neg ? "-" : "+"}${(abs / 10_000n).toString()}.${frac}`;
}

/** Map the server `HeaderSnapshotDto` onto the header view model (integer math only). */
export function snapshotToMetrics(d: HeaderSnapshotDto): SafetyHeaderMetrics {
  const mode: TradingMode =
    d.safety_state === "KILLED" ? "KILLED" : d.safety_state === "LIVE" ? "LIVE" : "PAPER";
  const names: Record<number, BrokerLatencyDot["name"]> = { 1: "Dhan", 2: "Zerodha", 3: "Fyers" };
  return {
    mode,
    mtmPaise: d.net_mtm_paise,
    netDelta: fixedDecimal1e4(d.net_delta_1e4),
    netGamma: fixedDecimal1e4(d.net_gamma_1e4),
    netVega: fixedDecimal1e4(d.net_vega_paise),
    marginUsedBps: d.margin_used_bps,
    cashRatioBps: d.cash_collateral_ratio_bps,
    regimeLabel: d.market_mood_label,
    brokers: d.brokers
      .filter((b) => names[b.broker_id])
      .map((b) => ({
        name: names[b.broker_id] as BrokerLatencyDot["name"],
        latencyMs: b.ws_rtt_ms,
        connected: b.status !== "DISCONNECTED" && b.status !== "DOWN",
      })),
    unackedAlerts: d.unacked_p0_count + d.unacked_p1_count + d.pending_approvals_count,
    feedAgeMs: d.feed_age_ms,
    killedReason: d.killed_reason ?? null,
    premarketRiskStatus: d.premarket_risk_status === "STALE_FAIL_CLOSED" ? "STALE_FAIL_CLOSED" : "DERIVED",
    premarketRemainingLossPaise: d.premarket_remaining_loss_paise,
    casLockoutActive: d.cas_lockout_active,
    casLockoutMessage: d.cas_lockout_message,
  };
}

export interface SafetyHeaderProps {
  initialState?: SafetyHeaderMetrics;
  /** When true the header hydrates from `GET /api/v1/system/header-snapshot` and live stream events. */
  live?: boolean;
  screenLockedLabel?: string | null;
  onEmergencyTrip?: (scope: string, mode: "halt" | "cancel" | "flatten") => Promise<void> | void;
  onOpenAlerts?: () => void;
  /** Unified top-bar utility controls (mounted inside the single 54px Paper header). */
  onOpenSearch?: () => void;
  colorblind?: boolean;
  onToggleColorblind?: () => void;
  onRefresh?: () => void;
  refreshing?: boolean;
  onLockScreen?: () => void;
  dark?: boolean;
  onToggleTheme?: () => void;
  username?: string;
  onSignOut?: () => void;
  /** Opens the slide-over navigation drawer on mobile and tablet (`< lg`). */
  onOpenMobileMenu?: () => void;
}

export const STALE_DATA_THRESHOLD_MS = 3_000;
export const CASH_RATIO_CRIMSON_BPS = 5_200;

export const DEFAULT_SAFETY_HEADER_STATE: SafetyHeaderMetrics = {
  mode: "PAPER",
  mtmPaise: 0,
  netDelta: "+0.00",
  netGamma: "+0.00",
  netVega: "+0.00",
  marginUsedBps: 0,
  cashRatioBps: 0,
  regimeLabel: "Awaiting live data",
  brokers: [
    { name: "Dhan", latencyMs: 0, connected: false },
    { name: "Zerodha", latencyMs: 0, connected: false },
    { name: "Fyers", latencyMs: 0, connected: false },
  ],
  unackedAlerts: 0,
  feedAgeMs: 0,
  killedReason: null,
  premarketRiskStatus: "STALE_FAIL_CLOSED",
  premarketRemainingLossPaise: 0,
  casLockoutActive: false,
  casLockoutMessage:
    "Auto-flat armed: 15:00 IST (Equity) · 15:05 IST (F&O) · 22:55 IST (Commodities)",
};

/**
 * Persistent Sticky Safety Header (`tf-p2-f10-t1`):
 * - LIVE `#be123c` / PAPER `#1d4ed8` / KILLED lock ribbon
 * - Integer-paise MTM, net Greeks, Margin %, 50:50 cash ratio pill (crimson `< 52%`), Regime pill,
 *   3-broker latency dots (`Dhan`, `Zerodha`, `Fyers`), alert bell, `3,000 ms` `DATA PAUSED` ribbon
 * - Right-pinned `>= 44×44 px` crimson `KILL SWITCH` button (`Shift+Escape` opens Scope/Mode modal;
 *   zero single-key order shortcuts; BroadcastChannel cross-tab sync).
 */
export function SafetyHeader({
  initialState = DEFAULT_SAFETY_HEADER_STATE,
  live = false,
  screenLockedLabel = null,
  onEmergencyTrip,
  onOpenAlerts,
  onOpenSearch,
  colorblind = false,
  onToggleColorblind,
  onRefresh,
  refreshing = false,
  onLockScreen,
  dark = true,
  onToggleTheme,
  username,
  onSignOut,
  onOpenMobileMenu,
}: SafetyHeaderProps) {
  const [state, setState] = useState<SafetyHeaderMetrics>(initialState);
  const [modalOpen, setModalOpen] = useState(false);
  const [scope, setScope] = useState("global");
  const [killMode, setKillMode] = useState<"halt" | "cancel" | "flatten">("flatten");
  const [submitting, setSubmitting] = useState(false);
  const [resumeOpen, setResumeOpen] = useState(false);
  const [hydrationError, setHydrationError] = useState(false);

  // Live hydration: REST poll (2 s) plus stream-pushed snapshots.
  useEffect(() => {
    if (!live) return;
    let cancelled = false;
    const pull = async () => {
      try {
        const snap = await api.headerSnapshot();
        if (!cancelled) {
          setState(snapshotToMetrics(snap));
          setHydrationError(false);
        }
      } catch {
        if (!cancelled) setHydrationError(true);
      }
    };
    void pull();
    const timer = window.setInterval(() => void pull(), HYDRATION_POLL_MS);
    const onPush = (ev: Event) => {
      const detail = (ev as CustomEvent<HeaderSnapshotDto>).detail;
      if (detail) setState(snapshotToMetrics(detail));
    };
    window.addEventListener(HEADER_SNAPSHOT_EVENT, onPush);
    return () => {
      cancelled = true;
      window.clearInterval(timer);
      window.removeEventListener(HEADER_SNAPSHOT_EVENT, onPush);
    };
  }, [live]);

  // Shift+Escape opens the emergency Scope/Mode confirmation modal; zero single-key order shortcuts.
  useEffect(() => {
    const onKeyDown = (ev: KeyboardEvent) => {
      if (ev.shiftKey && ev.key === "Escape") {
        ev.preventDefault();
        setModalOpen(true);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  // Cross-tab BroadcastChannel synchronization for immediate 0 ms kill latch & alert ack updates.
  useEffect(() => {
    if (typeof BroadcastChannel === "undefined") return;
    const ch = new BroadcastChannel("truefill_safety_channel");
    ch.onmessage = (ev: MessageEvent<{ type?: string; reason?: string }>) => {
      if (ev.data?.type === "KILL_LATCH_TRIPPED") {
        setState((prev) => ({
          ...prev,
          mode: "KILLED",
          killedReason: ev.data.reason ?? "Emergency stop active",
        }));
      } else if (ev.data?.type === "ALERTS_ACKED") {
        setState((prev) => ({ ...prev, unackedAlerts: 0 }));
      }
    };
    return () => ch.close();
  }, []);

  const triggerKill = useCallback(
    async (selectedScope: string, selectedMode: "halt" | "cancel" | "flatten") => {
      setSubmitting(true);
      try {
        if (onEmergencyTrip) {
          await onEmergencyTrip(selectedScope, selectedMode);
        } else {
          const csrfMatch =
            typeof document !== "undefined"
              ? document.cookie.match(/(?:^|;\s*)tf_csrf=([^;]+)/)
              : null;
          const headers: Record<string, string> = { "content-type": "application/json" };
          if (csrfMatch?.[1]) {
            headers["x-csrf-token"] = decodeURIComponent(csrfMatch[1]);
          }
          await fetch("/oob-kill/trip", {
            method: "POST",
            credentials: "include",
            headers,
            body: JSON.stringify({
              scope: selectedScope,
              mode: selectedMode,
              channel: "UI_HEADER",
              reason: `Operator safety header ${selectedMode} (${selectedScope})`,
            }),
          });
        }
        setState((prev) => ({
          ...prev,
          mode: "KILLED",
          killedReason: `Emergency ${selectedMode.toUpperCase()} active (${selectedScope})`,
        }));
        if (typeof BroadcastChannel !== "undefined") {
          const ch = new BroadcastChannel("truefill_safety_channel");
          ch.postMessage({
            type: "KILL_LATCH_TRIPPED",
            reason: `Emergency ${selectedMode.toUpperCase()} active`,
          });
          ch.close();
        }
        setModalOpen(false);
      } finally {
        setSubmitting(false);
      }
    },
    [onEmergencyTrip],
  );

  const isStale = state.feedAgeMs > STALE_DATA_THRESHOLD_MS;
  const cashRatioDanger = state.cashRatioBps < CASH_RATIO_CRIMSON_BPS;

  const modeBorderColor =
    state.mode === "LIVE" || state.mode === "KILLED" ? "#be123c" : "#1d4ed8";
  const modeBadgeBg =
    state.mode === "LIVE" || state.mode === "KILLED" ? "#be123c" : "#1d4ed8";
  const connectedBrokerCount = state.brokers.filter((b) => b.connected).length;
  const mtmNegative = state.mtmPaise < 0;
  const mtmColor =
    state.mode === "KILLED"
      ? "text-[#F3F5F8]"
      : isStale
        ? "text-[#6E7788] line-through"
        : state.mtmPaise === 0
          ? "text-[#D5DCE6]"
          : mtmNegative
            ? "text-[#F43F5E]"
            : "text-[#10B981]";

  return (
    <header
      className="sticky top-0 z-50 w-full bg-[#0E1014] text-[#F3F5F8] shadow-sm"
      style={{ borderTop: `2px solid ${modeBorderColor}` }}
      data-testid="safety-header"
    >
      <div className="flex h-[54px] w-full items-center justify-between gap-1.5 border-b border-[#232730] px-2.5 sm:gap-2 sm:px-4">
        <div className="flex min-w-0 items-center gap-1.5 sm:gap-2.5">
          {onOpenMobileMenu && (
            <button
              type="button"
              data-testid="mobile-menu-button"
              aria-label="Open navigation menu"
              onClick={onOpenMobileMenu}
              className="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-md border border-[#232730] bg-[#181B22] text-[#A0A8B8] transition-colors hover:border-[#323846] hover:bg-[#1F242E] hover:text-white lg:hidden"
            >
              <Menu className="h-4 w-4" />
            </button>
          )}
          <div className="flex shrink-0 items-center gap-1.5">
            <TrueFillLogo mode={state.mode} size={20} />
            <span className="hidden text-[13px] font-bold tracking-tight text-[#F3F5F8] sm:inline">
              TrueFill
            </span>
          </div>

          <span
            className="inline-flex shrink-0 items-center gap-1.5 rounded-md px-2 py-1 text-[10px] font-bold tracking-[0.06em] text-white"
            style={{ backgroundColor: modeBadgeBg }}
            data-testid="safety-mode-badge"
          >
            <span className="h-1.5 w-1.5 rounded-full bg-white" aria-hidden="true" />
            <span className="hidden lg:inline">
              {state.mode === "LIVE"
                ? "LIVE REAL MONEY"
                : state.mode === "PAPER"
                  ? "PAPER PRACTICE"
                  : "KILLED — TRADING LOCKED"}
            </span>
            <span className="lg:hidden">
              {state.mode === "LIVE" ? "LIVE" : state.mode === "PAPER" ? "PAPER" : "HALTED"}
            </span>
          </span>

          <div className="hidden h-5 w-px shrink-0 bg-[#232730] sm:block" aria-hidden="true" />

          <div className="flex shrink-0 items-center gap-1.5">
            <span className="hidden text-[10px] font-semibold uppercase tracking-[0.06em] text-[#6E7788] lg:inline">
              P&amp;L
            </span>
            <span
              className={`font-mono text-[12px] font-bold tabular-nums whitespace-nowrap sm:text-[13px] ${mtmColor}`}
              data-testid="safety-mtm"
            >
              <span className="hidden lg:inline">MTM </span>
              {formatPaiseInr(state.mtmPaise)}
            </span>
          </div>

          <div className="hidden h-5 w-px shrink-0 bg-[#232730] 2xl:block" aria-hidden="true" />

          <span
            className="hidden shrink-0 font-mono text-[10px] font-medium tabular-nums text-[#6E7788] whitespace-nowrap 2xl:inline"
            data-testid="safety-greeks"
          >
            Δ {state.netDelta} · Γ {state.netGamma} · ν {state.netVega}
          </span>

          <div className="hidden h-5 w-px shrink-0 bg-[#232730] xl:block" aria-hidden="true" />

          <div className="hidden shrink-0 items-center gap-1.5 xl:flex">
            <span className="rounded-md border border-[#232730] bg-[#181B22] px-1.5 py-0.5 font-mono text-[11px] tabular-nums text-[#D5DCE6] whitespace-nowrap">
              Margin {formatBpsPct(state.marginUsedBps)}
            </span>
            <span
              data-testid="safety-cash-ratio"
              className={`rounded-md border px-1.5 py-0.5 font-mono text-[11px] font-semibold tabular-nums whitespace-nowrap ${
                cashRatioDanger
                  ? "border-[#E11D48]/60 bg-[#BE123C]/15 text-[#FDA4AF]"
                  : "border-[#10B981]/40 bg-[#10B981]/10 text-[#6EE7B7]"
              }`}
            >
              50:50 Cash {formatBpsPct(state.cashRatioBps)}
            </span>
          </div>

          {screenLockedLabel && (
            <span className="hidden shrink-0 rounded-md border border-amber-400/50 bg-amber-500/20 px-1.5 py-0.5 text-[10px] font-semibold text-amber-200 sm:inline">
              {screenLockedLabel}
            </span>
          )}
        </div>

        <div className="flex shrink-0 items-center gap-1.5">
          <span className="hidden shrink-0 items-center gap-1.5 rounded-md border border-[#232730] bg-[#181B22] px-2 py-1 text-[10px] font-semibold text-[#93C5FD] whitespace-nowrap 2xl:inline-flex">
            <span className="h-1.5 w-1.5 rounded-full bg-[#3B82F6]" aria-hidden="true" />
            Regime: {state.regimeLabel}
          </span>

          <div
            aria-label="Broker latency indicators"
            className="hidden shrink-0 items-center gap-2 rounded-md border border-[#232730] bg-[#181B22] px-2 py-1 sm:flex"
          >
            <div className="flex items-center gap-2 xl:hidden">
              <div className="flex items-center gap-1">
                {state.brokers.map((b) => (
                  <span
                    key={b.name}
                    title={`${b.name}: ${b.connected ? `${b.latencyMs}ms` : "Not connected"}`}
                    className={`inline-block h-1.5 w-1.5 rounded-full ${
                      b.connected ? "bg-[#10B981]" : "bg-[#F59E0B]"
                    }`}
                  />
                ))}
              </div>
              <span
                className={`font-mono text-[10px] font-semibold tabular-nums whitespace-nowrap ${
                  connectedBrokerCount === 3 ? "text-[#6EE7B7]" : "text-[#FCD34D]"
                }`}
              >
                {connectedBrokerCount}/3 OK
              </span>
            </div>
            <div className="hidden items-center gap-2.5 xl:flex">
              {state.brokers.map((b) => (
                <span
                  key={b.name}
                  className="inline-flex items-center gap-1 font-mono text-[10px] tabular-nums whitespace-nowrap"
                >
                  <span
                    className={`inline-block h-1.5 w-1.5 rounded-full ${
                      b.connected ? "bg-[#10B981]" : "bg-[#F59E0B]"
                    }`}
                  />
                  <span className="font-sans font-semibold text-[#D5DCE6]">{b.name}</span>
                  <span className="text-[#6E7788]">{b.latencyMs}ms</span>
                </span>
              ))}
            </div>
          </div>

          {onOpenSearch && (
            <button
              type="button"
              onClick={onOpenSearch}
              aria-label="Open command search"
              title="Search (⌘K)"
              className="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-md border border-[#232730] bg-[#181B22] text-[#A0A8B8] transition-colors hover:border-[#323846] hover:bg-[#1F242E] hover:text-white"
            >
              <Search className="h-3.5 w-3.5" />
            </button>
          )}
          {onToggleColorblind && (
            <button
              type="button"
              onClick={onToggleColorblind}
              aria-label="Toggle colorblind palette"
              title={colorblind ? "Palette: Okabe-Ito" : "Palette: Standard"}
              className={`hidden h-8 w-8 shrink-0 items-center justify-center rounded-md border transition-colors md:inline-flex ${
                colorblind
                  ? "border-[#3B82F6]/60 bg-[#1D4ED8]/20 text-[#93C5FD]"
                  : "border-[#232730] bg-[#181B22] text-[#A0A8B8] hover:border-[#323846] hover:bg-[#1F242E] hover:text-white"
              }`}
            >
              <Palette className="h-3.5 w-3.5" />
            </button>
          )}
          {onRefresh && (
            <button
              type="button"
              onClick={onRefresh}
              disabled={refreshing}
              aria-label="Refresh console data"
              title="Refresh"
              className="hidden h-8 w-8 shrink-0 items-center justify-center rounded-md border border-[#232730] bg-[#181B22] text-[#A0A8B8] transition-colors hover:border-[#323846] hover:bg-[#1F242E] hover:text-white disabled:opacity-50 md:inline-flex"
            >
              <RefreshCw className={`h-3.5 w-3.5 ${refreshing ? "animate-spin" : ""}`} />
            </button>
          )}
          {onLockScreen && (
            <button
              type="button"
              onClick={onLockScreen}
              aria-label="Lock Screen"
              title="Lock Screen"
              className="hidden h-8 w-8 shrink-0 items-center justify-center rounded-md border border-[#232730] bg-[#181B22] text-[#A0A8B8] transition-colors hover:border-[#323846] hover:bg-[#1F242E] hover:text-white lg:inline-flex"
            >
              <Lock className="h-3.5 w-3.5" />
            </button>
          )}
          {onToggleTheme && (
            <button
              type="button"
              onClick={onToggleTheme}
              aria-label="Toggle theme"
              title={dark ? "Switch to light theme" : "Switch to dark theme"}
              className="hidden h-8 w-8 shrink-0 items-center justify-center rounded-md border border-[#232730] bg-[#181B22] text-[#A0A8B8] transition-colors hover:border-[#323846] hover:bg-[#1F242E] hover:text-white sm:inline-flex"
            >
              {dark ? <Sun className="h-3.5 w-3.5" /> : <Moon className="h-3.5 w-3.5" />}
            </button>
          )}
          {onSignOut && (
            <button
              type="button"
              onClick={onSignOut}
              aria-label="Sign out"
              title={username ? `Sign out (${username})` : "Sign out"}
              className="hidden h-8 w-8 shrink-0 items-center justify-center rounded-md border border-[#232730] bg-[#181B22] text-[#A0A8B8] transition-colors hover:border-[#323846] hover:bg-[#1F242E] hover:text-white sm:inline-flex"
            >
              <LogOut className="h-3.5 w-3.5" />
            </button>
          )}

          <button
            type="button"
            onClick={onOpenAlerts}
            aria-label="Open alerts and approvals"
            className={`inline-flex h-8 shrink-0 items-center justify-center gap-1 rounded-md border px-2 font-mono text-[11px] font-bold transition-colors ${
              state.unackedAlerts > 0
                ? "border-[#F59E0B]/45 bg-[#F59E0B]/15 text-[#FCD34D] hover:bg-[#F59E0B]/25"
                : "border-[#232730] bg-[#181B22] text-[#6E7788] hover:border-[#323846] hover:text-[#D5DCE6]"
            }`}
          >
            <Bell className="h-3.5 w-3.5" />
            <span className="tabular-nums">{state.unackedAlerts}</span>
          </button>

          <button
            type="button"
            data-testid="kill-switch-button"
            onClick={() => setModalOpen(true)}
            className="inline-flex min-h-[44px] min-w-[44px] shrink-0 items-center gap-1.5 rounded-md border border-[#fb7185] bg-[#be123c] px-2.5 text-[11px] font-bold tracking-[0.05em] text-white shadow transition-colors hover:bg-[#9f1239] lg:px-3"
          >
            <AlertOctagon className="h-3.5 w-3.5" />
            <span className="hidden lg:inline">EMERGENCY STOP</span>
            <span className="lg:hidden">STOP</span>
          </button>
        </div>
      </div>

      <div
        data-testid="premarket-cas-strip"
        className="flex flex-wrap items-center justify-between gap-2 border-b border-[#1C2029] bg-[#121418] px-3 py-1 text-[11px] text-[#A0A8B8] sm:px-4"
      >
        <div className="flex flex-wrap items-center gap-2">
          <span data-testid="premarket-risk-banner" className="font-medium">
            08:45 IST Pre-Market Risk:{" "}
            <strong
              className={
                state.premarketRiskStatus === "STALE_FAIL_CLOSED"
                  ? "text-[#FDA4AF]"
                  : "text-[#6EE7B7]"
              }
            >
              {state.premarketRiskStatus === "STALE_FAIL_CLOSED"
                ? "STALE — NEW ENTRIES LOCKED"
                : "DERIVED (Zerodha · Dhan · Fyers)"}
            </strong>{" "}
            · Remaining Daily Loss Headroom{" "}
            <span className="font-mono tabular-nums text-[#D5DCE6]">
              {formatPaiseInr(state.premarketRemainingLossPaise ?? 0)}
            </span>
          </span>
          <span
            data-testid="automated-only-badge"
            className="hidden rounded border border-[#232730] bg-[#181B22] px-1.5 py-0.5 text-[10px] font-semibold text-[#D5DCE6] lg:inline"
          >
            Automated Only — Intraday MIS
          </span>
        </div>
        <span
          data-testid="cas-lockout-banner"
          className={
            state.casLockoutActive
              ? "rounded bg-amber-600 px-2 py-0.5 font-bold text-white"
              : "truncate text-[#6E7788]"
          }
        >
          {state.casLockoutActive
            ? "CAS Window Lockout Active — New Entries Paused"
            : (state.casLockoutMessage ??
              "Auto-flat armed: 15:00 IST (Equity) · 15:05 IST (F&O) · 22:55 IST (Commodities)")}
        </span>
      </div>

      {live && hydrationError && (
        <div
          role="status"
          data-testid="header-hydration-error"
          className="bg-amber-700 px-4 py-1 text-center text-xs font-semibold text-white"
        >
          Live status is reconnecting — figures shown may be a few seconds old.
        </div>
      )}

      {resumeOpen && (
        <ResumeTradingModal
          onClose={() => setResumeOpen(false)}
          onResumed={() => {
            setResumeOpen(false);
            setState((prev) => ({ ...prev, mode: "PAPER", killedReason: null }));
          }}
        />
      )}

      {isStale && (
        <div
          role="alert"
          data-testid="stale-data-ribbon"
          className="bg-amber-600 px-4 py-1 text-center text-xs font-bold text-white"
        >
          DATA PAUSED — Market feed delayed by {state.feedAgeMs} ms (&gt; 3,000 ms). New entries
          paused automatically.
        </div>
      )}

      {state.mode === "KILLED" && state.killedReason && (
        <div
          role="alert"
          data-testid="killed-lock-ribbon"
          className="bg-rose-950 px-4 py-1 text-center text-xs font-bold text-rose-100"
        >
          TRADING LOCKED: {state.killedReason} — Complete two-step reconciliation and phone code to
          re-arm.{" "}
          <button
            type="button"
            data-testid="resume-trading-button"
            onClick={() => setResumeOpen(true)}
            className="ml-2 min-h-[44px] rounded border border-rose-200 px-3 font-bold underline"
          >
            Resume trading…
          </button>
        </div>
      )}

      {modalOpen && (
        <div
          role="dialog"
          aria-modal="true"
          aria-label="Emergency Stop Controls"
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4"
        >
          <div className="w-full max-w-md space-y-4 rounded-lg border border-rose-500 bg-background p-5 text-foreground shadow-xl">
            <h2 className="text-base font-bold text-rose-600">Emergency Stop</h2>
            <p className="text-xs text-muted-foreground">
              Zero phone code required to stop trading immediately (Shift+Escape).
            </p>
            <div className="grid grid-cols-2 gap-3 text-xs">
              <label className="space-y-1">
                <span className="font-semibold">Scope</span>
                <select
                  value={scope}
                  onChange={(e) => setScope(e.target.value)}
                  className="w-full rounded border bg-background px-2 py-1.5"
                >
                  <option value="global">All Accounts (Global)</option>
                  <option value="broker:1">Dhan F&amp;O Only</option>
                  <option value="broker:2">Zerodha Equities Only</option>
                  <option value="broker:3">Fyers Commodities Only</option>
                </select>
              </label>
              <label className="space-y-1">
                <span className="font-semibold">Action</span>
                <select
                  value={killMode}
                  onChange={(e) => setKillMode(e.target.value as "halt" | "cancel" | "flatten")}
                  className="w-full rounded border bg-background px-2 py-1.5"
                >
                  <option value="halt">Halt New Entries</option>
                  <option value="cancel">Cancel Open Orders</option>
                  <option value="flatten">Flatten All Positions</option>
                </select>
              </label>
            </div>
            <div className="flex justify-end gap-2">
              <Button variant="outline" size="sm" onClick={() => setModalOpen(false)}>
                Close
              </Button>
              <Button
                variant="destructive"
                size="sm"
                disabled={submitting}
                onClick={() => void triggerKill(scope, killMode)}
              >
                {submitting ? "Stopping..." : "Confirm Emergency Stop"}
              </Button>
            </div>
          </div>
        </div>
      )}
    </header>
  );
}


interface ResumeTradingModalProps {
  onClose: () => void;
  onResumed: () => void;
}

/** Two-step resume: (1) read-only safety checklist, (2) phone code + reason, then re-arm in practice mode. */
function ResumeTradingModal({ onClose, onResumed }: ResumeTradingModalProps) {
  const [pre, setPre] = useState<RearmPreflightResponseDto | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [code, setCode] = useState("");
  const [reason, setReason] = useState("");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    let cancelled = false;
    api
      .rearmPreflight("global:all")
      .then((r) => {
        if (!cancelled) setPre(r);
      })
      .catch(() => {
        if (!cancelled) setErr("Could not run the safety checks. Try again in a moment.");
      });
    return () => {
      cancelled = true;
    };
  }, []);

  const allPassed = pre !== null && (pre.checks ?? []).every((c) => c.passed);
  const canConfirm = allPassed && code.length === 6 && reason.trim().length >= 8 && !busy;

  const confirm = async () => {
    if (!pre) return;
    setBusy(true);
    setErr(null);
    try {
      await api.rearmConfirm({
        rearm_challenge_id: pre.rearm_challenge_id,
        recon_snapshot_hash_hex: pre.recon_snapshot_hash_hex,
        reason: reason.trim(),
        resume_mode: "PAPER",
        totp_code: code,
      });
      onResumed();
    } catch {
      setErr("That code was not accepted. Check your authenticator and try again.");
    } finally {
      setBusy(false);
    }
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Resume trading"
      data-testid="resume-trading-modal"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4"
    >
      <div className="w-full max-w-md space-y-3 rounded-lg border border-border bg-background p-5 text-foreground shadow-xl">
        <h2 className="text-base font-bold">Resume trading</h2>
        <p className="text-xs text-muted-foreground">
          Step 1 — safety checks. Step 2 — confirm with your phone code. Trading resumes in practice
          mode; switch to live separately.
        </p>
        <ul className="space-y-1 text-xs" data-testid="resume-checklist">
          {(pre?.checks ?? []).map((c) => (
            <li key={c.check_id} className="flex items-start gap-2">
              <span aria-hidden>{c.passed ? "✓" : "✗"}</span>
              <span>
                <strong>{c.label}</strong> — {c.detail}
              </span>
            </li>
          ))}
          {!pre && !err && <li>Running safety checks…</li>}
        </ul>
        {pre && (
          <div className="space-y-2">
            <TotpCodeInput value={code} onChange={setCode} autoFocus />
            <label className="block text-xs font-semibold">
              Why is it safe to resume?
              <input
                value={reason}
                onChange={(e) => setReason(e.target.value)}
                className="mt-1 w-full rounded border bg-background px-2 py-1.5 font-normal"
              />
            </label>
          </div>
        )}
        {err && (
          <p role="alert" className="text-xs text-rose-500">
            {err}
          </p>
        )}
        <div className="flex justify-end gap-2">
          <Button variant="outline" size="sm" onClick={onClose}>
            Cancel
          </Button>
          <Button size="sm" disabled={!canConfirm} onClick={() => void confirm()}>
            {busy ? "Resuming…" : "Resume in practice mode"}
          </Button>
        </div>
      </div>
    </div>
  );
}
