import type { MonitorServiceHealthDto } from "@/lib/api";

export interface ServiceHealthGridProps {
  services: MonitorServiceHealthDto[];
  loading?: boolean;
  compact?: boolean;
}

const STATUS_STYLE_MAP: Record<string, string> = {
  HEALTHY: "bg-emerald-950/70 text-emerald-300 border border-emerald-500/30",
  OK: "bg-emerald-950/70 text-emerald-300 border border-emerald-500/30",
  ARMED: "bg-emerald-950/70 text-emerald-300 border border-emerald-500/30",
  "IP OK": "bg-emerald-950/70 text-emerald-300 border border-emerald-500/30",
  STANDBY: "bg-slate-800/70 text-slate-300 border border-slate-600/30",
  PAUSED: "bg-slate-800/70 text-slate-300 border border-slate-600/30",
  DEGRADED: "bg-amber-950/70 text-amber-300 border border-amber-500/30",
  OFFLINE: "bg-rose-950/70 text-rose-300 border border-rose-500/30",
};

const TIER_LABEL_MAP: Record<string, string> = {
  core: "Core",
  infra: "Infra",
  trading: "Trading",
  observability: "Monitor",
};

export function ServiceHealthGrid({
  services,
  loading = false,
  compact = false,
}: ServiceHealthGridProps) {
  if (loading && services.length === 0) {
    return (
      <div
        className={`grid gap-3 ${compact ? "grid-cols-2" : "sm:grid-cols-2 lg:grid-cols-5"}`}
        data-testid="service-health-grid-loading"
      >
        {Array.from({ length: compact ? 4 : 10 }).map((_, idx) => (
          <div
            key={idx}
            className="h-20 animate-pulse rounded-xl border border-[#232730] bg-[#12151C] p-3.5"
          />
        ))}
      </div>
    );
  }

  return (
    <div
      className={`grid gap-3 ${compact ? "grid-cols-2" : "sm:grid-cols-2 lg:grid-cols-5"}`}
      data-testid="service-health-grid"
    >
      {services.map((svc) => {
        const statusKey = svc.status.toUpperCase();
        const badgeClass =
          STATUS_STYLE_MAP[statusKey] ??
          "bg-amber-950/60 text-amber-300 border border-amber-500/30";
        const tierLabel = svc.tier ? (TIER_LABEL_MAP[svc.tier.toLowerCase()] ?? svc.tier) : null;
        return (
          <div
            key={svc.service}
            className="flex flex-col justify-between rounded-xl border border-[#232730] bg-[#12151C] p-3.5 text-xs transition-colors hover:border-[#323846]"
          >
            <div className="flex items-start justify-between gap-2">
              <div className="min-w-0">
                <div className="truncate font-semibold text-[#F3F5F8]">
                  {svc.display_name || svc.service}
                </div>
                <div className="mt-0.5 flex items-center gap-1.5 text-[10px] text-[#6E7788]">
                  <span className="truncate font-mono">{svc.service}</span>
                  {tierLabel && (
                    <span className="shrink-0 rounded bg-[#1B1F28] px-1.5 py-0.5 text-[9px] uppercase tracking-wider text-[#A0A8B8]">
                      {tierLabel}
                    </span>
                  )}
                </div>
              </div>
              <span
                className={`shrink-0 rounded-full px-2 py-0.5 font-mono text-[10px] font-semibold ${badgeClass}`}
              >
                {svc.status}
              </span>
            </div>
            <div className="mt-2.5 flex items-center justify-between gap-2 text-[#A0A8B8]">
              <span className="truncate text-[11px]">{svc.detail}</span>
              <span className="shrink-0 font-mono text-[11px] tabular-nums text-[#D5DCE6]">
                {svc.latency_ms} ms
              </span>
            </div>
          </div>
        );
      })}
    </div>
  );
}
