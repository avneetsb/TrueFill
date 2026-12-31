import { useCallback, useEffect, useState } from "react";
import { AlertOctagon, Bell, ShieldAlert, Wifi } from "lucide-react";
import { Button } from "@/components/ui/button";
import { formatBpsPct, formatPaiseInr } from "@/lib/api";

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

export interface SafetyHeaderProps {
  initialState?: SafetyHeaderMetrics;
  onEmergencyTrip?: (scope: string, mode: "halt" | "cancel" | "flatten") => Promise<void> | void;
  onOpenAlerts?: () => void;
}

export const STALE_DATA_THRESHOLD_MS = 3_000;
export const CASH_RATIO_CRIMSON_BPS = 5_200;

export const DEFAULT_SAFETY_HEADER_STATE: SafetyHeaderMetrics = {
  mode: "PAPER",
  mtmPaise: 145_250,
  netDelta: "+0.12",
  netGamma: "-0.04",
  netVega: "+18.5",
  marginUsedBps: 3_420,
  cashRatioBps: 6_250,
  regimeLabel: "Calm Trend",
  brokers: [
    { name: "Dhan", latencyMs: 14, connected: true },
    { name: "Zerodha", latencyMs: 18, connected: true },
    { name: "Fyers", latencyMs: 22, connected: true },
  ],
  unackedAlerts: 0,
  feedAgeMs: 120,
  killedReason: null,
  premarketRiskStatus: "DERIVED",
  premarketRemainingLossPaise: 10_770_000,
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
  onEmergencyTrip,
  onOpenAlerts,
}: SafetyHeaderProps) {
  const [state, setState] = useState<SafetyHeaderMetrics>(initialState);
  const [modalOpen, setModalOpen] = useState(false);
  const [scope, setScope] = useState("global");
  const [killMode, setKillMode] = useState<"halt" | "cancel" | "flatten">("flatten");
  const [submitting, setSubmitting] = useState(false);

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
          await fetch("/oob-kill/trip", {
            method: "POST",
            headers: { "content-type": "application/json" },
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

  const ribbonStyle =
    state.mode === "LIVE"
      ? { backgroundColor: "#be123c", color: "#ffffff" }
      : state.mode === "PAPER"
        ? { backgroundColor: "#1d4ed8", color: "#ffffff" }
        : { backgroundColor: "#7f1d1d", color: "#ffffff" };

  return (
    <div className="sticky top-0 z-50 w-full shadow-sm" data-testid="safety-header">
      <div
        className="flex flex-wrap items-center justify-between gap-3 px-4 py-2 text-xs font-medium"
        style={ribbonStyle}
      >
        <div className="flex flex-wrap items-center gap-3">
          <span
            className="inline-flex items-center gap-1.5 rounded bg-black/25 px-2.5 py-1 font-bold tracking-wide"
            data-testid="safety-mode-badge"
          >
            <ShieldAlert className="h-3.5 w-3.5" />
            {state.mode === "LIVE"
              ? "LIVE MONEY"
              : state.mode === "PAPER"
                ? "PAPER PRACTICE"
                : "KILLED — TRADING LOCKED"}
          </span>

          <span className="font-mono" data-testid="safety-mtm">
            MTM {formatPaiseInr(state.mtmPaise)}
          </span>

          <span className="hidden font-mono sm:inline" data-testid="safety-greeks">
            Δ {state.netDelta} · Γ {state.netGamma} · ν {state.netVega}
          </span>

          <span className="rounded bg-black/20 px-2 py-0.5 font-mono">
            Margin {formatBpsPct(state.marginUsedBps)}
          </span>

          <span
            data-testid="safety-cash-ratio"
            className={`rounded px-2 py-0.5 font-mono font-semibold ${
              cashRatioDanger ? "bg-rose-950 text-rose-100 ring-1 ring-rose-300" : "bg-black/20"
            }`}
          >
            50:50 Cash {formatBpsPct(state.cashRatioBps)}
          </span>

          <span className="rounded bg-black/20 px-2 py-0.5">Regime: {state.regimeLabel}</span>

          <span
            data-testid="automated-only-badge"
            className="rounded border border-white/30 bg-black/25 px-2 py-0.5 font-semibold"
          >
            Automated Only — Intraday MIS
          </span>

          <span className="flex items-center gap-2" aria-label="Broker latency indicators">
            <Wifi className="h-3.5 w-3.5" />
            {state.brokers.map((b) => (
              <span key={b.name} className="inline-flex items-center gap-1 font-mono">
                <span
                  className={`inline-block h-2 w-2 rounded-full ${
                    b.connected ? "bg-emerald-300" : "bg-amber-300"
                  }`}
                />
                {b.name} {b.latencyMs}ms
              </span>
            ))}
          </span>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={onOpenAlerts}
            aria-label="Open alerts and approvals"
            className="inline-flex min-h-[44px] min-w-[44px] items-center justify-center gap-1 rounded bg-black/20 px-2.5 text-white hover:bg-black/35"
          >
            <Bell className="h-4 w-4" />
            <span className="font-mono">{state.unackedAlerts}</span>
          </button>

          <button
            type="button"
            data-testid="kill-switch-button"
            onClick={() => setModalOpen(true)}
            className="inline-flex min-h-[44px] min-w-[44px] items-center gap-1.5 rounded border-2 border-white bg-[#be123c] px-3.5 py-2 text-xs font-extrabold tracking-wider text-white shadow hover:bg-rose-800"
          >
            <AlertOctagon className="h-4 w-4" />
            KILL SWITCH
          </button>
        </div>
      </div>

      <div
        data-testid="premarket-cas-strip"
        className="flex flex-wrap items-center justify-between gap-2 border-b border-border/60 bg-muted/90 px-4 py-1 text-[11px] text-foreground backdrop-blur"
      >
        <span data-testid="premarket-risk-banner" className="font-medium">
          08:45 IST Pre-Market Risk:{" "}
          <strong
            className={
              state.premarketRiskStatus === "STALE_FAIL_CLOSED"
                ? "text-rose-600"
                : "text-emerald-600"
            }
          >
            {state.premarketRiskStatus === "STALE_FAIL_CLOSED"
              ? "STALE — NEW ENTRIES LOCKED"
              : "DERIVED (Zerodha · Dhan · Fyers)"}
          </strong>{" "}
          · Remaining Daily Loss Headroom{" "}
          <span className="font-mono">
            {formatPaiseInr(state.premarketRemainingLossPaise ?? 10_770_000)}
          </span>
        </span>
        <span
          data-testid="cas-lockout-banner"
          className={
            state.casLockoutActive
              ? "rounded bg-amber-600 px-2 py-0.5 font-bold text-white"
              : "text-muted-foreground"
          }
        >
          {state.casLockoutActive
            ? "CAS Window Lockout Active — New Entries Paused"
            : (state.casLockoutMessage ??
              "Auto-flat armed: 15:00 IST (Equity) · 15:05 IST (F&O) · 22:55 IST (Commodities)")}
        </span>
      </div>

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
          re-arm.
        </div>
      )}

      {modalOpen && (
        <div
          role="dialog"
          aria-modal="true"
          aria-label="Emergency Kill Switch Controls"
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4"
        >
          <div className="w-full max-w-md space-y-4 rounded-lg border border-rose-500 bg-background p-5 text-foreground shadow-xl">
            <h2 className="text-base font-bold text-rose-600">Emergency Kill Switch</h2>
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
    </div>
  );
}
