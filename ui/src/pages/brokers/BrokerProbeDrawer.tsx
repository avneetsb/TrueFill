import { formatPaiseInr, type BrokerProbeReportResponseDto } from "@/lib/api";

export interface BrokerProbeDrawerProps {
  open: boolean;
  brokerName: string;
  latestProbe: BrokerProbeReportResponseDto | null;
  history: BrokerProbeReportResponseDto[];
  running?: boolean;
  onRunProbe: () => void;
  onClose: () => void;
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
  if (!open) return null;

  return (
    <aside
      aria-label={`8-Point Read-Only Connection Check for ${brokerName}`}
      className="rounded-xl border border-[#323846] bg-[#12151C] p-5 text-[#F3F5F8]"
    >
      <div className="mb-3 flex flex-wrap items-center justify-between gap-2 border-b border-[#232730] pb-2">
        <div>
          <h3 className="text-base font-semibold">
            8-Point Read-Only Connection Check — {brokerName}
          </h3>
          <p className="text-xs text-[#A0A8B8]">
            Strictly read-only diagnostics (profile, funds, segments, latency, static IP). Never
            submits orders.
          </p>
        </div>
        <div className="flex gap-2">
          <button
            type="button"
            onClick={onRunProbe}
            disabled={running}
            className="rounded-lg bg-blue-600 px-3 py-1.5 text-xs font-semibold text-white hover:bg-blue-500 disabled:opacity-50"
          >
            {running ? "Running Check..." : "Run 8-Point Check"}
          </button>
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg border border-[#323846] px-2.5 py-1.5 text-xs text-[#A0A8B8]"
          >
            Close
          </button>
        </div>
      </div>

      {latestProbe && (
        <div className="space-y-3">
          <div className="grid gap-3 sm:grid-cols-3">
            <div className="rounded-lg border border-[#232730] bg-[#0E1014] p-3">
              <div className="text-xs text-[#A0A8B8]">Overall Status</div>
              <div className="mt-1 font-mono text-sm font-semibold text-emerald-300">
                {latestProbe.overall_status} ({latestProbe.latency_ms} ms)
              </div>
            </div>
            <div className="rounded-lg border border-[#232730] bg-[#0E1014] p-3">
              <div className="text-xs text-[#A0A8B8]">Available Cash</div>
              <div className="mt-1 font-mono text-sm font-semibold tabular-nums">
                {formatPaiseInr(latestProbe.available_cash_paise)}
              </div>
            </div>
            <div className="rounded-lg border border-[#232730] bg-[#0E1014] p-3">
              <div className="text-xs text-[#A0A8B8]">Collateral Margin</div>
              <div className="mt-1 font-mono text-sm font-semibold tabular-nums">
                {formatPaiseInr(latestProbe.collateral_margin_paise)}
              </div>
            </div>
          </div>

          <ul className="grid gap-2 sm:grid-cols-2">
            {latestProbe.checks.map((chk) => (
              <li
                key={chk.name}
                className="flex items-start justify-between gap-2 rounded-lg border border-[#232730] bg-[#0E1014] px-3 py-2 text-xs"
              >
                <div>
                  <div className="font-medium text-[#F3F5F8]">{chk.name}</div>
                  <div className="text-[#A0A8B8]">{chk.detail}</div>
                </div>
                <span
                  className={`shrink-0 rounded-full px-2 py-0.5 font-mono text-[11px] ${
                    chk.passed
                      ? "bg-emerald-950/60 text-emerald-300"
                      : "bg-rose-950/60 text-rose-300"
                  }`}
                >
                  {chk.passed ? "PASS" : "FAIL"}
                </span>
              </li>
            ))}
          </ul>
        </div>
      )}

      <div className="mt-4">
        <h4 className="mb-2 text-xs font-semibold uppercase tracking-wide text-[#A0A8B8]">
          Recent Check History ({history.length})
        </h4>
        <div className="space-y-1.5">
          {history.map((item) => (
            <div
              key={item.probe_id}
              className="flex items-center justify-between rounded-md border border-[#232730] bg-[#0E1014] px-3 py-1.5 font-mono text-xs"
            >
              <span>{item.created_at}</span>
              <span>
                {item.overall_status} · {item.latency_ms} ms
              </span>
            </div>
          ))}
        </div>
      </div>
    </aside>
  );
}
