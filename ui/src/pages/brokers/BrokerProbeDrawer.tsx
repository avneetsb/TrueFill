import { useState } from "react";
import { formatPaiseInr, type BrokerProbeCheckItemDto, type BrokerProbeReportResponseDto } from "@/lib/api";

export interface BrokerProbeDrawerProps {
  open: boolean;
  brokerName: string;
  latestProbe: BrokerProbeReportResponseDto | null;
  history: BrokerProbeReportResponseDto[];
  running?: boolean;
  onRunProbe: () => void;
  onClose: () => void;
}

function normalizeCheck(chk: BrokerProbeCheckItemDto, idx: number) {
  const num = chk.check_no ?? idx + 1;
  const title = chk.label ?? chk.name ?? `Read-Only Check #${num}`;
  const status = chk.status ?? (chk.passed === false ? "FAIL" : "PASS");
  return { num, title, status, detail: chk.detail, latencyMs: chk.latency_ms };
}

export function BrokerProbeDrawer({
  open,
  brokerName,
  latestProbe,
  history,
  running = false,
  onRunProbe,
  onClose,
}: BrokerProbeDrawerProps) {
  const [copied, setCopied] = useState(false);

  if (!open) return null;

  const checks = (latestProbe?.checks ?? []).map(normalizeCheck);
  const passCount = checks.filter((c) => c.status === "PASS").length;

  const handleCopyReport = async () => {
    if (!latestProbe) return;
    const lines = [
      `TrueFill 8-Point Read-Only Connection Check — ${brokerName}`,
      `Overall: ${latestProbe.overall_status} (${latestProbe.latency_ms}ms)`,
      `Available Cash: ${formatPaiseInr(latestProbe.available_cash_paise)}`,
      `Collateral: ${formatPaiseInr(latestProbe.collateral_margin_paise)}`,
      ...checks.map(
        (c) =>
          `${c.num}. ${c.title}: ${c.status}${c.latencyMs != null ? ` (${c.latencyMs}ms)` : ""} — ${c.detail}`,
      ),
    ];
    try {
      await navigator.clipboard.writeText(lines.join("\n"));
    } catch {
      // Clipboard may be unavailable in headless environments
    }
    setCopied(true);
    window.setTimeout(() => setCopied(false), 1800);
  };

  return (
    <div
      className="fixed inset-0 z-50 flex justify-end bg-[#050609]/75 backdrop-blur-xs"
      role="presentation"
    >
      <aside
        aria-label={`8-Point Read-Only Connection Check for ${brokerName}`}
        className="flex h-full w-full max-w-xl flex-col overflow-y-auto border-l border-[#323846] bg-[#121418] p-5 text-[#F3F5F8] shadow-2xl"
      >
        <div className="mb-4 flex flex-wrap items-start justify-between gap-2 border-b border-[#232730] pb-3">
          <div>
            <div className="flex items-center gap-2">
              <h3 className="text-base font-semibold">
                8-Point Read-Only Connection Check — {brokerName}
              </h3>
              {latestProbe && (
                <span className="rounded-full border border-[#10B981]/40 bg-[#10B981]/15 px-2 py-0.5 font-mono text-[10px] font-semibold text-[#6EE7B7]">
                  {passCount} / {checks.length || 8} PASS
                </span>
              )}
            </div>
            <p className="mt-0.5 text-xs text-[#A0A8B8]">
              {latestProbe
                ? `Completed in ${latestProbe.latency_ms}ms · Zero secrets included in diagnostic trace. Never submits orders.`
                : "Strictly read-only diagnostics. Never submits orders."}
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg border border-[#323846] px-2.5 py-1 text-xs text-[#A0A8B8] hover:bg-[#1F242E] hover:text-[#F3F5F8]"
          >
            Close
          </button>
        </div>

        {latestProbe && (
          <div className="space-y-3">
            <div className="grid grid-cols-3 gap-2">
              <div className="rounded-lg border border-[#232730] bg-[#0E1014] p-2.5">
                <div className="text-[11px] text-[#A0A8B8]">Overall Status</div>
                <div
                  className={`mt-0.5 font-mono text-xs font-semibold ${
                    latestProbe.overall_status === "PASS"
                      ? "text-[#6EE7B7]"
                      : latestProbe.overall_status === "WARN"
                        ? "text-[#FCD34D]"
                        : "text-[#FDA4AF]"
                  }`}
                >
                  {latestProbe.overall_status} ({latestProbe.latency_ms} ms)
                </div>
              </div>
              <div className="rounded-lg border border-[#232730] bg-[#0E1014] p-2.5">
                <div className="text-[11px] text-[#A0A8B8]">Available Cash</div>
                <div className="mt-0.5 font-mono text-xs font-semibold tabular-nums">
                  {formatPaiseInr(latestProbe.available_cash_paise)}
                </div>
              </div>
              <div className="rounded-lg border border-[#232730] bg-[#0E1014] p-2.5">
                <div className="text-[11px] text-[#A0A8B8]">Collateral Margin</div>
                <div className="mt-0.5 font-mono text-xs font-semibold tabular-nums">
                  {formatPaiseInr(latestProbe.collateral_margin_paise)}
                </div>
              </div>
            </div>

            <ul className="space-y-2">
              {checks.map((chk) => (
                <li
                  key={`${chk.num}-${chk.title}`}
                  className="flex items-start justify-between gap-3 rounded-lg border border-[#232730] bg-[#0E1014] px-3 py-2.5 text-xs"
                >
                  <div className="space-y-0.5">
                    <div className="font-medium text-[#F3F5F8]">
                      {chk.num}. {chk.title}
                    </div>
                    <div className="font-mono text-[11px] text-[#A0A8B8]">{chk.detail}</div>
                  </div>
                  <span
                    className={`shrink-0 rounded-full border px-2 py-0.5 font-mono text-[10px] font-semibold ${
                      chk.status === "PASS"
                        ? "border-[#10B981]/40 bg-[#10B981]/15 text-[#6EE7B7]"
                        : chk.status === "WARN"
                          ? "border-[#F59E0B]/40 bg-[#F59E0B]/15 text-[#FCD34D]"
                          : "border-[#F43F5E]/40 bg-[#F43F5E]/15 text-[#FDA4AF]"
                    }`}
                  >
                    {chk.status}
                    {chk.latencyMs != null ? ` · ${chk.latencyMs}ms` : ""}
                  </span>
                </li>
              ))}
            </ul>
          </div>
        )}

        <div className="mt-5 flex flex-wrap items-center justify-end gap-2 border-t border-[#232730] pt-3">
          <button
            type="button"
            onClick={() => void handleCopyReport()}
            disabled={!latestProbe}
            className="rounded-lg border border-[#323846] px-3 py-1.5 text-xs font-medium text-[#D5DCE6] hover:bg-[#1F242E] disabled:opacity-50"
          >
            {copied ? "Copied Report" : "Copy Scrubbed Report"}
          </button>
          <button
            type="button"
            onClick={onRunProbe}
            disabled={running}
            className="rounded-lg bg-[#1D4ED8] px-3.5 py-1.5 text-xs font-semibold text-white hover:bg-[#3B82F6] disabled:opacity-50"
          >
            {running ? "Running Checks..." : "Re-Run All 8 Checks"}
          </button>
        </div>

        <div className="mt-5">
          <h4 className="mb-2 text-xs font-semibold uppercase tracking-wide text-[#A0A8B8]">
            Recent Check History ({history.length})
          </h4>
          <div className="space-y-1.5">
            {history.map((item) => (
              <div
                key={item.probe_id}
                className="flex items-center justify-between rounded-md border border-[#232730] bg-[#0E1014] px-3 py-1.5 font-mono text-[11px]"
              >
                <span className="text-[#A0A8B8]">{item.created_at}</span>
                <span
                  className={
                    item.overall_status === "PASS"
                      ? "text-[#6EE7B7]"
                      : item.overall_status === "WARN"
                        ? "text-[#FCD34D]"
                        : "text-[#FDA4AF]"
                  }
                >
                  {item.overall_status} · {item.latency_ms} ms
                </span>
              </div>
            ))}
          </div>
        </div>
      </aside>
    </div>
  );
}
