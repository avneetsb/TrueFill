import { useEffect, useRef, useState, type ReactNode } from "react";
import {
  api,
  formatPaiseInr,
  formatPrice1e4,
  type BrokerBalanceHistoryDto,
  type PositionSummaryDto,
} from "@/lib/api";
import { TotpCodeInput } from "@/pages/auth/TotpCodeInput";
import { SparkBars } from "./HomeSvgCharts";

export interface ModalShellProps {
  title: string;
  onClose: () => void;
  children: ReactNode;
  side?: "center" | "right";
  testId?: string;
}

/** Accessible dialog shell: Escape closes, focus moves inside, backdrop click closes. */
export function ModalShell({ title, onClose, children, side = "center", testId }: ModalShellProps) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    ref.current?.focus();
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !e.shiftKey) onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);
  return (
    <div
      className={`fixed inset-0 z-50 flex bg-black/60 p-4 ${side === "right" ? "justify-end" : "items-center justify-center"}`}
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div
        ref={ref}
        tabIndex={-1}
        role="dialog"
        aria-modal="true"
        aria-label={title}
        data-testid={testId}
        className={`space-y-3 overflow-y-auto rounded-xl border border-[#323846] bg-[#12151C] p-5 text-[#F3F5F8] shadow-2xl outline-none ${
          side === "right" ? "h-full w-full max-w-md" : "w-full max-w-md"
        }`}
      >
        <div className="flex items-center justify-between">
          <h2 className="text-base font-semibold">{title}</h2>
          <button
            type="button"
            onClick={onClose}
            aria-label="Close"
            className="min-h-[44px] min-w-[44px] rounded border border-[#323846] text-xs text-[#A0A8B8]"
          >
            ✕
          </button>
        </div>
        {children}
      </div>
    </div>
  );
}

/** Parse a rupee string like `24,500.25` into an integer `Price(1e-4)` without float math. */
export function parseRupeesTo1e4(input: string): number | null {
  const m = /^\s*(\d{1,9})(?:\.(\d{0,4}))?\s*$/.exec(input.replace(/,/g, ""));
  if (!m) return null;
  const whole = BigInt(m[1] as string);
  const frac = BigInt(((m[2] ?? "") + "0000").slice(0, 4));
  const v = whole * 10_000n + frac;
  return v > 0n ? Number(v) : null;
}

interface ActionProps {
  onClose: () => void;
  onDone: (message: string) => void;
}

export interface ModeSwitchModalProps extends ActionProps {
  current: "PAPER" | "LIVE";
}

/** Practice ⇄ live switch. Going live needs a 6-digit phone code (`18.x` safety modal). */
export function ModeSwitchModal({ current, onClose, onDone }: ModeSwitchModalProps) {
  const target = current === "LIVE" ? "PAPER" : "LIVE";
  const [code, setCode] = useState("");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const needsCode = target === "LIVE";
  const submit = async () => {
    setBusy(true);
    setErr(null);
    try {
      await api.switchTradingMode(target, needsCode ? code : undefined);
      onDone(target === "LIVE" ? "Live trading is now on." : "Switched to practice mode.");
    } catch {
      setErr("Could not switch mode. Check your phone code and try again.");
    } finally {
      setBusy(false);
    }
  };
  return (
    <ModalShell
      title={target === "LIVE" ? "Switch to live trading" : "Switch to practice mode"}
      onClose={onClose}
      testId="mode-switch-modal"
    >
      <p className="text-xs text-[#A0A8B8]">
        {target === "LIVE"
          ? "Live mode uses real money. Every order still passes your safety limits and needs a valid promotion certificate."
          : "Practice mode uses simulated money only. Open live positions are not affected by this switch."}
      </p>
      {needsCode && <TotpCodeInput value={code} onChange={setCode} autoFocus />}
      {err && (
        <p role="alert" className="text-xs text-rose-400">
          {err}
        </p>
      )}
      <div className="flex justify-end gap-2">
        <button type="button" onClick={onClose} className="min-h-[44px] rounded border border-[#323846] px-4 text-xs">
          Cancel
        </button>
        <button
          type="button"
          disabled={busy || (needsCode && code.length !== 6)}
          onClick={() => void submit()}
          className="min-h-[44px] rounded bg-blue-600 px-4 text-xs font-semibold text-white disabled:opacity-50"
        >
          {busy ? "Switching…" : `Switch to ${target === "LIVE" ? "live" : "practice"}`}
        </button>
      </div>
    </ModalShell>
  );
}

export interface ClosePositionModalProps extends ActionProps {
  position: PositionSummaryDto;
}

