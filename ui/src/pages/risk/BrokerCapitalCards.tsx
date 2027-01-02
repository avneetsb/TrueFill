import { ShieldAlert, ShieldCheck, Wallet } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import {
  formatBpsPct,
  formatPaiseInr,
  type MarginSnapshotDto,
  type RiskRulesOverviewDto,
} from "@/lib/api";

export interface BrokerCapitalCardsProps {
  overview: RiskRulesOverviewDto;
  selectedBrokerSlug: string;
  onSelectBroker: (slug: string) => void;
}

function CashDonutRing({ cashRatioBps }: { cashRatioBps: number }) {
  const clamped = Math.max(0, Math.min(10000, cashRatioBps));
  const radius = 24;
  const circumference = 2 * Math.PI * radius;
  const cashArc = (clamped / 10000) * circumference;
  const strokeColor =
    clamped >= 5200 ? "#10B981" : clamped >= 5000 ? "#F59E0B" : "#EF4444";

  return (
    <svg
      width="64"
      height="64"
      viewBox="0 0 64 64"
      className="shrink-0"
      aria-label={`Cash share ${formatBpsPct(clamped)}`}
    >
      <circle
        cx="32"
        cy="32"
        r={radius}
        fill="none"
        stroke="#232730"
        strokeWidth="7"
      />
      <circle
        cx="32"
        cy="32"
        r={radius}
        fill="none"
        stroke={strokeColor}
        strokeWidth="7"
        strokeDasharray={`${cashArc} ${circumference}`}
        strokeLinecap="round"
        transform="rotate(-90 32 32)"
      />
      <text
        x="32"
        y="35"
        textAnchor="middle"
        className="fill-[#F3F5F8] font-mono text-[10px] font-semibold"
      >
        {Math.round(clamped / 100)}%
      </text>
    </svg>
  );
}

function ratioBadge(cashRatioBps: number) {
  if (cashRatioBps >= 5200) {
    return (
      <Badge variant="success" className="gap-1 text-[10px]">
        <ShieldCheck className="h-3 w-3" />
        50:50 Safe
      </Badge>
    );
  }
  if (cashRatioBps >= 5000) {
    return (
      <Badge variant="warning" className="gap-1 text-[10px]">
        <ShieldAlert className="h-3 w-3" />
        50:50 Tight
      </Badge>
    );
  }
  return (
    <Badge variant="destructive" className="gap-1 text-[10px]">
      <ShieldAlert className="h-3 w-3" />
      50:50 Shortfall
    </Badge>
  );
}

function brokerCardClass(isSelected: boolean): string {
  return [
    "flex flex-col gap-3 rounded-xl border p-4 text-left transition-colors",
    isSelected
      ? "border-emerald-500/60 bg-[#14171E]"
      : "border-[#232730] bg-[#0E1014] hover:border-[#323846] hover:bg-[#14171E]/70",
  ].join(" ");
}

function BrokerCard({
  broker,
  isSelected,
  onSelect,
}: {
  broker: MarginSnapshotDto;
  isSelected: boolean;
  onSelect: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onSelect}
      className={brokerCardClass(isSelected)}
      data-testid={`broker-card-${broker.broker_slug}`}
    >
      <div className="flex w-full items-start justify-between gap-2">
        <div>
          <div className="flex items-center gap-2">
            <span className="text-sm font-semibold text-[#F3F5F8]">
              {broker.display_name}
            </span>
          </div>
          <p className="mt-0.5 text-[11px] text-[#8B93A7]">
            {broker.segment_label} · {broker.active_symbols.length} active symbol
            {broker.active_symbols.length === 1 ? "" : "s"}
          </p>
        </div>
        {ratioBadge(broker.cash_ratio_bps)}
      </div>

      <div className="flex items-center gap-4">
        <CashDonutRing cashRatioBps={broker.cash_ratio_bps} />
        <div className="grid flex-1 grid-cols-2 gap-x-3 gap-y-1.5 text-xs">
          <div>
            <div className="text-[10px] uppercase tracking-wide text-[#8B93A7]">
              Free Margin
            </div>
            <div className="font-mono font-semibold tabular-nums text-[#F3F5F8]">
              {formatPaiseInr(broker.free_margin_paise)}
            </div>
          </div>
          <div>
            <div className="text-[10px] uppercase tracking-wide text-[#8B93A7]">
              Used Margin
            </div>
            <div className="font-mono font-semibold tabular-nums text-[#D1D5DB]">
              {formatPaiseInr(broker.effective_used_paise)}
            </div>
          </div>
          <div>
            <div className="text-[10px] uppercase tracking-wide text-[#8B93A7]">
              Cash Share
            </div>
            <div className="font-mono tabular-nums text-emerald-400">
              {formatPaiseInr(broker.cash_available_paise)}
            </div>
          </div>
          <div>
            <div className="text-[10px] uppercase tracking-wide text-[#8B93A7]">
              Pledged Collateral
            </div>
            <div className="font-mono tabular-nums text-[#A0A8B8]">
              {formatPaiseInr(broker.effective_collateral_paise)}
            </div>
          </div>
        </div>
      </div>

      <div className="flex w-full items-center justify-between border-t border-[#1C2029] pt-2 text-[11px] text-[#8B93A7]">
        <span className="font-mono tabular-nums">
          Peak: {formatBpsPct(broker.utilization_bps)} /{" "}
          {formatBpsPct(broker.peak_margin_cap_bps)}
        </span>
        <span>
          {broker.capital_stale ? (
            <span className="text-amber-400">Stale {broker.fetched_age_secs}s</span>
          ) : (
            <span className="text-emerald-400">Fresh {broker.fetched_age_secs}s</span>
          )}
        </span>
      </div>

      {broker.cash_shortfall_paise > 0 && (
        <div className="w-full rounded-md border border-rose-500/40 bg-rose-950/30 px-2.5 py-1.5 text-[11px] text-rose-200">
          Cash shortfall:{" "}
          <span className="font-mono font-semibold tabular-nums">
            {formatPaiseInr(broker.cash_shortfall_paise)}
          </span>{" "}
          (est. daily interest {formatPaiseInr(broker.daily_interest_paise)})
        </div>
      )}
    </button>
  );
}

