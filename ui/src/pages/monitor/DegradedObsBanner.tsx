export interface DegradedObsBannerProps {
  degraded: boolean;
  sourceLabel?: string;
}

export function DegradedObsBanner({
  degraded,
  sourceLabel = "cached 5-minute snapshots",
}: DegradedObsBannerProps) {
  if (!degraded) return null;
  return (
    <div
      role="status"
      data-testid="degraded-obs-banner"
      className="rounded-xl border border-amber-500/50 bg-amber-950/35 px-4 py-3 text-xs text-amber-200"
    >
      <strong>Minimal-RAM Mode Active:</strong> The optional monitoring suite is currently stopped.
      Charts are safely displaying {sourceLabel} while live service health and log streaming remain
      fully operational.
    </div>
  );
}
