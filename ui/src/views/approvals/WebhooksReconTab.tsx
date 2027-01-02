import { useState } from "react";
import { CheckCircle2, Webhook } from "lucide-react";
import type { InboundWebhookLogItem, ReconDiffItem } from "./types";

/** Paper 04.7: Incoming Signal Webhook Log & Broker Reconciliation Diffs. */
export function WebhooksReconTab({
  webhooks,
  reconDiffs,
  onResolveDiff,
}: {
  webhooks: InboundWebhookLogItem[];
  reconDiffs: ReconDiffItem[];
  onResolveDiff: (
    diffId: string,
    action: "ACCEPT_BROKER" | "KEEP_LOCAL" | "MARK_RESOLVED",
    note: string,
  ) => void;
}) {
  const [sourceFilter, setSourceFilter] = useState("ALL");
  const [resolvingId, setResolvingId] = useState<string | null>(null);
  const [note, setNote] = useState("");
  const [action, setAction] = useState<"ACCEPT_BROKER" | "KEEP_LOCAL" | "MARK_RESOLVED">(
    "ACCEPT_BROKER",
  );

  const sources = ["ALL", ...Array.from(new Set(webhooks.map((w) => w.source_id)))];
  const filteredWebhooks = webhooks.filter(
    (w) => sourceFilter === "ALL" || w.source_id === sourceFilter,
  );

  return (
    <div className="grid gap-5 lg:grid-cols-2" data-testid="webhooks-recon-tab">
      {/* Incoming Signal Webhook Log */}
      <div className="space-y-3 rounded-xl border border-[#232730] bg-[#12151c] p-4 text-xs">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2">
            <Webhook className="h-4 w-4 text-blue-400" />
            <h3 className="text-sm font-semibold text-[#f3f5f8]">
              Incoming Signal Webhook Log (Read-Only Audit)
            </h3>
          </div>
          <span className="rounded-full bg-[#1c2029] px-2.5 py-0.5 font-mono text-[10px] text-[#a0a8b8]">
            {webhooks.length} Total
          </span>
        </div>

        <div className="flex flex-wrap gap-1.5">
          {sources.map((src) => (
            <button
              key={src}
              type="button"
              onClick={() => setSourceFilter(src)}
              className={`rounded-full px-2.5 py-0.5 text-[10px] font-medium ${
                sourceFilter === src
                  ? "bg-blue-600 text-white"
                  : "border border-[#232730] bg-[#0e1014] text-[#8b95a7]"
              }`}
            >
              {src}
            </button>
          ))}
        </div>

        <div className="space-y-2">
          {filteredWebhooks.map((w) => {
            const ok = w.verified_hmac;
            const statusLabel = ok
              ? "HMAC Verified"
              : w.outcome === "BLOCKED_SEGMENT"
                ? "Wrong Broker"
                : w.outcome === "REPLAY_409"
                  ? "Replay Blocked"
                  : "401 Blocked";
            return (
              <div
                key={w.id}
                className="flex items-start justify-between gap-3 rounded-lg border border-[#232730] bg-[#0e1014] p-3"
              >
                <div className="space-y-1">
                  <p className="font-mono text-[10px] text-[#6e7788]">
                    {w.received_at}
                    {w.delivery_id ? ` · ${w.delivery_id}` : ""}
                  </p>
                  <p className="font-semibold text-[#f3f5f8]">
                    {w.source_id} <span className="font-normal text-[#a0a8b8]">— {w.summary}</span>
                  </p>
                  {w.broker_rule_note && (
                    <p className="text-[11px] text-amber-300">{w.broker_rule_note}</p>
                  )}
                  {w.payload_sha256 && (
                    <p className="font-mono text-[10px] text-[#6e7788]">
                      SHA-256 {w.payload_sha256.slice(0, 14)}
                    </p>
                  )}
                </div>
                <span
                  className={`shrink-0 rounded-full px-2 py-0.5 text-[10px] font-semibold ${
                    ok
                      ? "bg-emerald-950/60 text-emerald-300"
                      : "bg-rose-950/60 text-rose-300"
                  }`}
                >
                  {statusLabel}
                </span>
              </div>
            );
          })}
          {filteredWebhooks.length === 0 && (
            <p className="py-4 text-center text-[#6e7788]">No webhook receipts recorded.</p>
          )}
        </div>
      </div>

      {/* Broker Reconciliation Diffs */}
      <div className="space-y-3 rounded-xl border border-[#232730] bg-[#12151c] p-4 text-xs">
        <div className="flex items-center justify-between gap-2">
          <h3 className="text-sm font-semibold text-[#f3f5f8]">Broker Reconciliation Diffs</h3>
          <span className="rounded-full bg-[#1c2029] px-2.5 py-0.5 font-mono text-[10px] text-[#a0a8b8]">
            {reconDiffs.filter((d) => d.status !== "RESOLVED").length} Open
          </span>
        </div>

        {reconDiffs.length === 0 ? (
          <div className="flex items-center gap-2 rounded-lg border border-emerald-500/30 bg-emerald-950/15 p-4 text-emerald-200">
            <CheckCircle2 className="h-4 w-4 text-emerald-400" />
            Zero broker reconciliation discrepancies.
          </div>
        ) : (
          <div className="space-y-2.5">
            {reconDiffs.map((d) => {
              const resolved = d.status === "RESOLVED";
              const maxBar = Math.max(1, Math.abs(d.local_qty), Math.abs(d.broker_qty));
              return (
                <div key={d.id} className="space-y-2 rounded-lg border border-[#232730] bg-[#0e1014] p-3">
                  <div className="flex items-center justify-between gap-2">
                    <span className="font-mono font-semibold text-[#f3f5f8]">
                      {d.broker} · {d.symbol} (Local {d.local_qty} vs Broker {d.broker_qty})
                    </span>
                    <span
                      className={`rounded-full px-2 py-0.5 text-[10px] font-semibold ${
                        resolved
                          ? "bg-emerald-950/60 text-emerald-300"
                          : "bg-amber-950/60 text-amber-300"
                      }`}
                    >
                      {d.status}
                    </span>
                  </div>
                  {/* Broker Difference Bar */}
                  <div className="grid grid-cols-2 gap-2 text-[10px] font-mono text-[#8b95a7]">
                    <div>
                      <p>Local ({d.local_qty})</p>
                      <div className="mt-0.5 h-1.5 w-full overflow-hidden rounded bg-[#1c2029]">
                        <div
                          className="h-full bg-blue-500"
                          style={{ width: `${Math.round((Math.abs(d.local_qty) / maxBar) * 100)}%` }}
                        />
                      </div>
                    </div>
                    <div>
                      <p>Broker ({d.broker_qty})</p>
                      <div className="mt-0.5 h-1.5 w-full overflow-hidden rounded bg-[#1c2029]">
                        <div
                          className="h-full bg-amber-500"
                          style={{ width: `${Math.round((Math.abs(d.broker_qty) / maxBar) * 100)}%` }}
                        />
                      </div>
                    </div>
                  </div>
                  {!resolved && resolvingId !== d.id && (
                    <div className="flex justify-end">
                      <button
                        type="button"
                        onClick={() => setResolvingId(d.id)}
                        className="rounded border border-[#323846] px-2.5 py-1 text-[11px] font-medium text-[#d5dce6] hover:bg-[#1c2029]"
                      >
                        Resolve
                      </button>
                    </div>
                  )}
                  {!resolved && resolvingId === d.id && (
                    <div className="space-y-2 border-t border-[#1c2029] pt-2">
                      <select
                        value={action}
                        onChange={(e) =>
                          setAction(
                            e.target.value as "ACCEPT_BROKER" | "KEEP_LOCAL" | "MARK_RESOLVED",
                          )
                        }
                        className="w-full rounded border border-[#323846] bg-[#12151c] px-2 py-1 text-xs"
                      >
                        <option value="ACCEPT_BROKER">Accept Broker Quantity</option>
                        <option value="KEEP_LOCAL">Keep Local Quantity</option>
                        <option value="MARK_RESOLVED">Mark Manually Resolved</option>
                      </select>
                      <input
                        type="text"
                        value={note}
                        onChange={(e) => setNote(e.target.value)}
                        placeholder="Resolution audit note..."
                        className="w-full rounded border border-[#323846] bg-[#12151c] px-2 py-1 text-xs"
                      />
                      <div className="flex justify-end gap-2">
                        <button
                          type="button"
                          onClick={() => setResolvingId(null)}
                          className="rounded border border-[#323846] px-2.5 py-1 text-[11px]"
                        >
                          Cancel
                        </button>
                        <button
                          type="button"
                          onClick={() => {
                            onResolveDiff(d.id, action, note.trim() || "Operator reconciled");
                            setResolvingId(null);
                            setNote("");
                          }}
                          className="rounded bg-emerald-600 px-3 py-1 text-[11px] font-semibold text-white"
                        >
                          Confirm Resolve
                        </button>
                      </div>
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}
