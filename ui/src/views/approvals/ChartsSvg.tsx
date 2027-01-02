import { formatPaiseInr } from "@/lib/api";
import type {
  CompletedTodayNode,
  HourlyActivityBucket,
  RecoveryStepNode,
} from "./types";

/** Paper 04.1: Alerts by Priority Donut SVG (Urgent / Action Needed / Heads-Up / Daily Summary). */
export function AlertsPriorityDonutSvg({
  urgent,
  actionNeeded,
  headsUp,
  dailySummary,
}: {
  urgent: number;
  actionNeeded: number;
  headsUp: number;
  dailySummary: number;
}) {
  const total = Math.max(0, urgent + actionNeeded + headsUp + dailySummary);
  const safeTotal = total || 1;
  const r = 42;
  const c = 2 * Math.PI * r;
  const segments = [
    { key: "Urgent", value: urgent, color: "#e11d48", hint: "Act now" },
    { key: "Action Needed", value: actionNeeded, color: "#f59e0b", hint: "Review trade" },
    { key: "Heads-Up", value: headsUp, color: "#3b82f6", hint: "FYI only" },
    { key: "Daily Summary", value: dailySummary, color: "#10b981", hint: "Digests" },
  ];
  let offset = 0;

  return (
    <div className="flex flex-wrap items-center gap-5" data-testid="alerts-priority-donut">
      <svg viewBox="0 0 112 112" className="h-28 w-28 shrink-0" role="img" aria-label="Alerts by priority donut chart">
        <circle cx="56" cy="56" r={r} fill="none" stroke="#1c2029" strokeWidth="14" />
        {total > 0 &&
          segments.map((seg) => {
            if (seg.value <= 0) return null;
            const len = (seg.value / safeTotal) * c;
            const dashOffset = -offset;
            offset += len;
            return (
              <circle
                key={seg.key}
                cx="56"
                cy="56"
                r={r}
                fill="none"
                stroke={seg.color}
                strokeWidth="14"
                strokeDasharray={`${len} ${c - len}`}
                strokeDashoffset={dashOffset}
                transform="rotate(-90 56 56)"
              />
            );
          })}
        <text x="56" y="54" textAnchor="middle" fill="#f3f5f8" fontSize="22" fontWeight="700">
          {total}
        </text>
        <text x="56" y="70" textAnchor="middle" fill="#8b95a7" fontSize="8" letterSpacing="0.08em">
          ALERTS
        </text>
      </svg>

      <div className="min-w-[160px] flex-1 space-y-2 text-xs">
        {segments.map((seg) => {
          const pct = Math.round((seg.value / safeTotal) * 100);
          return (
            <div key={seg.key} className="flex items-center justify-between gap-3">
              <div className="flex items-center gap-2">
                <span className="h-2.5 w-2.5 rounded-full" style={{ backgroundColor: seg.color }} />
                <div>
                  <p className="font-medium text-[#f3f5f8]">{seg.key}</p>
                  <p className="text-[10px] text-[#6e7788]">{seg.hint}</p>
                </div>
              </div>
              <span className="font-mono text-[#d5dce6]">
                {seg.value} <span className="text-[#6e7788]">{total > 0 ? `${pct}%` : "0%"}</span>
              </span>
            </div>
          );
        })}
      </div>
    </div>
  );
}

