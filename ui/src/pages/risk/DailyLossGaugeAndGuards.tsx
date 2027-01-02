import { CalendarDays, ShieldCheck } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import {
  formatBpsPct,
  formatPaiseInr,
  type ExecutionGuardTileDto,
  type RiskRulesOverviewDto,
} from "@/lib/api";

export interface DailyLossGaugeAndGuardsProps {
  overview: RiskRulesOverviewDto;
  upcomingHolidays?: Array<{ date: string; title: string; exchange: string }>;
}

function SemiGauge({ usedBps }: { usedBps: number }) {
  const clamped = Math.max(0, Math.min(10000, usedBps));
  const r = 68;
  const halfCirc = Math.PI * r;
  const fillLen = (clamped / 10000) * halfCirc;
  const color =
    clamped >= 8000 ? "#EF4444" : clamped >= 5000 ? "#F59E0B" : "#10B981";

  return (
    <svg
      width="180"
      height="104"
      viewBox="0 0 180 104"
      className="mx-auto"
      aria-label={`Daily loss used ${formatBpsPct(clamped)}`}
    >
      <path
        d="M 22 90 A 68 68 0 0 1 158 90"
        fill="none"
        stroke="#232730"
        strokeWidth="14"
        strokeLinecap="round"
      />
      <path
        d="M 22 90 A 68 68 0 0 1 158 90"
        fill="none"
        stroke={color}
        strokeWidth="14"
        strokeLinecap="round"
        strokeDasharray={`${fillLen} ${halfCirc}`}
      />
      <text
        x="90"
        y="74"
        textAnchor="middle"
        className="fill-[#F3F5F8] font-mono text-lg font-bold tabular-nums"
      >
        {formatBpsPct(clamped)}
      </text>
      <text
        x="90"
        y="92"
        textAnchor="middle"
        className="fill-[#8B93A7] text-[10px]"
      >
        of daily cap used
      </text>
    </svg>
  );
}

function GuardTile({ guard }: { guard: ExecutionGuardTileDto }) {
  const badgeVariant =
    guard.status === "ACTIVE"
      ? "success"
      : guard.status === "WARN"
        ? "warning"
        : "destructive";
  return (
    <div className="flex flex-col justify-between gap-2 rounded-lg border border-[#232730] bg-[#14171E] p-3">
      <div className="flex items-start justify-between gap-2">
        <span className="text-xs font-medium text-[#F3F5F8]">{guard.label}</span>
        <Badge variant={badgeVariant} className="shrink-0 text-[10px]">
          {guard.status}
        </Badge>
      </div>
      <div>
        <div className="font-mono text-sm font-semibold tabular-nums text-[#F3F5F8]">
          {guard.value}
        </div>
        <div className="mt-0.5 text-[11px] text-[#8B93A7]">{guard.detail}</div>
      </div>
    </div>
  );
}

const DEFAULT_TIMELINE = [
  { date: "Tuesday", title: "Weekly Index Expiry (+2% extra short option margin)", exchange: "NSE" },
  { date: "Thursday", title: "Sensex Weekly Expiry (+2% extra short option margin)", exchange: "BSE" },
  { date: "15:00 IST", title: "Automatic intraday square-off (Stocks & Equity)", exchange: "NSE / BSE" },
  { date: "22:55 IST", title: "Automatic intraday square-off (Commodities)", exchange: "MCX" },
];

/**
 * Daily Loss SVG semi-gauge, Monthly Drawdown Brake bar, Upcoming Expiry/Cutoff timeline,
 * and the 7 Execution Protection & Bad-Fill Safety Guards strip.
 */
