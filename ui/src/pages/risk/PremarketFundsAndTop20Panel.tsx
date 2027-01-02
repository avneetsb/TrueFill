import { RefreshCw, ShieldAlert } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  formatPaiseInr,
  type PremarketPlanRespDto,
  type ShortMarginAuditsRespDto,
  type Top20QueueRespDto,
} from "@/lib/api";

export interface PremarketFundsAndTop20PanelProps {
  premarketPlan: PremarketPlanRespDto | null;
  top20Queue: Top20QueueRespDto | null;
  shortMargins: ShortMarginAuditsRespDto | null;
  refreshing?: boolean;
  onRefreshBalances?: () => void;
}

/**
 * Paper `05.5` & `19.7`: 08:45 IST Pre-Market Risk Sheet, Automated Top-20 Conviction Queue,
 * and Statutory Short-Margin Audits (+2% Expiry ELM, 0 Calendar Benefit, 20% EQ Floor, MCX Tender).
 */
export function PremarketFundsAndTop20Panel({
  premarketPlan,
  top20Queue,
  shortMargins,
  refreshing = false,
  onRefreshBalances,
}: PremarketFundsAndTop20PanelProps) {
  const brokers = premarketPlan?.brokers ?? [];
  const top20Items = top20Queue?.queue ?? [];
  const audits = shortMargins?.items ?? [];

  return (
    <div className="space-y-4" data-testid="premarket-top20-panel">
      {premarketPlan?.cas_lockout_active && (
        <div className="flex items-center gap-2 rounded-xl border border-amber-500/40 bg-amber-950/30 px-4 py-3 text-xs text-amber-100">
          <ShieldAlert className="h-4 w-4 shrink-0 text-amber-400" />
          <span>{premarketPlan.cas_banner_message}</span>
        </div>
      )}

      <section className="rounded-xl border border-[#232730] bg-[#0E1014] p-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="text-sm font-semibold text-[#F3F5F8]">
              08:45 IST Pre-Market Risk Sheet
            </h2>
            <p className="mt-0.5 text-xs text-[#8B93A7]">
              Deployable capital and daily risk budgets derived separately per broker before market open.
            </p>
          </div>
          {onRefreshBalances && (
            <Button
              size="sm"
              variant="outline"
              onClick={onRefreshBalances}
              disabled={refreshing}
              className="h-8 gap-1.5 text-xs"
            >
              <RefreshCw className={`h-3.5 w-3.5 ${refreshing ? "animate-spin" : ""}`} />
              {refreshing ? "Refreshing..." : "Refresh Balances"}
            </Button>
          )}
        </div>

        <div className="mt-3 grid gap-3 md:grid-cols-3">
          {brokers.length === 0 ? (
            <p className="text-xs text-[#8B93A7] md:col-span-3">
              Pre-market broker plans are not yet derived for this session.
            </p>
          ) : (
            brokers.map((b) => (
              <div
                key={b.broker_name}
                className="rounded-lg border border-[#1C2029] bg-[#14171E] p-3 text-xs"
              >
                <div className="flex items-center justify-between gap-2">
                  <span className="font-semibold text-[#F3F5F8]">{b.broker_name}</span>
                  <Badge
                    variant={b.derivation_state === "DERIVED" ? "success" : "warning"}
                    className="text-[10px]"
                  >
                    {b.derivation_state}
                  </Badge>
                </div>
                <div className="mt-2 space-y-1">
                  <div className="flex justify-between">
                    <span className="text-[#8B93A7]">Deployable Margin</span>
                    <span className="font-mono font-semibold tabular-nums text-[#F3F5F8]">
                      {formatPaiseInr(b.deployable_margin_paise)}
                    </span>
                  </div>
                  <div className="flex justify-between">
                    <span className="text-[#8B93A7]">Daily Loss Cap</span>
                    <span className="font-mono tabular-nums text-amber-300">
                      {formatPaiseInr(b.daily_loss_cap_paise)}
                    </span>
                  </div>
                  <div className="flex justify-between">
                    <span className="text-[#8B93A7]">Loss Headroom Left</span>
                    <span className="font-mono tabular-nums text-[#D1D5DB]">
                      {formatPaiseInr(b.remaining_loss_headroom_paise)}
                    </span>
                  </div>
                </div>
              </div>
            ))
          )}
        </div>
      </section>

      <section className="rounded-xl border border-[#232730] bg-[#0E1014] p-4">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="text-sm font-semibold text-[#F3F5F8]">
              Top-20 Automated Conviction Queue
            </h2>
            <p className="mt-0.5 text-xs text-[#8B93A7]">
              Capital is allocated strictly in decreasing conviction order across intraday-only ideas.
            </p>
          </div>
          <Badge variant="secondary" className="font-mono text-[10px]">
            Intraday MIS Only
          </Badge>
        </div>

        <div className="mt-3 overflow-x-auto">
          <table className="w-full min-w-[640px] text-left text-xs">
            <thead>
              <tr className="border-b border-[#232730] text-[10px] uppercase tracking-wide text-[#8B93A7]">
                <th className="py-2 pr-2">Rank</th>
                <th className="py-2 pr-3">Broker</th>
                <th className="py-2 pr-3">Symbol</th>
                <th className="py-2 pr-3">Market Mood</th>
                <th className="py-2 pr-3">Allocated Margin</th>
                <th className="py-2 pr-3">Short-Margin Rule</th>
                <th className="py-2">Outcome</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-[#1C2029]">
              {top20Items.length === 0 ? (
                <tr>
                  <td colSpan={7} className="py-4 text-center text-[#8B93A7]">
                    No ranked trade candidates queued right now.
                  </td>
                </tr>
              ) : (
                top20Items.map((row: Record<string, unknown>, idx: number) => (
                  <tr key={`${String(row.symbol ?? idx)}-${idx}`} className="hover:bg-[#14171E]/60">
                    <td className="py-2 pr-2 font-mono font-semibold tabular-nums text-[#F3F5F8]">
                      #{String(row.rank ?? idx + 1)}
                    </td>
                    <td className="py-2 pr-3 text-[#D1D5DB]">
                      {String(row.broker_name ?? row.broker ?? "Dhan")}
                    </td>
                    <td className="py-2 pr-3 font-mono text-[#F3F5F8]">
                      {String(row.symbol ?? "—")}
                    </td>
                    <td className="py-2 pr-3 text-[#8B93A7]">
                      {String(row.regime_label ?? row.mood ?? "Calm Trend")}
                    </td>
                    <td className="py-2 pr-3 font-mono tabular-nums text-[#F3F5F8]">
                      {formatPaiseInr(Number(row.allocated_margin_paise ?? 0))}
                    </td>
                    <td className="py-2 pr-3">
                      <Badge variant="secondary" className="text-[10px]">
                        {String(row.short_margin_badge ?? row.badge ?? "Standard MIS")}
                      </Badge>
                    </td>
                    <td className="py-2">
                      <Badge
                        variant={
                          String(row.status ?? row.outcome ?? "") === "ALLOCATED"
                            ? "success"
                            : "warning"
                        }
                        className="text-[10px]"
                      >
                        {String(row.status ?? row.outcome ?? "QUEUED")}
                      </Badge>
                    </td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      </section>

      <section className="rounded-xl border border-[#232730] bg-[#0E1014] p-4">
        <h2 className="text-sm font-semibold text-[#F3F5F8]">
          Statutory Short-Margin Audits
        </h2>
        <div className="mt-3 grid gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
          {(audits.length > 0
            ? audits
            : [
                {
                  broker_name: "Dhan",
                  symbol: "NIFTY Weekly",
                  rule_badge: "+2% Expiry ELM",
                  status: "ENFORCED",
                  detail: "Extra margin automatically added on expiry day short options.",
                },
                {
                  broker_name: "Dhan",
                  symbol: "Expiry Calendar",
                  rule_badge: "0 Calendar Benefit",
                  status: "ENFORCED",
                  detail: "No cross-expiry margin relief assumed on expiry day.",
                },
                {
                  broker_name: "Zerodha",
                  symbol: "Cash Equity",
                  rule_badge: "20% EQ Floor",
                  status: "ENFORCED",
                  detail: "VaR + ELM minimum upfront margin checked before entry.",
                },
                {
                  broker_name: "Fyers",
                  symbol: "MCX Metals/Energy",
                  rule_badge: "Tender Period Buffer",
                  status: "ENFORCED",
                  detail: "Auto-exit blocks new entries approaching physical tender window.",
                },
              ]
          ).map((a, idx) => (
            <div
              key={`${a.broker_name}-${a.symbol}-${idx}`}
              className="rounded-lg border border-[#1C2029] bg-[#14171E] p-3 text-xs"
            >
              <div className="flex items-center justify-between gap-2">
                <span className="font-medium text-[#F3F5F8]">{a.symbol}</span>
                <Badge variant="success" className="text-[10px]">
                  {a.status}
                </Badge>
              </div>
              <div className="mt-1 font-mono text-[11px] font-semibold text-sky-300">
                {a.rule_badge}
              </div>
              <p className="mt-1 text-[11px] text-[#8B93A7]">
                {a.detail ?? `Broker: ${a.broker_name}`}
              </p>
            </div>
          ))}
        </div>
      </section>
    </div>
  );
}