/** Close one position (risk-reducing; protective hedge legs exit last). Live mode needs a phone code. */
export function ClosePositionModal({ position, onClose, onDone }: ClosePositionModalProps) {
  const live = position.mode === "LIVE";
  const [code, setCode] = useState("");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const submit = async () => {
    setBusy(true);
    setErr(null);
    try {
      const ack = await api.closePosition(position.position_id, live ? code : undefined, "Closed from Home");
      onDone(`Exit order ${ack.exit_order_ref} sent.`);
    } catch {
      setErr("Could not close this position. Nothing was changed.");
    } finally {
      setBusy(false);
    }
  };
  return (
    <ModalShell title={`Close ${position.symbol}`} onClose={onClose} testId="close-position-modal">
      <p className="text-xs text-[#A0A8B8]">{position.hedge_protection_note}</p>
      <p className="text-xs">
        Open result now: <strong>{formatPaiseInr(position.open_pnl_paise)}</strong>
      </p>
      {live && <TotpCodeInput value={code} onChange={setCode} autoFocus />}
      {err && (
        <p role="alert" className="text-xs text-rose-400">
          {err}
        </p>
      )}
      <div className="flex justify-end gap-2">
        <button type="button" onClick={onClose} className="min-h-[44px] rounded border border-[#323846] px-4 text-xs">
          Keep open
        </button>
        <button
          type="button"
          disabled={busy || (live && code.length !== 6)}
          onClick={() => void submit()}
          className="min-h-[44px] rounded bg-rose-700 px-4 text-xs font-semibold text-white disabled:opacity-50"
        >
          {busy ? "Closing…" : "Close position"}
        </button>
      </div>
    </ModalShell>
  );
}

export interface TightenStopModalProps extends ActionProps {
  position: PositionSummaryDto;
}

/** Tighten-only stop: the server rejects any move that loosens protection. */
export function TightenStopModal({ position, onClose, onDone }: TightenStopModalProps) {
  const [value, setValue] = useState("");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const parsed = parseRupeesTo1e4(value);
  const submit = async () => {
    if (parsed === null) return;
    setBusy(true);
    setErr(null);
    try {
      await api.tightenStop(position.position_id, parsed, "Tightened from Home");
      onDone(`Stop on ${position.symbol} tightened.`);
    } catch {
      setErr("That stop would loosen protection or is outside the allowed range.");
    } finally {
      setBusy(false);
    }
  };
  return (
    <ModalShell title={`Tighten stop · ${position.symbol}`} onClose={onClose} testId="tighten-stop-modal">
      <p className="text-xs text-[#A0A8B8]">
        Current stop {formatPrice1e4(position.stop_1e4)}. You can only move it closer to the current
        price {formatPrice1e4(position.live_1e4)}.
      </p>
      <label className="block text-xs font-semibold">
        New stop (₹)
        <input
          inputMode="decimal"
          value={value}
          onChange={(e) => setValue(e.target.value)}
          className="mt-1 w-full rounded border border-[#323846] bg-[#0A0B0D] px-2 py-2 font-mono text-sm"
        />
      </label>
      {err && (
        <p role="alert" className="text-xs text-rose-400">
          {err}
        </p>
      )}
      <div className="flex justify-end gap-2">
        <button type="button" onClick={onClose} className="min-h-[44px] rounded border border-[#323846] px-4 text-xs">
          Cancel
        </button>
        <button
          type="button"
          disabled={busy || parsed === null}
          onClick={() => void submit()}
          className="min-h-[44px] rounded bg-blue-600 px-4 text-xs font-semibold text-white disabled:opacity-50"
        >
          {busy ? "Saving…" : "Tighten stop"}
        </button>
      </div>
    </ModalShell>
  );
}

export interface RiskLimitsDrawerProps extends ActionProps {
  currentCapPaise: number;
  currentSlippageBps: number;
}

