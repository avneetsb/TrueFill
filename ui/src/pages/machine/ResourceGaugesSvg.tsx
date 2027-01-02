import { Cpu, HardDrive, MemoryStick } from "lucide-react";
import { Card, CardContent } from "@/components/ui/card";

interface GaugeProps {
  label: string;
  pct: number;
  detail: string;
  sublabel: string;
  tone?: "emerald" | "amber" | "danger" | "sky";
  icon: React.ReactNode;
}

const TONE_STROKE: Record<string, string> = {
  emerald: "#10b981",
  amber: "#f59e0b",
  danger: "#ef4444",
  sky: "#0ea5e9",
};

function CircularGauge({ label, pct, detail, sublabel, tone = "emerald", icon }: GaugeProps) {
  const clamped = Math.max(0, Math.min(100, Math.round(pct)));
  const r = 34;
  const c = 2 * Math.PI * r;
  const offset = c - (clamped / 100) * c;
  const stroke = TONE_STROKE[tone] ?? TONE_STROKE.emerald;

  return (
    <Card className="border-border/70">
      <CardContent className="flex items-center gap-4 p-4">
        <div className="relative h-20 w-20 shrink-0" role="meter" aria-label={label} aria-valuenow={clamped} aria-valuemin={0} aria-valuemax={100}>
          <svg viewBox="0 0 84 84" className="h-20 w-20 -rotate-90" aria-hidden="true">
            <circle cx="42" cy="42" r={r} fill="none" stroke="currentColor" strokeOpacity="0.14" strokeWidth="8" />
            <circle
              cx="42"
              cy="42"
              r={r}
              fill="none"
              stroke={stroke}
              strokeWidth="8"
              strokeLinecap="round"
              strokeDasharray={c}
              strokeDashoffset={offset}
            />
          </svg>
          <div className="absolute inset-0 flex flex-col items-center justify-center">
            <span className="font-mono text-sm font-semibold">{clamped}%</span>
          </div>
        </div>
        <div className="min-w-0 space-y-1">
          <div className="flex items-center gap-1.5 text-sm font-medium">
            {icon}
            <span className="truncate">{label}</span>
          </div>
          <div className="font-mono text-xs font-semibold text-foreground">{detail}</div>
          <div className="text-xs text-muted-foreground">{sublabel}</div>
        </div>
      </CardContent>
    </Card>
  );
}

export interface ResourceGaugesSvgProps {
  cpuPct: number;
  cpuCores: number;
  ramPct: number;
  usedRamTenthsGb: number;
  totalRamGb: number;
  diskUsedPct: number;
  freeDiskGb: number;
  totalDiskGb: number;
  computeModeLabel: string;
}

export function ResourceGaugesSvg({
  cpuPct,
  cpuCores,
  ramPct,
  usedRamTenthsGb,
  totalRamGb,
  diskUsedPct,
  freeDiskGb,
  totalDiskGb,
  computeModeLabel,
}: ResourceGaugesSvgProps) {
  const usedRamGb = (usedRamTenthsGb / 10).toFixed(1);
  const diskTone = diskUsedPct >= 90 ? "danger" : diskUsedPct >= 80 ? "amber" : "emerald";
  const ramTone = ramPct >= 85 ? "danger" : ramPct >= 70 ? "amber" : "sky";
  const cpuTone = cpuPct >= 85 ? "danger" : cpuPct >= 65 ? "amber" : "emerald";

  return (
    <div className="grid gap-3 grid-cols-1 sm:grid-cols-2 lg:grid-cols-3" data-testid="resource-gauges">
      <CircularGauge
        label="Processor"
        pct={cpuPct}
        detail={`${cpuCores} cores · ${computeModeLabel}`}
        sublabel="Safe headroom reserved for live checks"
        tone={cpuTone}
        icon={<Cpu className="h-4 w-4 text-emerald-500" />}
      />
      <CircularGauge
        label="Memory"
        pct={ramPct}
        detail={`${usedRamGb} GB / ${totalRamGb} GB used`}
        sublabel={totalRamGb >= 64 ? "Local AI helper eligible" : "Auto-sized for smaller memory"}
        tone={ramTone}
        icon={<MemoryStick className="h-4 w-4 text-sky-500" />}
      />
      <CircularGauge
        label="Local Disk"
        pct={diskUsedPct}
        detail={`${freeDiskGb} GB free of ${totalDiskGb} GB`}
        sublabel={freeDiskGb >= 100 ? "Healthy headroom for 5-year history" : "Older raw buffers trim automatically"}
        tone={diskTone}
        icon={<HardDrive className="h-4 w-4 text-amber-500" />}
      />
    </div>
  );
}
