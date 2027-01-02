import {
  AlertTriangle,
  Ban,
  CheckCircle2,
  Clock,
  RefreshCw,
  ShieldAlert,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  formatBpsPct,
  type BanWatchEntryDto,
  type RiskWarningsDto,
  type SebiChecklistItemDto,
} from "@/lib/api";

export interface SebiChecklistAndWarningsProps {
  checklist: SebiChecklistItemDto[];
  passedCount: number;
  totalCount: number;
  banWatch: BanWatchEntryDto[];
  warnings: RiskWarningsDto;
  syncingRules?: boolean;
  onRefreshRules?: () => void;
}

function statusBadge(status: string) {
  if (status === "PASS") {
    return (
      <Badge variant="success" className="gap-1 text-[10px]">
        <CheckCircle2 className="h-3 w-3" /> PASS
      </Badge>
    );
  }
  if (status === "WARN") {
    return (
      <Badge variant="warning" className="gap-1 text-[10px]">
        <AlertTriangle className="h-3 w-3" /> WARN
      </Badge>
    );
  }
  return (
    <Badge variant="destructive" className="gap-1 text-[10px]">
      <ShieldAlert className="h-3 w-3" /> BLOCK
    </Badge>
  );
}

/**
 * Complete 11-item Pre-Trade Safety Checklist paired with live regulatory & session warnings
 * (50:50 cash shortage, MWPL F&O ban watch bars, volatility spike, loss cooldown, stale rules sync).
 */