export function DailyLossGaugeAndGuards({
  overview,
  upcomingHolidays = DEFAULT_TIMELINE,
}: DailyLossGaugeAndGuardsProps) {
  return (
    <section className="space-y-4" aria-label="Loss caps and execution safety guards">
      <div className="grid gap-4 lg:grid-cols-3">
        <div className="rounded-xl border border-[#232730] bg-[#0E1014] p-4">
          <h2 className="text-sm font-semibold text-[#F3F5F8]">
            Daily Loss Safety Gauge
          </h2>
          <p className="mt-0.5 text-xs text-[#8B93A7]">
            New entries stop automatically if today&apos;s loss reaches the cap.
          </p>
          <div className="mt-2">
            <SemiGauge usedBps={overview.daily_loss_used_bps} />
          </div>
          <div className="mt-2 grid grid-cols-2 gap-2 text-xs">
            <div className="rounded border border-[#1C2029] bg-[#14171E] p-2">
              <div className="text-[10px] text-[#8B93A7]">Used Today</div>
              <div className="font-mono font-semibold tabular-nums text-[#F3F5F8]">
                {formatPaiseInr(overview.daily_loss_used_paise)}
              </div>
            </div>
            <div className="rounded border border-[#1C2029] bg-[#14171E] p-2">
              <div className="text-[10px] text-[#8B93A7]">Headroom Left</div>
              <div className="font-mono font-semibold tabular-nums text-emerald-400">
                {formatPaiseInr(overview.daily_loss_headroom_paise)}
              </div>
            </div>
          </div>
        </div>

        <div className="rounded-xl border border-[#232730] bg-[#0E1014] p-4">
          <h2 className="text-sm font-semibold text-[#F3F5F8]">
            Monthly Drawdown Brake
          </h2>
          <p className="mt-0.5 text-xs text-[#8B93A7]">
            Hard stop protecting capital from multi-day losing streaks.
          </p>
          <div className="mt-5 space-y-2">
            <div className="flex items-center justify-between text-xs">
              <span className="text-[#8B93A7]">Configured brake</span>
              <span className="font-mono font-semibold tabular-nums text-[#F3F5F8]">
                {formatBpsPct(overview.monthly_drawdown_brake_bps)} (
                {formatPaiseInr(overview.monthly_drawdown_cap_paise)})
              </span>
            </div>
            <div className="h-3 w-full overflow-hidden rounded-full bg-[#1C2029]">
              <div
                className="h-full rounded-full bg-emerald-500"
                style={{
                  width: `${Math.min(
                    100,
                    Math.max(4, Math.round(overview.daily_loss_used_bps / 100)),
                  )}%`,
                }}
              />
            </div>
            <div className="flex justify-between text-[10px] text-[#8B93A7]">
              <span>0%</span>
              <span>50% Warn</span>
              <span>100% Auto-Halt</span>
            </div>
          </div>
          <div className="mt-5 rounded-lg border border-[#1C2029] bg-[#14171E] p-3 text-xs text-[#A0A8B8]">
            Active symbols:{" "}
            <span className="font-mono font-semibold tabular-nums text-[#F3F5F8]">
              {overview.active_symbols_count} / {overview.max_active_symbols_cap}
            </span>{" "}
            ({overview.active_symbols_preview.join(", ") || "All flat"})
          </div>
        </div>

        <div className="rounded-xl border border-[#232730] bg-[#0E1014] p-4">
          <div className="flex items-center gap-2">
            <CalendarDays className="h-4 w-4 text-sky-400" />
            <h2 className="text-sm font-semibold text-[#F3F5F8]">
              Expiries &amp; Intraday Cutoffs
            </h2>
          </div>
          <ul className="mt-3 space-y-2.5 text-xs">
            {upcomingHolidays.map((h) => (
              <li
                key={`${h.date}-${h.title}`}
                className="flex items-start justify-between gap-2 rounded-lg border border-[#1C2029] bg-[#14171E] px-3 py-2"
              >
                <div>
                  <div className="font-medium text-[#F3F5F8]">{h.date}</div>
                  <div className="text-[11px] text-[#8B93A7]">{h.title}</div>
                </div>
                <Badge variant="secondary" className="shrink-0 text-[10px]">
                  {h.exchange}
                </Badge>
              </li>
            ))}
          </ul>
        </div>
      </div>

      <div className="rounded-xl border border-[#232730] bg-[#0E1014] p-4">
        <div className="flex items-center gap-2">
          <ShieldCheck className="h-4 w-4 text-emerald-400" />
          <h2 className="text-sm font-semibold text-[#F3F5F8]">
            Execution Protection &amp; Bad-Fill Safety Guards ({overview.execution_guards.length})
          </h2>
        </div>
        <div className="mt-3 grid gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
          {overview.execution_guards.map((g) => (
            <GuardTile key={g.key} guard={g} />
          ))}
        </div>
      </div>
    </section>
  );
}
