import {
  formatBpsPct,
  formatPaiseCompactInr,
  formatPaiseInr,
  type BrokerSlotScalingDto,
} from "@/lib/api";

const STATUS_STYLE: Record<string, string> = {
  CONNECTED: "bg-emerald-500/15 text-emerald-300",
  DEGRADED: "bg-amber-500/15 text-amber-300",
  DISCONNECTED: "bg-rose-500/15 text-rose-300",
  DOWN: "bg-rose-500/15 text-rose-300",
};

export interface BrokerCardProps {
  broker: BrokerSlotScalingDto;
  onOpenHub: () => void;
  onOpenHistory: () => void;
}

/** One segment-locked broker card (Dhan F&O, Zerodha Equities, Fyers Commodities). */
export function BrokerCard({ broker, onOpenHub, onOpenHistory }: BrokerCardProps) {
  const needsLogin = broker.status === "DISCONNECTED" || broker.status === "DOWN";
  return (
    <article
      data-testid={`broker-card-${broker.broker_id}`}
      className="space-y-2 rounded-xl border border-[#232730] bg-[#0E1014] p-4 text-[#F3F5F8]"
    >
      <header className="flex items-start justify-between gap-2">
        <div>
          <h3 className="text-sm font-semibold">{broker.display_label}</h3>
          <p className="text-[11px] text-[#A0A8B8]">{broker.segment_label}</p>
        </div>
        <span className={`rounded px-2 py-0.5 text-[11px] font-semibold ${STATUS_STYLE[broker.status] ?? "bg-[#181B22] text-[#A0A8B8]"}`}>
          {broker.status === "CONNECTED" ? "Connected" : broker.status === "DEGRADED" ? "Slow" : "Not connected"}
        </span>
      </header>
      <dl className="grid grid-cols-2 gap-x-3 gap-y-1 text-xs">
        <dt className="text-[#A0A8B8]">Cash</dt>
        <dd className="text-right font-mono">{formatPaiseCompactInr(broker.live_cash_paise)}</dd>
        <dt className="text-[#A0A8B8]">Free to use</dt>
        <dd className="text-right font-mono">{formatPaiseCompactInr(broker.free_margin_paise)}</dd>
        <dt className="text-[#A0A8B8]">Margin used</dt>
        <dd className="text-right font-mono">{formatBpsPct(broker.margin_used_bps)}</dd>
        <dt className="text-[#A0A8B8]">Open result</dt>
        <dd className={`text-right font-mono ${broker.open_pnl_paise < 0 ? "text-rose-400" : "text-emerald-400"}`}>
          {formatPaiseInr(broker.open_pnl_paise)}
        </dd>
        <dt className="text-[#A0A8B8]">Connection speed</dt>
        <dd className="text-right font-mono">{broker.ws_rtt_ms} ms</dd>
        <dt className="text-[#A0A8B8]">Size scaling</dt>
        <dd className="text-right font-mono">{broker.scaling_pct}% · {broker.current_scale_step}</dd>
      </dl>
      <p className="text-[11px] text-[#A0A8B8]">{broker.plain_explainer}</p>
      {broker.degraded_notice && (
        <p role="status" className="rounded bg-amber-500/10 p-2 text-[11px] text-amber-200">
          {broker.degraded_notice}
        </p>
      )}
      {broker.capital_stale && (
        <p role="status" className="rounded bg-amber-500/10 p-2 text-[11px] text-amber-200">
          Balance is out of date — new entries are paused until it refreshes.
        </p>
      )}
      {broker.house_money_locked && (
        <p className="text-[11px] text-emerald-300">Profits from today are protected from being re-risked.</p>
      )}
      <div className="flex flex-wrap gap-1">
        {broker.compliance_badges.map((b) => (
          <span key={b} className="rounded border border-[#323846] px-1.5 py-0.5 text-[10px] text-[#A0A8B8]">
            {b}
          </span>
        ))}
      </div>
      <div className="flex gap-2">
        {needsLogin && (
          <button type="button" onClick={onOpenHub} className="min-h-[44px] flex-1 rounded bg-blue-600 text-xs font-semibold text-white">
            Log in again
          </button>
        )}
        <button type="button" onClick={onOpenHistory} className="min-h-[44px] flex-1 rounded border border-[#323846] text-xs">
          Balance history
        </button>
      </div>
    </article>
  );
}

export interface BrokerCardsProps {
  brokers: BrokerSlotScalingDto[];
  onOpenHub: () => void;
  onOpenHistory: () => void;
}

export function BrokerCards({ brokers, onOpenHub, onOpenHistory }: BrokerCardsProps) {
  return (
    <section aria-label="Your three brokers" className="grid gap-3 md:grid-cols-3">
      {brokers.map((b) => (
        <BrokerCard key={b.broker_id} broker={b} onOpenHub={onOpenHub} onOpenHistory={onOpenHistory} />
      ))}
    </section>
  );
}
