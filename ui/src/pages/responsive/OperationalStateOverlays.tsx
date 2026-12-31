import type { InboundWebhookReceiptDto } from "@/lib/api";

export interface OperationalStateOverlaysProps {
  halted?: boolean;
  marketHolidayLabel?: string | null;
  offline?: boolean;
  maintenanceBanner?: string | null;
  showExpiryPayoffStrip?: boolean;
  showWebhookAuditDrawer?: boolean;
  webhookReceipts?: InboundWebhookReceiptDto[];
  showDemotionModal?: boolean;
  demotionStrategyName?: string;
  onCloseWebhookDrawer?: () => void;
  onConfirmDemotion?: () => void;
  onCloseDemotion?: () => void;
}

const DEFAULT_RECEIPTS: InboundWebhookReceiptDto[] = [
  {
    receipt_id: "01960000-0000-7000-8000-000000000301",
    source: "dhan_oms",
    hmac_verified: true,
    http_status: 200,
    payload_sha256: "9b4f21c8a0e7d4512c09",
    summary_redacted: "Verified broker fill confirmation accepted cleanly.",
    received_at: "2026-12-31T04:15:00Z",
  },
];

export function OperationalStateOverlays({
  halted = false,
  marketHolidayLabel = null,
  offline = false,
  maintenanceBanner = null,
  showExpiryPayoffStrip = false,
  showWebhookAuditDrawer = false,
  webhookReceipts = DEFAULT_RECEIPTS,
  showDemotionModal = false,
  demotionStrategyName = "NIFTY Opening Range Breakout",
  onCloseWebhookDrawer,
  onConfirmDemotion,
  onCloseDemotion,
}: OperationalStateOverlaysProps) {
  return (
    <div className="space-y-3 text-xs">
      {/* 02.8 Exchange Halt / Emergency Stop Active */}
      {halted && (
        <div
          role="alert"
          data-testid="overlay-halted"
          className="rounded-xl border border-rose-500/60 bg-rose-950/50 px-4 py-3 text-rose-100"
        >
          <strong>Trading Halted (Emergency Stop Active):</strong> All new intraday entries are
          locked. Open positions are in close-only flatten posture until the 5-step resume checklist
          passes.
        </div>
      )}

      {/* 02.9 NSE Market Closed / Holiday Summary */}
      {marketHolidayLabel && (
        <div
          role="status"
          data-testid="overlay-holiday"
          className="rounded-xl border border-blue-500/40 bg-blue-950/30 px-4 py-3 text-blue-100"
        >
          <strong>Market Closed / Holiday Mode:</strong> {marketHolidayLabel}. Overnight discovery
          research and tax exports remain active; live intraday windows resume next trading day at
          09:20 IST.
        </div>
      )}

      {/* 18.6 Network Offline / Degraded Mode Overlay */}
      {offline && (
        <div
          role="alert"
          data-testid="overlay-offline"
          className="rounded-xl border border-amber-500/60 bg-amber-950/50 px-4 py-3 text-amber-100"
        >
          <strong>Network Offline — Cached Recovery Bar:</strong> Displaying last verified local
          snapshot. Out-of-band hardware safety watchdogs remain active while connection restores.
        </div>
      )}

      {/* 18.7 Rate-Limit / Maintenance Window Banner */}
      {maintenanceBanner && (
        <div
          role="status"
          data-testid="overlay-maintenance"
          className="rounded-xl border border-amber-500/40 bg-amber-950/30 px-4 py-2.5 text-amber-200"
        >
          <strong>Broker Rate-Limit / Maintenance Notice:</strong> {maintenanceBanner}
        </div>
      )}

      {/* 03.8 Option Chain Expiry Switcher & Read-Only Payoff Preview */}
      {showExpiryPayoffStrip && (
        <div
          data-testid="overlay-expiry-payoff"
          className="rounded-xl border border-[#232730] bg-[#12151C] p-3.5 text-[#F3F5F8]"
        >
          <div className="flex flex-wrap items-center justify-between gap-2">
            <span className="font-semibold">
              Expiry Switcher &amp; Read-Only Payoff Curve Preview
            </span>
            <span className="rounded-full bg-amber-950/60 px-2.5 py-0.5 font-mono text-[11px] text-amber-300">
              Expiry Day: +2% Short Option Margin · Calendar Spread Relief Off
            </span>
          </div>
          <p className="mt-1 text-[#A0A8B8]">
            Analytics-only strike payoff &amp; volatility smile comparison across Weekly and Monthly
            NSE/MCX expiries. Automated strategy rules control all intraday entries.
          </p>
        </div>
      )}

      {/* 04.7 Inbound Webhook Delivery Audit Drawer */}
      {showWebhookAuditDrawer && (
        <aside
          aria-label="Inbound Webhook Delivery Audit Drawer"
          data-testid="overlay-webhook-drawer"
          className="rounded-xl border border-[#323846] bg-[#12151C] p-4 text-[#F3F5F8]"
        >
          <div className="mb-2 flex items-center justify-between border-b border-[#232730] pb-2">
            <div>
              <h3 className="text-sm font-semibold">Inbound Webhook Delivery Audit Log</h3>
              <p className="text-[#A0A8B8]">
                Verified cryptographic delivery receipts with zero raw signing secrets exposed.
              </p>
            </div>
            {onCloseWebhookDrawer && (
              <button
                type="button"
                onClick={onCloseWebhookDrawer}
                className="rounded border border-[#323846] px-2.5 py-1 text-[#A0A8B8]"
              >
                Close
              </button>
            )}
          </div>
          <ul className="space-y-1.5">
            {webhookReceipts.map((r) => (
              <li
                key={r.receipt_id}
                className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-[#232730] bg-[#0E1014] px-3 py-2"
              >
                <span className="font-mono font-semibold text-blue-300">{r.source}</span>
                <span
                  className={`rounded-full px-2 py-0.5 font-mono text-[11px] ${
                    r.hmac_verified
                      ? "bg-emerald-950/60 text-emerald-300"
                      : "bg-rose-950/60 text-rose-300"
                  }`}
                >
                  {r.hmac_verified ? "Signature Verified" : "Rejected"} · HTTP {r.http_status}
                </span>
                <span className="text-[#D5DCE6]">{r.summary_redacted}</span>
                <span className="font-mono text-[10px] text-[#6E7788]">
                  SHA-256 {r.payload_sha256.slice(0, 12)}
                </span>
              </li>
            ))}
          </ul>
        </aside>
      )}

      {/* 10.7 Live Promotion 11-Item Checklist & Retire / Demotion Modal */}
      {showDemotionModal && (
        <div
          role="dialog"
          aria-label="Live Strategy Demotion and Retirement Confirmation"
          data-testid="overlay-demotion-modal"
          className="rounded-xl border border-amber-500/50 bg-[#12151C] p-4 text-[#F3F5F8]"
        >
          <div className="mb-2 flex items-center justify-between border-b border-[#232730] pb-2">
            <h3 className="text-sm font-semibold">
              Wind Down &amp; Demote Strategy — {demotionStrategyName}
            </h3>
            {onCloseDemotion && (
              <button
                type="button"
                onClick={onCloseDemotion}
                className="rounded border border-[#323846] px-2.5 py-1 text-[#A0A8B8]"
              >
                Close
              </button>
            )}
          </div>
          <p className="mb-3 text-[#A0A8B8]">
            11-item governance checklist verified. Demoting switches this strategy immediately to
            close-only wind-down and returns future evaluation to Practice Mode.
          </p>
          {onConfirmDemotion && (
            <button
              type="button"
              onClick={onConfirmDemotion}
              className="rounded-lg bg-amber-600 px-3.5 py-1.5 font-semibold text-white hover:bg-amber-500"
            >
              Confirm Demotion to Practice Mode
            </button>
          )}
        </div>
      )}
    </div>
  );
}
