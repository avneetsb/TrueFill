import { useState } from "react";

export interface DegradedObsBannerProps {
  degraded: boolean;
  sourceLabel?: string;
  onRetry?: () => void;
  retrying?: boolean;
}

export function DegradedObsBanner({
  degraded,
  sourceLabel = "cached 5-minute snapshots",
  onRetry,
  retrying = false,
}: DegradedObsBannerProps) {
  const [guideOpen, setGuideOpen] = useState(false);

  if (!degraded) return null;
  return (
    <div
      role="status"
      data-testid="degraded-obs-banner"
      className="space-y-2 rounded-xl border border-amber-500/50 bg-amber-950/35 px-4 py-3 text-xs text-amber-200"
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <div className="font-semibold text-amber-100">
            Minimal-RAM Mode Active — Metrics Collector Delayed
          </div>
          <p className="mt-0.5 text-amber-200/90">
            The optional monitoring suite is currently stopped. Charts are safely displaying{" "}
            {sourceLabel} while live service health and log streaming remain fully operational.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {onRetry && (
            <button
              type="button"
              onClick={onRetry}
              disabled={retrying}
              className="rounded-lg border border-amber-400/40 bg-amber-900/50 px-3 py-1.5 font-semibold text-amber-100 hover:bg-amber-800/60 disabled:opacity-50"
            >
              {retrying ? "Probing..." : "Retry Metrics Probe"}
            </button>
          )}
          <button
            type="button"
            onClick={() => setGuideOpen((v) => !v)}
            className="rounded-lg border border-amber-500/30 px-3 py-1.5 font-medium text-amber-200 hover:bg-amber-900/40"
          >
            {guideOpen ? "Hide Startup Guide" : "View Startup Guide"}
          </button>
        </div>
      </div>

      {guideOpen && (
        <div className="rounded-lg border border-amber-500/30 bg-[#0A0B0D]/80 p-3 text-[11px] text-[#D5DCE6]">
          <div className="font-semibold text-[#F3F5F8]">Start Optional Monitoring Suite</div>
          <p className="mt-1 text-[#A0A8B8]">
            Run the command below from your TrueFill workspace to start metrics history, order
            traces, alert routing, and dashboards inside the permanent 1.28 GB cap:
          </p>
          <pre className="mt-2 overflow-x-auto rounded bg-[#12151C] px-3 py-2 font-mono text-emerald-300">
            docker compose --profile obs up -d
          </pre>
        </div>
      )}
    </div>
  );
}