/**
 * Top 4 KPI summary tiles + 3 segment-locked broker capital cards with SVG cash donuts.
 */
export function BrokerCapitalCards({
  overview,
  selectedBrokerSlug,
  onSelectBroker,
}: BrokerCapitalCardsProps) {
  return (
    <section className="space-y-4" aria-label="Capital and broker margins">
      <div className="grid gap-3 sm:grid-cols-2 xl:grid-cols-4">
        <div className="min-w-0 overflow-hidden rounded-xl border border-[#232730] bg-[#0E1014] p-4">
          <div className="flex items-center justify-between gap-2 text-xs text-[#8B93A7]">
            <span className="truncate">Combined Free Margin</span>
            <Wallet className="h-3.5 w-3.5 shrink-0 text-emerald-400" />
          </div>
          <div className="mt-2 truncate font-mono text-xl font-bold tabular-nums text-[#F3F5F8] 2xl:text-2xl">
            {formatPaiseInr(overview.combined_free_margin_paise)}
          </div>
          <div className="mt-1 truncate text-[11px] text-[#8B93A7]">
            Total capital:{" "}
            <span className="font-mono tabular-nums text-[#D1D5DB]">
              {formatPaiseInr(overview.total_capital_paise)}
            </span>
          </div>
        </div>

        <div className="min-w-0 overflow-hidden rounded-xl border border-[#232730] bg-[#0E1014] p-4">
          <div className="flex items-center justify-between gap-2 text-xs text-[#8B93A7]">
            <span className="truncate">Cash : Collateral Ratio</span>
            {ratioBadge(overview.combined_cash_ratio_bps)}
          </div>
          <div className="mt-2 truncate font-mono text-xl font-bold tabular-nums text-[#F3F5F8] 2xl:text-2xl">
            {formatBpsPct(overview.combined_cash_ratio_bps)} :{" "}
            {formatBpsPct(overview.combined_collateral_ratio_bps)}
          </div>
          <div className="mt-1 text-[11px] text-[#8B93A7]">
            Exchange rule requires at least 50.00% cash
          </div>
        </div>

        <div className="min-w-0 overflow-hidden rounded-xl border border-[#232730] bg-[#0E1014] p-4">
          <div className="truncate text-xs text-[#8B93A7]">Daily Loss Used</div>
          <div className="mt-2 truncate font-mono text-xl font-bold tabular-nums text-[#F3F5F8] 2xl:text-2xl">
            {formatPaiseInr(overview.daily_loss_used_paise)}
          </div>
          <div className="mt-1 text-[11px] text-[#8B93A7]">
            Cap{" "}
            <span className="font-mono tabular-nums text-[#D1D5DB]">
              {formatPaiseInr(overview.daily_loss_cap_paise)}
            </span>{" "}
            · {formatBpsPct(overview.daily_loss_used_bps)} used
          </div>
        </div>

        <div className="rounded-xl border border-[#232730] bg-[#0E1014] p-4">
          <div className="text-xs text-[#8B93A7]">Monthly Drawdown Brake</div>
          <div className="mt-2 font-mono text-2xl font-bold tabular-nums text-[#F3F5F8]">
            {formatBpsPct(overview.monthly_drawdown_brake_bps)}
          </div>
          <div className="mt-1 text-[11px] text-[#8B93A7]">
            Auto-halt threshold:{" "}
            <span className="font-mono tabular-nums text-[#D1D5DB]">
              {formatPaiseInr(overview.monthly_drawdown_cap_paise)}
            </span>
          </div>
        </div>
      </div>

      <div className="grid gap-3 lg:grid-cols-3">
        {overview.brokers.map((broker) => (
          <BrokerCard
            key={broker.broker_slug}
            broker={broker}
            isSelected={selectedBrokerSlug === broker.broker_slug}
            onSelect={() =>
              onSelectBroker(
                selectedBrokerSlug === broker.broker_slug
                  ? "combined"
                  : broker.broker_slug,
              )
            }
          />
        ))}
      </div>
    </section>
  );
}
