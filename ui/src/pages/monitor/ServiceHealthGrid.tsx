import type { MonitorServiceHealthDto } from "@/lib/api";

export interface ServiceHealthGridProps {
  services: MonitorServiceHealthDto[];
}

export function ServiceHealthGrid({ services }: ServiceHealthGridProps) {
  return (
    <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4" data-testid="service-health-grid">
      {services.map((svc) => {
        const ok = svc.status.toUpperCase() === "HEALTHY" || svc.status.toUpperCase() === "OK";
        return (
          <div
            key={svc.service}
            className="rounded-xl border border-[#232730] bg-[#12151C] p-3.5 text-xs"
          >
            <div className="flex items-center justify-between gap-2">
              <span className="font-semibold text-[#F3F5F8]">{svc.service}</span>
              <span
                className={`rounded-full px-2 py-0.5 font-mono text-[11px] font-semibold ${
                  ok ? "bg-emerald-950/60 text-emerald-300" : "bg-amber-950/60 text-amber-300"
                }`}
              >
                {svc.status}
              </span>
            </div>
            <div className="mt-1.5 flex items-center justify-between text-[#A0A8B8]">
              <span className="truncate">{svc.detail}</span>
              <span className="shrink-0 font-mono tabular-nums">{svc.latency_ms} ms</span>
            </div>
          </div>
        );
      })}
    </div>
  );
}