export function SebiChecklistAndWarnings({
  checklist,
  passedCount,
  totalCount,
  banWatch,
  warnings,
  syncingRules = false,
  onRefreshRules,
}: SebiChecklistAndWarningsProps) {
  return (
    <section className="grid gap-4 xl:grid-cols-3" aria-label="Safety checklist and warnings">
      <div className="rounded-xl border border-[#232730] bg-[#0E1014] p-4 xl:col-span-2">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="text-sm font-semibold text-[#F3F5F8]">
              11-Item Pre-Trade Safety Checklist
            </h2>
            <p className="mt-0.5 text-xs text-[#8B93A7]">
              Every automatic entry must satisfy all mandatory exchange and capital protections.
            </p>
          </div>
          <Badge
            variant={passedCount === totalCount ? "success" : "warning"}
            className="font-mono text-xs tabular-nums"
          >
            {passedCount} / {totalCount} Passed
          </Badge>
        </div>

        <div className="mt-3 overflow-x-auto">
          <table className="w-full min-w-[560px] text-left text-xs">
            <thead>
              <tr className="border-b border-[#232730] text-[10px] uppercase tracking-wide text-[#8B93A7]">
                <th className="py-2 pr-2">#</th>
                <th className="py-2 pr-3">Rule</th>
                <th className="py-2 pr-3">Current</th>
                <th className="py-2 pr-3">Limit</th>
                <th className="py-2 pr-3">Status</th>
                <th className="py-2">What this protects</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-[#1C2029]">
              {checklist.map((item) => (
                <tr key={item.index} className="hover:bg-[#14171E]/60">
                  <td className="py-2 pr-2 font-mono text-[11px] tabular-nums text-[#8B93A7]">
                    {item.index}
                  </td>
                  <td className="py-2 pr-3 font-medium text-[#F3F5F8]">
                    {item.rule_name}
                  </td>
                  <td className="py-2 pr-3 font-mono text-[11px] tabular-nums text-[#D1D5DB]">
                    {item.current_value}
                  </td>
                  <td className="py-2 pr-3 font-mono text-[11px] tabular-nums text-[#8B93A7]">
                    {item.limit_label}
                  </td>
                  <td className="py-2 pr-3">{statusBadge(item.status)}</td>
                  <td className="py-2 text-[11px] text-[#8B93A7]">
                    {item.what_this_means}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </div>

      <div className="flex flex-col gap-3">
        {warnings.cash_5050_breach_brokers.length > 0 && (
          <div className="rounded-xl border border-rose-500/40 bg-rose-950/30 p-3.5 text-xs text-rose-100">
            <div className="flex items-center gap-2 font-semibold text-rose-200">
              <ShieldAlert className="h-4 w-4" />
              Cash Ratio Below 50%
            </div>
            <p className="mt-1 text-[11px] text-rose-200/90">
              Add liquid cash or trim collateral-heavy positions on:{" "}
              <strong>{warnings.cash_5050_breach_brokers.join(", ")}</strong>.
            </p>
          </div>
        )}

        {warnings.vol_spike_alert && (
          <div className="rounded-xl border border-amber-500/40 bg-amber-950/30 p-3.5 text-xs text-amber-100">
            <div className="flex items-center gap-2 font-semibold text-amber-200">
              <AlertTriangle className="h-4 w-4" />
              Sudden Volatility Spike
            </div>
            <p className="mt-1 text-[11px] text-amber-200/90">
              {warnings.vol_spike_message ??
                "New position sizes are temporarily stepped down until volatility cools."}
            </p>
          </div>
        )}

        {warnings.cooldown_remaining_secs > 0 && (
          <div className="rounded-xl border border-amber-500/40 bg-amber-950/30 p-3.5 text-xs text-amber-100">
            <div className="flex items-center gap-2 font-semibold text-amber-200">
              <Clock className="h-4 w-4" />
              Loss Cooldown Active
            </div>
            <p className="mt-1 text-[11px] text-amber-200/90">
              Loosening risk limits is paused for{" "}
              <span className="font-mono font-semibold tabular-nums">
                {Math.ceil(warnings.cooldown_remaining_secs / 60)} min
              </span>
              . Tightening limits still works instantly.
            </p>
          </div>
        )}

        <div className="rounded-xl border border-[#232730] bg-[#0E1014] p-4">
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <Ban className="h-4 w-4 text-rose-400" />
              <h3 className="text-xs font-semibold text-[#F3F5F8]">
                Exchange F&amp;O Ban Watch
              </h3>
            </div>
            <span className="text-[10px] text-[#8B93A7]">95% ban threshold</span>
          </div>
          {banWatch.length === 0 ? (
            <p className="mt-3 text-xs text-[#8B93A7]">
              No stocks near the exchange F&amp;O ban limit today.
            </p>
          ) : (
            <ul className="mt-3 space-y-2.5">
              {banWatch.map((entry) => {
                const widthPct = Math.min(100, Math.round(entry.mwpl_bps / 100));
                const barColor =
                  entry.status === "IN_BAN"
                    ? "bg-rose-500"
                    : entry.status === "NEAR_BAN"
                      ? "bg-amber-500"
                      : "bg-sky-500";
                return (
                  <li key={`${entry.symbol}-${entry.flag}`} className="space-y-1">
                    <div className="flex items-center justify-between text-xs">
                      <span className="font-mono font-semibold text-[#F3F5F8]">
                        {entry.symbol}
                      </span>
                      <div className="flex items-center gap-2">
                        <span className="font-mono text-[11px] tabular-nums text-[#A0A8B8]">
                          {formatBpsPct(entry.mwpl_bps)}
                        </span>
                        <Badge
                          variant={
                            entry.status === "IN_BAN"
                              ? "destructive"
                              : entry.status === "NEAR_BAN"
                                ? "warning"
                                : "secondary"
                          }
                          className="text-[10px]"
                        >
                          {entry.status === "IN_BAN"
                            ? "Close-Only"
                            : entry.status === "NEAR_BAN"
                              ? "Near Ban"
                              : "Watch"}
                        </Badge>
                      </div>
                    </div>
                    <div className="h-1.5 w-full overflow-hidden rounded-full bg-[#1C2029]">
                      <div
                        className={`h-full rounded-full ${barColor}`}
                        style={{ width: `${widthPct}%` }}
                      />
                    </div>
                  </li>
                );
              })}
            </ul>
          )}
        </div>

        <div
          className={`rounded-xl border p-3.5 text-xs ${
            warnings.rules_sync_stale
              ? "border-amber-500/40 bg-amber-950/30 text-amber-100"
              : "border-[#232730] bg-[#0E1014] text-[#D1D5DB]"
          }`}
        >
          <div className="flex items-center justify-between gap-2">
            <div>
              <div className="font-semibold text-[#F3F5F8]">
                {warnings.rules_sync_stale
                  ? "Exchange Rules Notice Sync Overdue"
                  : "Exchange Rules Up to Date"}
              </div>
              <div className="mt-0.5 text-[11px] text-[#8B93A7]">
                Last checked{" "}
                <span className="font-mono tabular-nums">
                  {warnings.rules_sync_age_hours}h
                </span>{" "}
                ago
              </div>
            </div>
            {onRefreshRules && (
              <Button
                size="sm"
                variant="outline"
                onClick={onRefreshRules}
                disabled={syncingRules}
                className="h-8 gap-1.5 text-xs"
              >
                <RefreshCw
                  className={`h-3 w-3 ${syncingRules ? "animate-spin" : ""}`}
                />
                {syncingRules ? "Syncing..." : "Refresh Rules Now"}
              </Button>
            )}
          </div>
        </div>
      </div>
    </section>
  );
}