/** Paper 04.1: Stacked Hourly Alerts Activity (09:00..23:00 IST). */
export function HourlyAlertsBarSvg({ buckets }: { buckets: HourlyActivityBucket[] }) {
  const maxVal = Math.max(
    4,
    ...buckets.map((b) => b.urgent + b.action_needed + b.info),
  );
  const w = 440;
  const h = 112;
  const padB = 22;
  const innerH = h - padB - 10;
  const barW = Math.max(10, Math.floor((w - 24) / Math.max(buckets.length, 1)) - 8);

  return (
    <div className="space-y-2" data-testid="hourly-alerts-chart">
      <svg viewBox={`0 0 ${w} ${h}`} className="w-full" role="img" aria-label="Hourly alerts activity IST chart">
        {[0.25, 0.5, 0.75, 1].map((frac) => {
          const y = h - padB - frac * innerH;
          return (
            <line
              key={frac}
              x1="12"
              x2={w - 8}
              y1={y}
              y2={y}
              stroke="#1c2029"
              strokeWidth="1"
            />
          );
        })}
        {buckets.map((b, idx) => {
          const x = 14 + idx * ((w - 28) / Math.max(buckets.length, 1));
          const infoH = (b.info / maxVal) * innerH;
          const actH = (b.action_needed / maxVal) * innerH;
          const urgH = (b.urgent / maxVal) * innerH;
          const base = h - padB;
          return (
            <g key={b.hour_ist}>
              {infoH > 0 && (
                <rect x={x} y={base - infoH} width={barW} height={infoH} rx="2" fill="#3b82f6" />
              )}
              {actH > 0 && (
                <rect
                  x={x}
                  y={base - infoH - actH}
                  width={barW}
                  height={actH}
                  rx="2"
                  fill="#f59e0b"
                />
              )}
              {urgH > 0 && (
                <rect
                  x={x}
                  y={base - infoH - actH - urgH}
                  width={barW}
                  height={urgH}
                  rx="2"
                  fill="#e11d48"
                />
              )}
              {idx % 2 === 0 && (
                <text
                  x={x + barW / 2}
                  y={h - 6}
                  textAnchor="middle"
                  fill="#6e7788"
                  fontSize="9"
                  fontFamily="monospace"
                >
                  {b.hour_ist}
                </text>
              )}
            </g>
          );
        })}
      </svg>
    </div>
  );
}

/** Paper 04.1 / 04.4: Circular countdown ring shifting amber (>30s) -> pulsing crimson (<=30s). */
export function ApprovalCountdownRingSvg({
  remainingSecs,
  totalSecs = 120,
}: {
  remainingSecs: number;
  totalSecs?: number;
}) {
  const safeTotal = Math.max(1, totalSecs);
  const clamped = Math.max(0, Math.min(safeTotal, remainingSecs));
  const r = 18;
  const c = 2 * Math.PI * r;
  const pct = clamped / safeTotal;
  const urgent = clamped <= 30;
  const mins = Math.floor(clamped / 60);
  const secs = clamped % 60;
  const label = mins > 0 ? `${mins}:${String(secs).padStart(2, "0")}` : `${secs}s`;

  return (
    <div
      className={`inline-flex items-center gap-2 ${urgent ? "motion-reduce:animate-none animate-pulse" : ""}`}
      data-testid="approval-countdown-ring"
    >
      <svg viewBox="0 0 44 44" className="h-10 w-10" role="img" aria-label={`Expires in ${clamped} seconds`}>
        <circle cx="22" cy="22" r={r} fill="none" stroke="#1c2029" strokeWidth="4" />
        <circle
          cx="22"
          cy="22"
          r={r}
          fill="none"
          stroke={urgent ? "#e11d48" : "#f59e0b"}
          strokeWidth="4"
          strokeLinecap="round"
          strokeDasharray={`${pct * c} ${c}`}
          transform="rotate(-90 22 22)"
        />
        <text x="22" y="25" textAnchor="middle" fill={urgent ? "#fda4af" : "#fcd34d"} fontSize="9" fontWeight="700" fontFamily="monospace">
          {label}
        </text>
      </svg>
    </div>
  );
}

/** Paper 04.1: Exact Rupee Risk vs Reward horizontal bar. */
export function RiskRewardBarSvg({
  maxLossPaise,
  maxGainPaise,
  breakevenRange,
}: {
  maxLossPaise: number;
  maxGainPaise: number;
  breakevenRange?: string;
}) {
  const loss = Math.max(0, Math.abs(maxLossPaise));
  const gain = Math.max(0, Math.abs(maxGainPaise));
  const total = loss + gain || 1;
  const lossPct = Math.round((loss / total) * 100);
  const gainPct = 100 - lossPct;

  return (
    <div className="space-y-2" data-testid="risk-reward-bar">
      <div className="flex items-center justify-between text-xs font-mono">
        <span className="text-rose-300">Max Loss: -{formatPaiseInr(loss)}</span>
        <span className="text-emerald-300">Max Gain: +{formatPaiseInr(gain)}</span>
      </div>
      <div className="flex h-3 w-full overflow-hidden rounded-full bg-[#1c2029]">
        <div className="h-full bg-rose-500/80" style={{ width: `${lossPct}%` }} />
        <div className="h-full w-0.5 bg-white/80" />
        <div className="h-full bg-emerald-500/80" style={{ width: `${gainPct}%` }} />
      </div>
      {breakevenRange && (
        <p className="text-center font-mono text-[10px] text-[#8b95a7]">
          Break-even: {breakevenRange}
        </p>
      )}
    </div>
  );
}

