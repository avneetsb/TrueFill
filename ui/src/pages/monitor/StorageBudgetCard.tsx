import { formatStorageBytes, type MonitorStorageBudgetDto } from "@/lib/api";

export interface StorageBudgetCardProps {
  budget: MonitorStorageBudgetDto;
  trimming?: boolean;
  onTrimNow: () => void;
}

export function StorageBudgetCard({
  budget,
  trimming = false,
  onTrimNow,
}: StorageBudgetCardProps) {
  const clampedPct = Math.min(100, Math.max(0, Math.round(budget.utilization_pct)));
  const autoTrimActive = budget.auto_trim_recommended || clampedPct >= 90;

  return (
    <div
      className="space-y-3 rounded-xl border border-[#232730] bg-[#12151C] p-4 text-xs"
      data-testid="storage-budget-card"
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 className="text-sm font-semibold text-[#F3F5F8]">
            Monitoring Storage Cap (&lt;= 1.28 GB)
          </h3>
          <p className="text-[#A0A8B8]">
            Hard ceiling across metrics, live log ring, compressed 14-day archive, and order traces.
          </p>
        </div>
        <div className="flex items-center gap-2">
          <span className="font-mono font-semibold tabular-nums text-[#F3F5F8]">
            {formatStorageBytes(budget.total_bytes)} / 1.28 GB ({clampedPct}%)
          </span>
          <button
            type="button"
            onClick={onTrimNow}
            disabled={trimming}
            className="rounded-lg border border-blue-500/40 bg-blue-950/40 px-3 py-1.5 font-semibold text-blue-200 hover:bg-blue-900/50 disabled:opacity-50"
          >
            {trimming ? "Trimming..." : "Trim Now"}
          </button>
        </div>
      </div>

      <div className="h-2.5 w-full overflow-hidden rounded-full bg-[#0A0B0D]">
        <div
          className={`h-full transition-all ${
            autoTrimActive ? "bg-amber-500" : "bg-emerald-500"
          }`}
          style={{ width: `${clampedPct}%` }}
        />
      </div>

      {autoTrimActive && (
        <div
          role="alert"
          className="rounded-lg border border-amber-500/50 bg-amber-950/40 px-3 py-2 text-amber-200"
        >
          <strong>90% Auto-Trim Threshold Reached:</strong> Oldest compressed log archive segments
          are queued for automatic pruning to stay permanently below 1.28 GB.
        </div>
      )}

      <div className="grid gap-2 sm:grid-cols-4">
        <div className="rounded-lg border border-[#232730] bg-[#0E1014] p-2.5">
          <div className="text-[#A0A8B8]">Metrics History (14d)</div>
          <div className="mt-0.5 font-mono font-semibold tabular-nums">
            {formatStorageBytes(budget.prometheus_bytes)}
          </div>
        </div>
        <div className="rounded-lg border border-[#232730] bg-[#0E1014] p-2.5">
          <div className="text-[#A0A8B8]">Live Log Stream (7d)</div>
          <div className="mt-0.5 font-mono font-semibold tabular-nums">
            {formatStorageBytes(budget.nats_tf_logs_bytes)}
          </div>
        </div>
        <div className="rounded-lg border border-[#232730] bg-[#0E1014] p-2.5">
          <div className="text-[#A0A8B8]">Compressed Log Archive</div>
          <div className="mt-0.5 font-mono font-semibold tabular-nums">
            {formatStorageBytes(budget.zstd_archive_bytes)}
          </div>
        </div>
        <div className="rounded-lg border border-[#232730] bg-[#0E1014] p-2.5">
          <div className="text-[#A0A8B8]">Order Trace Storage</div>
          <div className="mt-0.5 font-mono font-semibold tabular-nums">
            {formatStorageBytes(budget.tempo_bytes)}
          </div>
        </div>
      </div>
    </div>
  );
}
