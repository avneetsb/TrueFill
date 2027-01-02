import { useState } from "react";
import { Check, Gauge, ShieldBan, X } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  type AutonomousRulesLedgerRespDto,
  type ContiguousWindowsRespDto,
  type GovernorAuditRespDto,
} from "@/lib/api";

export interface WindowsCasGovernorPanelProps {
  contiguousWindows: ContiguousWindowsRespDto | null;
  governorAudit: GovernorAuditRespDto | null;
  ledger: AutonomousRulesLedgerRespDto | null;
  onApproveStaged: (entryId: string, totpCode: string, reason: string) => Promise<void>;
  onRejectStaged: (entryId: string, reason: string) => Promise<void>;
}

/**
 * Paper `05.6`: Exchange rate-limit governor (< 10 orders/s, OTR, Fyers 80% 3-strike brake),
 * 5/5 Blocked Call Auction (CAS) windows, gap-free 2021–2026 contiguous rule windows, and
 * Autonomous 5-Year Rules Ledger with inline 6-digit phone-code approve/reject for pending updates.
 */
export function WindowsCasGovernorPanel({
  contiguousWindows,
  governorAudit,
  ledger,
  onApproveStaged,
  onRejectStaged,
}: WindowsCasGovernorPanelProps) {
  const [reviewCodes, setReviewCodes] = useState<Record<string, string>>({});
  const [reviewReasons, setReviewReasons] = useState<Record<string, string>>({});
  const [busyId, setBusyId] = useState<string | null>(null);
  const [feedback, setFeedback] = useState<string | null>(null);

  const govRows = governorAudit?.rows ?? governorAudit?.brokers ?? [];
  const brokerWindows = contiguousWindows?.broker_windows ?? [];
  const blockedCas = contiguousWindows?.blocked_cas_windows ?? [
    "09:00–09:08 IST NSE Pre-Open Call Auction",
    "09:00–09:08 IST BSE Pre-Open Call Auction",
    "15:40–16:00 IST Post-Close Session",
    "09:08–09:15 IST Random Order Matching Freeze",
    "Special Muhurat / Mock Auction Windows",
  ];
  const entries = ledger?.entries ?? [];

  const handleApprove = async (entryId: string) => {
    const code = (reviewCodes[entryId] ?? "").trim();
    const reason = (reviewReasons[entryId] ?? "Approved verified exchange circular").trim();
    if (!/^\d{6}$/.test(code)) {
      setFeedback("Enter a valid 6-digit phone code before approving a staged rule update.");
      return;
    }
    setBusyId(entryId);
    setFeedback(null);
    try {
      await onApproveStaged(entryId, code, reason);
      setFeedback(`Approved rule update ${entryId}.`);
    } catch (e) {
      setFeedback(e instanceof Error ? e.message : "Approval failed.");
    } finally {
      setBusyId(null);
    }
  };

  const handleReject = async (entryId: string) => {
    const reason = (reviewReasons[entryId] ?? "Rejected after manual circular review").trim();
    setBusyId(entryId);
    setFeedback(null);
    try {
      await onRejectStaged(entryId, reason);
      setFeedback(`Rejected rule update ${entryId}.`);
    } catch (e) {
      setFeedback(e instanceof Error ? e.message : "Rejection failed.");
    } finally {
      setBusyId(null);
    }
  };

  return (
    <div className="space-y-4" data-testid="windows-cas-governor-panel">
      <section className="rounded-xl border border-[#232730] bg-[#0E1014] p-4">
        <div className="flex items-center gap-2">
          <Gauge className="h-4 w-4 text-emerald-400" />
          <h2 className="text-sm font-semibold text-[#F3F5F8]">
            Order Speed Governor &amp; Safety Brakes
          </h2>
          <Badge variant="success" className="text-[10px]">
            Under 10 Orders/sec
          </Badge>
        </div>
        <div className="mt-3 grid gap-3 md:grid-cols-3">
          {(govRows.length > 0
            ? govRows
            : [
                {
                  broker_name: "Dhan",
                  limit_spec: "10 orders/s cap",
                  peak_util_pct: 0,
                  strikes_count: 0,
                  strikes_limit: 3,
                  otr_ratio: "0.0 : 1",
                  backpressure_state: "IDLE",
                },
                {
                  broker_name: "Zerodha",
                  limit_spec: "10 orders/s cap",
                  peak_util_pct: 0,
                  strikes_count: 0,
                  strikes_limit: 3,
                  otr_ratio: "0.0 : 1",
                  backpressure_state: "IDLE",
                },
                {
                  broker_name: "Fyers",
                  limit_spec: "80% 3-strike brake",
                  peak_util_pct: 0,
                  strikes_count: 0,
                  strikes_limit: 3,
                  otr_ratio: "0.0 : 1",
                  backpressure_state: "IDLE",
                },
              ]
          ).map((r) => {
            const pct = Math.min(100, Number(r.peak_util_pct ?? 0));
            const barClass =
              pct >= 80 ? "bg-rose-500" : pct >= 60 ? "bg-amber-500" : "bg-emerald-500";
            return (
              <div
                key={r.broker_name}
                className="rounded-lg border border-[#1C2029] bg-[#14171E] p-3 text-xs"
              >
                <div className="flex items-center justify-between gap-2">
                  <span className="font-semibold text-[#F3F5F8]">{r.broker_name}</span>
                  <Badge variant="success" className="text-[10px]">
                    {r.backpressure_state ?? "CLEAR"}
                  </Badge>
                </div>
                <div className="mt-2 h-2 w-full overflow-hidden rounded-full bg-[#232730]">
                  <div className={`h-full rounded-full ${barClass}`} style={{ width: `${pct}%` }} />
                </div>
                <div className="mt-2 space-y-0.5 text-[11px] text-[#8B93A7]">
                  <div>Limit: {r.limit_spec ?? "10 orders/s"}</div>
                  <div className="font-mono tabular-nums">
                    Peak usage: {pct}% · Strikes: {r.strikes_count ?? 0} / {r.strikes_limit ?? 3}
                  </div>
                  <div className="font-mono tabular-nums">
                    Order-to-trade: {r.otr_ratio ?? "0.0 : 1"}
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      </section>

      <div className="grid gap-4 lg:grid-cols-2">
        <section className="rounded-xl border border-[#232730] bg-[#0E1014] p-4">
          <div className="flex items-center gap-2">
            <ShieldBan className="h-4 w-4 text-rose-400" />
            <h2 className="text-sm font-semibold text-[#F3F5F8]">
              Blocked Call Auction (CAS) Windows ({blockedCas.length}/5)
            </h2>
          </div>
          <ul className="mt-3 space-y-2 text-xs">
            {blockedCas.map((w, idx) => {
              const isObj = typeof w === "object" && w !== null;
              const label = isObj
                ? `${String((w as Record<string, unknown>).name ?? "Window")}${
                    (w as Record<string, unknown>).window_ist
                      ? ` · ${String((w as Record<string, unknown>).window_ist)}`
                      : ""
                  }`
                : String(w);
              const badge = isObj
                ? String((w as Record<string, unknown>).status ?? "BLOCKED")
                : "BLOCKED";
              return (
                <li
                  key={`${label}-${idx}`}
                  className="flex items-center justify-between gap-2 rounded-lg border border-[#1C2029] bg-[#14171E] px-3 py-2"
                >
                  <span className="text-[#D1D5DB]">{label}</span>
                  <Badge variant="destructive" className="shrink-0 text-[10px]">
                    {badge}
                  </Badge>
                </li>
              );
            })}
          </ul>
        </section>

        <section className="rounded-xl border border-[#232730] bg-[#0E1014] p-4">
          <h2 className="text-sm font-semibold text-[#F3F5F8]">
            Safe Intraday Trading Windows
          </h2>
          <p className="mt-0.5 text-xs text-[#8B93A7]">
            {contiguousWindows?.horizon_label ?? "2021–2026 gap-free market calendar"} ·{" "}
            {contiguousWindows?.total_gap_days ?? 0} gap days
          </p>
          <div className="mt-3 space-y-2 text-xs">
            {(brokerWindows.length > 0
              ? brokerWindows
              : [
                  {
                    broker_name: "Zerodha",
                    segment: "Cash Equity",
                    window_start_ist: "09:15 IST",
                    window_end_ist: "15:00 IST",
                    auto_exit_ist: "15:00 IST",
                  },
                  {
                    broker_name: "Dhan",
                    segment: "F&O",
                    window_start_ist: "09:15 IST",
                    window_end_ist: "15:05 IST",
                    auto_exit_ist: "15:05 IST",
                  },
                  {
                    broker_name: "Fyers",
                    segment: "MCX Commodities",
                    window_start_ist: "09:00 IST",
                    window_end_ist: "22:55 IST",
                    auto_exit_ist: "22:55 IST",
                  },
                ]
            ).map((bw) => (
              <div
                key={`${bw.broker_name}-${bw.segment}`}
                className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-[#1C2029] bg-[#14171E] px-3 py-2"
              >
                <div>
                  <span className="font-semibold text-[#F3F5F8]">{bw.broker_name}</span>{" "}
                  <span className="text-[#8B93A7]">({bw.segment})</span>
                </div>
                <div className="font-mono text-[11px] tabular-nums text-emerald-300">
                  {bw.window_start_ist} – {bw.window_end_ist} (auto-exit {bw.auto_exit_ist})
                </div>
              </div>
            ))}
          </div>
        </section>
      </div>

      <section className="rounded-xl border border-[#232730] bg-[#0E1014] p-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="text-sm font-semibold text-[#F3F5F8]">
              5-Year Automated Exchange Rules Ledger
            </h2>
            <p className="mt-0.5 text-xs text-[#8B93A7]">
              Pending regulatory changes require your 6-digit phone code before activation.
            </p>
          </div>
          {ledger && (
            <Badge variant="secondary" className="font-mono text-[10px]">
              {ledger.staged_review_count} Pending Review
            </Badge>
          )}
        </div>

        {feedback && (
          <div className="mt-3 rounded-lg border border-sky-500/40 bg-sky-950/30 px-3 py-2 text-xs text-sky-100">
            {feedback}
          </div>
        )}

        <div className="mt-3 space-y-2.5">
          {entries.length === 0 ? (
            <p className="text-xs text-[#8B93A7]">No rule ledger entries available yet.</p>
          ) : (
            entries.map((entry) => {
              const isPending = entry.review_state === "STAGED_REVIEW";
              return (
                <div
                  key={entry.entry_id}
                  className="rounded-lg border border-[#1C2029] bg-[#14171E] p-3 text-xs"
                >
                  <div className="flex flex-wrap items-start justify-between gap-2">
                    <div>
                      <div className="flex items-center gap-2">
                        <span className="font-semibold text-[#F3F5F8]">{entry.title}</span>
                        <Badge variant="secondary" className="text-[10px]">
                          {entry.exchange}
                        </Badge>
                      </div>
                      <p className="mt-0.5 text-[11px] text-[#8B93A7]">{entry.detail}</p>
                      <p className="mt-0.5 font-mono text-[10px] text-[#8B93A7]">
                        Effective {entry.effective_date_ist} · Source: {entry.source_watcher}
                      </p>
                    </div>
                    <Badge
                      variant={
                        isPending
                          ? "warning"
                          : entry.review_state === "APPLIED"
                            ? "success"
                            : "secondary"
                      }
                      className="text-[10px]"
                    >
                      {entry.review_state}
                    </Badge>
                  </div>

                  {isPending && (
                    <div className="mt-3 flex flex-wrap items-center gap-2 border-t border-[#232730] pt-2.5">
                      <Input
                        placeholder="6-digit phone code"
                        inputMode="numeric"
                        maxLength={6}
                        value={reviewCodes[entry.entry_id] ?? ""}
                        onChange={(e) =>
                          setReviewCodes((prev) => ({
                            ...prev,
                            [entry.entry_id]: e.target.value.replace(/\D/g, "").slice(0, 6),
                          }))
                        }
                        className="h-8 w-40 font-mono text-xs"
                        aria-label={`Phone code for ${entry.title}`}
                      />
                      <Input
                        placeholder="Short review note"
                        value={reviewReasons[entry.entry_id] ?? ""}
                        onChange={(e) =>
                          setReviewReasons((prev) => ({
                            ...prev,
                            [entry.entry_id]: e.target.value,
                          }))
                        }
                        className="h-8 min-w-[180px] flex-1 text-xs"
                      />
                      <Button
                        size="sm"
                        className="h-8 gap-1 text-xs"
                        disabled={busyId === entry.entry_id}
                        onClick={() => void handleApprove(entry.entry_id)}
                      >
                        <Check className="h-3.5 w-3.5" /> Approve
                      </Button>
                      <Button
                        size="sm"
                        variant="outline"
                        className="h-8 gap-1 text-xs"
                        disabled={busyId === entry.entry_id}
                        onClick={() => void handleReject(entry.entry_id)}
                      >
                        <X className="h-3.5 w-3.5" /> Reject
                      </Button>
                    </div>
                  )}
                </div>
              );
            })
          )}
        </div>
      </section>
    </div>
  );
}
