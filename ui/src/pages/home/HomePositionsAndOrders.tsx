import {
  formatPaiseInr,
  formatPrice1e4,
  type OmsOrderDto,
  type PositionSummaryDto,
} from "@/lib/api";

function pnlClass(v: number): string {
  return v < 0 ? "text-rose-400" : v > 0 ? "text-emerald-400" : "text-[#A0A8B8]";
}

export interface PositionsPanelProps {
  positions: PositionSummaryDto[];
  totalOpenPnlPaise: number;
  onClose: (p: PositionSummaryDto) => void;
  onTighten: (p: PositionSummaryDto) => void;
  onDetails: (p: PositionSummaryDto) => void;
}

/** Open positions: table on desktop, stacked cards on mobile. Only risk-reducing actions exist. */
export function PositionsPanel({ positions, totalOpenPnlPaise, onClose, onTighten, onDetails }: PositionsPanelProps) {
  return (
    <section aria-label="Open positions" data-testid="positions-panel" className="rounded-xl border border-[#232730] bg-[#0E1014] p-4 text-[#F3F5F8]">
      <header className="mb-2 flex items-center justify-between">
        <h2 className="text-sm font-semibold">Open positions ({positions.length})</h2>
        <span className={`font-mono text-sm ${pnlClass(totalOpenPnlPaise)}`}>{formatPaiseInr(totalOpenPnlPaise)}</span>
      </header>
      {positions.length === 0 ? (
        <p data-testid="positions-empty" className="py-6 text-center text-xs text-[#A0A8B8]">
          Nothing is open right now. The system only opens trades when conditions and your limits allow it.
        </p>
      ) : (
        <ul className="space-y-2">
          {positions.map((p) => (
            <li key={p.position_id} className="grid gap-2 rounded-lg border border-[#232730] p-3 text-xs md:grid-cols-[1.4fr_1fr_1fr_1fr_auto] md:items-center">
              <div>
                <button type="button" onClick={() => onDetails(p)} className="text-left font-semibold underline-offset-2 hover:underline">
                  {p.symbol}
                </button>
                <p className="text-[11px] text-[#A0A8B8]">{p.broker_label} · {p.qty_label} · {p.direction}</p>
              </div>
              <div className="font-mono">
                <span className="text-[#A0A8B8] md:hidden">Entry → Now </span>
                {formatPrice1e4(p.avg_entry_1e4)} → {formatPrice1e4(p.live_1e4)}
              </div>
              <div className="font-mono">
                <span className="text-[#A0A8B8] md:hidden">Stop </span>
                {formatPrice1e4(p.stop_1e4)}
              </div>
              <div className={`font-mono ${pnlClass(p.open_pnl_paise)}`}>{formatPaiseInr(p.open_pnl_paise)}</div>
              <div className="flex gap-2">
                <button type="button" onClick={() => onTighten(p)} className="min-h-[44px] rounded border border-[#323846] px-3">
                  Tighten stop
                </button>
                <button type="button" onClick={() => onClose(p)} className="min-h-[44px] rounded border border-rose-500/60 px-3 text-rose-200">
                  Close
                </button>
              </div>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

const ORDER_STATE_LABEL: Record<string, string> = {
  WORKING: "Working",
  PENDING: "Waiting",
  FILLED: "Filled",
  PARTIALLY_FILLED: "Partly filled",
  CANCELLED: "Cancelled",
  REJECTED: "Rejected",
};

export interface OrdersPanelProps {
  orders: OmsOrderDto[];
  onCancel: (o: OmsOrderDto) => void;
}

/** System-placed orders. Operators can cancel but never create orders (no manual order entry). */
export function OrdersPanel({ orders, onCancel }: OrdersPanelProps) {
  return (
    <section aria-label="Orders" data-testid="orders-panel" className="rounded-xl border border-[#232730] bg-[#0E1014] p-4 text-[#F3F5F8]">
      <h2 className="mb-2 text-sm font-semibold">Recent orders ({orders.length})</h2>
      {orders.length === 0 ? (
        <p data-testid="orders-empty" className="py-6 text-center text-xs text-[#A0A8B8]">
          No orders yet today.
        </p>
      ) : (
        <ul className="space-y-2">
          {orders.map((o) => (
            <li key={o.order_id} className="grid gap-1 rounded-lg border border-[#232730] p-3 text-xs md:grid-cols-[1.3fr_1fr_1fr_auto] md:items-center">
              <div>
                <p className="font-semibold">{o.symbol} · {o.side}</p>
                <p className="text-[11px] text-[#A0A8B8]">{o.plain_explainer}</p>
              </div>
              <div className="font-mono">{o.filled_qty}/{o.qty} @ {formatPrice1e4(o.avg_fill_price_1e4 || o.limit_price_1e4)}</div>
              <div>
                <span className="rounded bg-[#181B22] px-2 py-0.5">{ORDER_STATE_LABEL[o.state] ?? o.state}</span>
                <p className="mt-0.5 text-[11px] text-[#A0A8B8]">{o.status_note}</p>
              </div>
              {o.cancellable ? (
                <button type="button" onClick={() => onCancel(o)} className="min-h-[44px] rounded border border-[#323846] px-3">
                  Cancel
                </button>
              ) : (
                <span />
              )}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
