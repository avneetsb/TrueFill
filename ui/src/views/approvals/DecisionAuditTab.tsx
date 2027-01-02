import { useState } from "react";
import { CheckCircle2, Download, ShieldCheck } from "lucide-react";
import type { DecisionAuditItem } from "./types";

const OUTCOMES = ["ALL", "APPROVED", "REDUCED", "REJECTED", "EXPIRED", "APPLIED", "BLOCKED"] as const;

/** Paper 04.6: Decision Audit History (immutable append-only governance trail). */
export function DecisionAuditTab({
  entries,
  chainVerified = true,
}: {
  entries: DecisionAuditItem[];
  chainVerified?: boolean;
}) {
  const [filter, setFilter] = useState<string>("ALL");
  const filtered = entries.filter((e) => filter === "ALL" || e.outcome === filter);

  const exportCsv = () => {
    const header = "timestamp,action,target,outcome,verification,actor,sha256\n";
    const body = filtered
      .map(
        (e) =>
          `"${e.created_at}","${e.action_label.replace(/"/g, '""')}","${e.target_label.replace(/"/g, '""')}","${e.outcome}","${e.verification_method}","${e.actor}","${e.entry_sha256}"`,
      )
      .join("\n");
    const blob = new Blob([header + body], { type: "text/csv;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "truefill-decision-audit.csv";
    a.click();
    URL.revokeObjectURL(url);
  };

  return (
    <div className="space-y-4" data-testid="decision-audit-tab">
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-[#232730] bg-[#12151c] p-4">
        <div>
          <h3 className="text-sm font-semibold text-[#f3f5f8]">Decision Audit History</h3>
          <p className="text-xs text-[#8b95a7]">
            Every approval, size reduction, rejection, pause, and retirement signed with your 6-digit phone code. Zero manual trades exist.
          </p>
        </div>
        <button
          type="button"
          onClick={exportCsv}
          className="inline-flex min-h-[36px] items-center gap-1.5 rounded-lg border border-[#323846] px-3 text-xs font-medium text-[#d5dce6] hover:bg-[#1c2029]"
        >
          <Download className="h-3.5 w-3.5" />
          Export CSV
        </button>
      </div>

      <div className="flex flex-wrap gap-2">
        {OUTCOMES.map((o) => (
          <button
            key={o}
            type="button"
            onClick={() => setFilter(o)}
            className={`rounded-full px-2.5 py-1 text-[11px] font-medium transition ${
              filter === o
                ? "bg-blue-600 text-white"
                : "border border-[#232730] bg-[#0e1014] text-[#8b95a7] hover:text-white"
            }`}
          >
            {o}
          </button>
        ))}
      </div>

      <div className="overflow-x-auto rounded-xl border border-[#232730] bg-[#12151c]">
        <table className="w-full min-w-[660px] text-left text-xs">
          <thead>
            <tr className="border-b border-[#232730] text-[10px] uppercase tracking-wider text-[#6e7788]">
              <th className="px-4 py-2.5">Timestamp (IST)</th>
              <th className="px-4 py-2.5">Governance Action</th>
              <th className="px-4 py-2.5">Target</th>
              <th className="px-4 py-2.5">Outcome</th>
              <th className="px-4 py-2.5 text-right">Verification</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-[#1c2029]">
            {filtered.map((row) => {
              const outcomeCls =
                row.outcome === "APPROVED" || row.outcome === "APPLIED"
                  ? "text-emerald-300"
                  : row.outcome === "REDUCED"
                    ? "text-blue-300"
                    : row.outcome === "REJECTED" || row.outcome === "BLOCKED"
                      ? "text-rose-300"
                      : "text-amber-300";
              return (
                <tr key={row.audit_id} className="hover:bg-[#15181e]">
                  <td className="px-4 py-3 font-mono text-[11px] text-[#8b95a7]">{row.created_at}</td>
                  <td className="px-4 py-3 font-semibold text-[#f3f5f8]">{row.action_label}</td>
                  <td className="px-4 py-3 text-[#a0a8b8]">{row.target_label}</td>
                  <td className={`px-4 py-3 font-mono font-semibold ${outcomeCls}`}>{row.outcome}</td>
                  <td className="px-4 py-3 text-right font-mono text-[11px] text-[#93c5fd]">
                    {row.verification_method}
                    {row.entry_sha256 ? ` · ${row.entry_sha256.slice(0, 8)}` : ""}
                  </td>
                </tr>
              );
            })}
            {filtered.length === 0 && (
              <tr>
                <td colSpan={5} className="px-4 py-6 text-center text-[#6e7788]">
                  No audit decisions recorded yet.
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>

      {/* 04.6: Append-only integrity callout */}
      <div className="flex items-start gap-2.5 rounded-xl border border-emerald-500/35 bg-emerald-950/20 px-4 py-3 text-xs text-emerald-100">
        {chainVerified ? (
          <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-emerald-400" />
        ) : (
          <ShieldCheck className="mt-0.5 h-4 w-4 shrink-0 text-amber-400" />
        )}
        <div>
          <p className="font-semibold">
            {chainVerified
              ? "Append-only governance log — integrity check passed"
              : "Append-only governance log — review recommended"}
          </p>
          <p className="text-emerald-200/80">
            Past decisions can never be altered or deleted. Every promotion, risk tightening, and retirement carries a tamper-evident signature.
          </p>
        </div>
      </div>
    </div>
  );
}
