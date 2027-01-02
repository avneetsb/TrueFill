import { Download } from "lucide-react";
import type { SecurityEventCountsDto, SecurityEventItemDto } from "@/lib/api";

export interface AuditLogTabProps {
  events: SecurityEventItemDto[];
  counts: SecurityEventCountsDto;
  category: string;
  onCategoryChange: (cat: string) => void;
  onExportCsv: () => void;
  exportedCsv: string | null;
}

const FILTER_TABS = [
  { id: "all", label: "All Events" },
  { id: "sign_ins", label: "Sign-Ins" },
  { id: "step_up", label: "Phone Code & Passkeys" },
  { id: "failed_lockouts", label: "Failed & Lockouts" },
  { id: "api_keys", label: "Read-Only Keys" },
];

export function AuditLogTab({
  events,
  counts,
  category,
  onCategoryChange,
  onExportCsv,
  exportedCsv,
}: AuditLogTabProps) {
  const countFor = (id: string): number => {
    switch (id) {
      case "sign_ins":
        return counts.sign_ins;
      case "step_up":
        return counts.step_up;
      case "failed_lockouts":
        return counts.failed_lockouts;
      case "api_keys":
        return counts.api_keys;
      default:
        return counts.all;
    }
  };

  return (
    <section className="rounded-xl border border-[#232730] bg-[#0F141C] p-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-sm font-semibold">Security Audit History</h2>
          <p className="text-xs text-[#A0A8B8]">
            Tamper-proof append-only record of every sign-in, lock, passkey, and key change.
          </p>
        </div>
        <button
          type="button"
          onClick={onExportCsv}
          className="inline-flex items-center gap-1.5 rounded-lg border border-[#323846] bg-[#181B22] px-3 py-1.5 text-xs text-[#F3F5F8] hover:bg-[#1F242E]"
        >
          <Download className="h-3.5 w-3.5" />
          Export Audit CSV
        </button>
      </div>

      <div className="mt-3 flex flex-wrap gap-1.5" role="tablist" aria-label="Audit event categories">
        {FILTER_TABS.map((t) => {
          const active = category === t.id;
          return (
            <button
              key={t.id}
              type="button"
              role="tab"
              aria-selected={active}
              onClick={() => onCategoryChange(t.id)}
              className={`rounded-full border px-3 py-1 text-[11px] font-medium transition-colors ${
                active
                  ? "border-[#3B82F6] bg-[#1D4ED8]/25 text-[#93C5FD]"
                  : "border-[#232730] bg-[#090C11] text-[#A0A8B8] hover:text-[#F3F5F8]"
              }`}
            >
              {t.label} <span className="ml-1 font-mono opacity-80">{countFor(t.id)}</span>
            </button>
          );
        })}
      </div>

      {exportedCsv && (
        <pre
          aria-label="Exported Security CSV"
          className="mt-3 max-h-40 overflow-auto rounded-lg border border-[#232730] bg-[#090C11] p-2.5 font-mono text-[11px] text-[#A0A8B8]"
        >
          {exportedCsv}
        </pre>
      )}

      <div className="mt-3 overflow-x-auto">
        <table className="w-full text-left text-xs">
          <thead>
            <tr className="border-b border-[#232730] text-[11px] uppercase tracking-wider text-[#6E7788]">
              <th className="py-2 pr-3">Time</th>
              <th className="py-2 pr-3">Event</th>
              <th className="py-2 pr-3">Detail</th>
              <th className="py-2 text-right">IP Address</th>
            </tr>
          </thead>
          <tbody>
            {events.map((ev, idx) => {
              const isDanger =
                ev.event_type.includes("FAILED") ||
                ev.event_type.includes("LOCKOUT") ||
                ev.event_type.includes("REUSE");
              return (
                <tr key={`${ev.created_at}-${idx}`} className="border-b border-[#1C2029]">
                  <td className="whitespace-nowrap py-2 pr-3 font-mono text-[11px] text-[#A0A8B8]">
                    {ev.created_at.replace("T", " ").slice(0, 19)}
                  </td>
                  <td className="whitespace-nowrap py-2 pr-3">
                    <span
                      className={`rounded px-2 py-0.5 font-mono text-[10px] ${
                        isDanger
                          ? "bg-rose-500/15 text-rose-300"
                          : "bg-[#181B22] text-[#D5DCE6]"
                      }`}
                    >
                      {ev.event_type}
                    </span>
                  </td>
                  <td className="py-2 pr-3 text-[#D5DCE6]">{ev.detail_redacted}</td>
                  <td className="whitespace-nowrap py-2 text-right font-mono text-[11px] text-[#A0A8B8]">
                    {ev.ip_addr}
                  </td>
                </tr>
              );
            })}
            {events.length === 0 && (
              <tr>
                <td colSpan={4} className="py-4 text-center text-[#6E7788]">
                  No security events in this category yet.
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>
    </section>
  );
}