/** Paper 04.1: Horizontal Completed Approvals Today Timeline. */
export function CompletedTodayTimelineSvg({ items }: { items: CompletedTodayNode[] }) {
  if (items.length === 0) {
    return (
      <p className="text-xs text-[#6e7788]">No decisions recorded yet today.</p>
    );
  }
  return (
    <div className="overflow-x-auto pb-1" data-testid="completed-today-timeline">
      <div className="flex min-w-[540px] items-start justify-between gap-2">
        {items.map((node, idx) => {
          const color =
            node.outcome === "APPROVED" || node.outcome === "APPLIED"
              ? "border-emerald-400 text-emerald-300"
              : node.outcome === "REDUCED"
                ? "border-blue-400 text-blue-300"
                : node.outcome === "REJECTED" || node.outcome === "BLOCKED"
                  ? "border-rose-400 text-rose-300"
                  : "border-amber-400 text-amber-300";
          return (
            <div key={`${node.time_ist}-${node.label}-${idx}`} className="flex flex-1 flex-col items-center text-center">
              <span className="mb-1.5 font-mono text-[10px] text-[#8b95a7]">{node.time_ist}</span>
              <div className="flex w-full items-center">
                <div className={`h-0.5 flex-1 ${idx === 0 ? "bg-transparent" : "bg-[#232730]"}`} />
                <span className={`h-4 w-4 shrink-0 rounded-full border-2 bg-[#0e1014] ${color}`} />
                <div
                  className={`h-0.5 flex-1 ${
                    idx === items.length - 1 ? "bg-transparent" : "bg-[#232730]"
                  }`}
                />
              </div>
              <p className="mt-1.5 truncate text-[11px] font-semibold text-[#f3f5f8]">{node.label}</p>
              <p className={`text-[10px] ${color.split(" ")[1] ?? "text-[#8b95a7]"}`}>
                {node.summary}
              </p>
            </div>
          );
        })}
      </div>
    </div>
  );
}

/** Paper 04.2: 5-Step Safety Lock & Cooldown Recovery Timeline. */
export function SafetyRecoveryTimelineSvg({ steps }: { steps: RecoveryStepNode[] }) {
  return (
    <div className="overflow-x-auto pb-1" data-testid="safety-recovery-timeline">
      <div className="flex min-w-[520px] items-start justify-between gap-2">
        {steps.map((s, idx) => {
          const ring =
            s.status === "DONE"
              ? "border-emerald-400 bg-emerald-500/20"
              : s.status === "ACTIVE"
                ? "border-amber-400 bg-amber-500/20"
                : "border-[#323846] bg-[#12151c]";
          return (
            <div key={s.step} className="flex flex-1 flex-col items-center text-center">
              <div className="flex w-full items-center">
                <div className={`h-0.5 flex-1 ${idx === 0 ? "bg-transparent" : "bg-[#232730]"}`} />
                <span className={`h-4 w-4 shrink-0 rounded-full border-2 ${ring}`} />
                <div
                  className={`h-0.5 flex-1 ${
                    idx === steps.length - 1 ? "bg-transparent" : "bg-[#232730]"
                  }`}
                />
              </div>
              <p className="mt-2 text-[11px] font-semibold text-[#f3f5f8]">
                {s.step}. {s.title}
              </p>
              <p className="text-[10px] text-[#8b95a7]">{s.detail}</p>
            </div>
          );
        })}
      </div>
    </div>
  );
}