/** Side drawer to tighten (never loosen) the daily loss cap and max slippage. */
export function RiskLimitsDrawer({ currentCapPaise, currentSlippageBps, onClose, onDone }: RiskLimitsDrawerProps) {
  const [cap, setCap] = useState("");
  const [slip, setSlip] = useState("");
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const capPaise = (() => {
    const v = parseRupeesTo1e4(cap);
    return v === null ? undefined : Math.trunc(v / 100);
  })();
  const slipBps = /^\d{1,4}$/.test(slip) ? Number.parseInt(slip, 10) : undefined;
  const submit = async () => {
    setBusy(true);
    setErr(null);
    try {
      await api.tightenRiskLimits(capPaise, slipBps);
      onDone("Risk limits tightened.");
    } catch {
      setErr("Limits can only be tightened here. Loosening needs a phone code in Risk & Rules.");
    } finally {
      setBusy(false);
    }
  };
  return (
    <ModalShell title="Tighten risk limits" side="right" onClose={onClose} testId="risk-limits-drawer">
      <p className="text-xs text-[#A0A8B8]">
        Daily loss cap now {formatPaiseInr(currentCapPaise)} · max slippage {currentSlippageBps} bps.
      </p>
      <label className="block text-xs font-semibold">
        New daily loss cap (₹)
        <input value={cap} onChange={(e) => setCap(e.target.value)} inputMode="decimal"
          className="mt-1 w-full rounded border border-[#323846] bg-[#0A0B0D] px-2 py-2 font-mono text-sm" />
      </label>
      <label className="block text-xs font-semibold">
        New max slippage (bps)
        <input value={slip} onChange={(e) => setSlip(e.target.value)} inputMode="numeric"
          className="mt-1 w-full rounded border border-[#323846] bg-[#0A0B0D] px-2 py-2 font-mono text-sm" />
      </label>
      {err && <p role="alert" className="text-xs text-rose-400">{err}</p>}
      <button
        type="button"
        disabled={busy || (capPaise === undefined && slipBps === undefined)}
        onClick={() => void submit()}
        className="min-h-[44px] w-full rounded bg-blue-600 text-xs font-semibold text-white disabled:opacity-50"
      >
        {busy ? "Saving…" : "Apply tighter limits"}
      </button>
    </ModalShell>
  );
}

export interface BalanceHistoryDrawerProps {
  onClose: () => void;
}

/** 7-day broker balance history drawer (`02.4`). */
export function BalanceHistoryDrawer({ onClose }: BalanceHistoryDrawerProps) {
  const [data, setData] = useState<BrokerBalanceHistoryDto | null>(null);
  const [err, setErr] = useState(false);
  useEffect(() => {
    let cancelled = false;
    api
      .brokerBalanceHistory(7)
      .then((d) => !cancelled && setData(d))
      .catch(() => !cancelled && setErr(true));
    return () => {
      cancelled = true;
    };
  }, []);
  return (
    <ModalShell title="Balance history · last 7 days" side="right" onClose={onClose} testId="balance-history-drawer">
      {err && <p role="alert" className="text-xs text-rose-400">Could not load balance history.</p>}
      {!data && !err && <p className="text-xs text-[#A0A8B8]">Loading…</p>}
      {data && (
        <div className="space-y-3 text-xs">
          <SparkBars label="Free margin by day" values={data.daily_points.map((p) => p.free_margin_paise)} />
          <p>
            Difference from broker statement: <strong>{formatPaiseInr(data.drift_paise)}</strong> · last
            refreshed {data.last_sync_age_secs}s ago
          </p>
          <ul className="space-y-1">
            {data.daily_points.map((p) => (
              <li key={p.label} className="flex justify-between border-b border-[#232730] py-1">
                <span>{p.label}</span>
                <span className="font-mono">{formatPaiseInr(p.free_margin_paise)} free</span>
              </li>
            ))}
          </ul>
        </div>
      )}
    </ModalShell>
  );
}

export interface PositionDrawerProps {
  position: PositionSummaryDto;
  onClose: () => void;
}

/** Position detail drawer: plain-English explainer, legs and Greeks-in-rupees (`02.4`). */
export function PositionDrawer({ position, onClose }: PositionDrawerProps) {
  return (
    <ModalShell title={`${position.symbol} · details`} side="right" onClose={onClose} testId="position-drawer">
      <p className="text-xs text-[#A0A8B8]">{position.plain_explainer}</p>
      <dl className="grid grid-cols-2 gap-2 text-xs">
        <dt>Entry</dt><dd className="font-mono">{formatPrice1e4(position.avg_entry_1e4)}</dd>
        <dt>Now</dt><dd className="font-mono">{formatPrice1e4(position.live_1e4)}</dd>
        <dt>Stop</dt><dd className="font-mono">{formatPrice1e4(position.stop_1e4)}</dd>
        <dt>Target</dt><dd className="font-mono">{formatPrice1e4(position.target_1e4)}</dd>
        <dt>Most you can lose</dt><dd className="font-mono">{formatPaiseInr(position.max_risk_paise)}</dd>
        <dt>Slippage</dt><dd className="font-mono">{position.slippage_bps} bps · {formatPaiseInr(position.slippage_paise)}</dd>
      </dl>
      <ul className="space-y-1 text-xs">
        {position.legs.map((l, i) => (
          <li key={i} className="flex justify-between border-b border-[#232730] py-1">
            <span>{l.instrument_label}{l.is_hedge ? " (protective)" : ""}</span>
            <span className="font-mono">{formatPaiseInr(l.pnl_paise)}</span>
          </li>
        ))}
      </ul>
    </ModalShell>
  );
}
