import {
  formatStorageBytes,
  type MonitorGrafanaStatusDto,
  type MonitorStorageBudgetDto,
} from "@/lib/api";

export interface StorageBudgetCardProps {
  budget: MonitorStorageBudgetDto;
  grafanaStatus?: MonitorGrafanaStatusDto;
  showGrafanaCard?: boolean;
  trimming?: boolean;
  onTrimNow: () => void;
}

export function StorageBudgetCard({
  budget,
  grafanaStatus,
  showGrafanaCard = false,
  trimming = false,
  onTrimNow,
}: StorageBudgetCardProps) {
  const clampedPct = Math.min(100, Math.max(0, Math.round(budget.utilization_pct)));
  const autoTrimActive = budget.auto_trim_recommended || clampedPct >= 90;
  const grafanaEnabled = grafanaStatus?.enabled ?? grafanaStatus?.sso_enabled ?? true;
  const grafanaReachable = grafanaStatus?.reachable ?? grafanaEnabled;
  const deepLink = grafanaStatus?.deep_link_url ?? grafanaStatus?.deep_link_path ?? "/grafana/";
  const statusNote =
    grafanaStatus?.status_note ??
    grafanaStatus?.note ??
    "Signed-in operator session forwarded automatically via zero-trust proxy.";

  return (
    <div className={`grid gap-4 ${showGrafanaCard ? "lg:grid-cols-3" : ""}`}>
      <div
        className={`space-y-3 rounded-xl border border-[#232730] bg-[#12151C] p-4 text-xs ${
          showGrafanaCard ? "lg:col-span-2" : ""
        }`}
        data-testid="storage-budget-card"
      >
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h3 className="text-sm font-semibold text-[#F3F5F8]">
              Monitoring Storage Cap (&lt;= 1.28 GB)
            </h3>
            <p className="text-[#A0A8B8]">
              Hard ceiling across metrics, live log ring, compressed 14-day archive, and order
              traces.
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
              clampedPct >= 98
                ? "bg-rose-500"
                : autoTrimActive
                  ? "bg-amber-500"
                  : "bg-emerald-500"
            }`}
            style={{ width: `${clampedPct}%` }}
          />
        </div>

        {autoTrimActive && (
          <div
            role="alert"
            className="rounded-lg border border-amber-500/50 bg-amber-950/40 px-3 py-2 text-amber-200"
          >
            <strong>90% Auto-Trim Threshold Reached:</strong> Oldest compressed log archive
            segments are queued for automatic pruning to stay permanently below 1.28 GB.
          </div>
        )}

        <div className="grid gap-2 sm:grid-cols-4">
          <div className="rounded-lg border border-[#232730] bg-[#0E1014] p-2.5">
            <div className="text-[#A0A8B8]">Metrics History (14d)</div>
            <div className="mt-0.5 font-mono font-semibold tabular-nums">
              {formatStorageBytes(budget.prometheus_bytes)}
            </div>
            <div className="mt-0.5 text-[10px] text-[#6E7788]">Cap 512 MB</div>
          </div>
          <div className="rounded-lg border border-[#232730] bg-[#0E1014] p-2.5">
            <div className="text-[#A0A8B8]">Live Log Stream (7d)</div>
            <div className="mt-0.5 font-mono font-semibold tabular-nums">
              {formatStorageBytes(budget.nats_tf_logs_bytes)}
            </div>
            <div className="mt-0.5 text-[10px] text-[#6E7788]">Cap 256 MB</div>
          </div>
          <div className="rounded-lg border border-[#232730] bg-[#0E1014] p-2.5">
            <div className="text-[#A0A8B8]">Compressed Log Archive</div>
            <div className="mt-0.5 font-mono font-semibold tabular-nums">
              {formatStorageBytes(budget.zstd_archive_bytes)}
            </div>
            <div className="mt-0.5 text-[10px] text-[#6E7788]">Cap 256 MB</div>
          </div>
          <div className="rounded-lg border border-[#232730] bg-[#0E1014] p-2.5">
            <div className="text-[#A0A8B8]">Order Trace Storage</div>
            <div className="mt-0.5 font-mono font-semibold tabular-nums">
              {formatStorageBytes(budget.tempo_bytes)}
            </div>
            <div className="mt-0.5 text-[10px] text-[#6E7788]">Cap 256 MB</div>
          </div>
        </div>
      </div>

      {showGrafanaCard && (
        <div
          className="flex flex-col justify-between gap-3 rounded-xl border border-[#232730] bg-[#12151C] p-4 text-xs"
          data-testid="grafana-deep-link-card"
        >
          <div className="space-y-2">
            <div className="flex items-center justify-between gap-2">
              <h3 className="text-sm font-semibold text-[#F3F5F8]">
                Authenticated Grafana Deep-Link
              </h3>
              <span
                className={`rounded-full px-2 py-0.5 font-mono text-[10px] font-semibold ${
                  grafanaReachable
                    ? "bg-emerald-950/70 text-emerald-300"
                    : "bg-slate-800/80 text-slate-300"
                }`}
              >
                {grafanaReachable ? "ONLINE" : "PAUSED"}
              </span>
            </div>
            <p className="text-[#A0A8B8]">{statusNote}</p>
            <div className="flex flex-wrap gap-1.5 pt-1">
              <span className="rounded-full border border-emerald-500/30 bg-emerald-950/40 px-2 py-0.5 text-[10px] font-medium text-emerald-200">
                Zero-Trust Sign-In Active
              </span>
              <span className="rounded-full border border-[#323846] bg-[#0E1014] px-2 py-0.5 text-[10px] font-medium text-[#D5DCE6]">
                Anonymous Access Blocked
              </span>
            </div>
          </div>
          <a
            href={deepLink}
            target="_blank"
            rel="noopener noreferrer"
            className="inline-flex items-center justify-center rounded-lg bg-[#262C38] px-3.5 py-2 font-semibold text-white transition-colors hover:bg-[#323846]"
          >
            Launch Authenticated Grafana Dashboard &#x2197;
          </a>
        </div>
      )}
    </div>
  );
}
