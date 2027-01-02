import { AlertTriangle, Calendar, CheckCircle2, Clock, ShieldAlert } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import {
  formatBpsPct,
  formatPaiseInr,
  type ChainDataCompletenessDto,
  type McxContractStatusDto,
  type OptionChainRuleMetaDto,
  type RuleHistoryEntryDto,
  type UpcomingHolidayDto,
} from "@/lib/api";

export function DataCompletenessStrip({
  completeness,
  onVerifySnapshot,
  onOpenBackfill,
}: {
  completeness: ChainDataCompletenessDto;
  onVerifySnapshot: () => void;
  onOpenBackfill: () => void;
}) {
  return (
    <div
      data-testid="data-completeness-strip"
      className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-slate-800 bg-slate-950/70 px-3 py-2 text-xs"
    >
      <div className="flex flex-wrap items-center gap-3 text-slate-300">
        <span className="font-medium text-slate-100">
          Data Completeness: {formatBpsPct(completeness.captured_pct_bps)}
        </span>
        <span className="text-emerald-400">Live Feed: {completeness.live_real_rows}</span>
        <span className="text-sky-400">Historical: {completeness.hist_real_rows}</span>
        <span className="text-amber-300">Synthetic Fill: {completeness.backfill_synth_rows}</span>
        {completeness.crossed_book_rows > 0 && (
          <span className="text-rose-400">Crossed: {completeness.crossed_book_rows}</span>
        )}
      </div>
      <div className="flex items-center gap-2">
        {completeness.open_gap_count > 0 && (
          <Button type="button" size="sm" variant="outline" className="h-7 text-[11px]" onClick={onOpenBackfill}>
            Fill {completeness.open_gap_count} Missing Gap{completeness.open_gap_count === 1 ? "" : "s"}
          </Button>
        )}
        <Button type="button" size="sm" variant="ghost" className="h-7 text-[11px]" onClick={onVerifySnapshot}>
          Verify Snapshot
        </Button>
      </div>
    </div>
  );
}

export function EdgeCaseWarningsView({
  completeness,
  holidays,
  stale,
}: {
  completeness: ChainDataCompletenessDto;
  holidays: UpcomingHolidayDto[];
  stale: boolean;
}) {
  return (
    <div className="grid gap-3 md:grid-cols-2" data-testid="edge-cases-view">
      <Card className="border-slate-800 bg-slate-950/70">
        <CardHeader className="p-4 pb-2">
          <CardTitle className="flex items-center gap-2 text-sm text-amber-300">
            <AlertTriangle className="h-4 w-4" />
            Active Feed & Liquidity Warnings
          </CardTitle>
        </CardHeader>
        <CardContent className="space-y-2 p-4 pt-1 text-xs text-slate-300">
          {stale && (
            <div className="rounded border border-amber-500/50 bg-amber-950/30 p-2 text-amber-200">
              Live updates paused for more than 3 seconds — displaying last verified quotes.
            </div>
          )}
          <div className="rounded border border-slate-800 bg-slate-900/50 p-2">
            Crossed quote rows: <strong>{completeness.crossed_book_rows}</strong> · Wide / illiquid legs:{" "}
            <strong>{completeness.illiquid_legs}</strong>
          </div>
          <div className="rounded border border-slate-800 bg-slate-900/50 p-2">
            Synthetic backfill rows clearly isolated from live fills:{" "}
            <strong>{completeness.backfill_synth_rows}</strong>
          </div>
        </CardContent>
      </Card>
      <Card className="border-slate-800 bg-slate-950/70">
        <CardHeader className="p-4 pb-2">
          <CardTitle className="flex items-center gap-2 text-sm text-slate-100">
            <Calendar className="h-4 w-4 text-indigo-400" />
            Upcoming Exchange Holidays
          </CardTitle>
        </CardHeader>
        <CardContent className="space-y-1.5 p-4 pt-1 text-xs">
          {holidays.map((h) => (
            <div
              key={`${h.exchange}-${h.date}`}
              className="flex items-center justify-between rounded border border-slate-800 bg-slate-900/50 px-2.5 py-1.5"
            >
              <span className="font-mono text-slate-200">{h.date}</span>
              <span className="text-slate-400">{h.label}</span>
              <Badge variant="outline" className="text-[10px]">
                {h.session_type}
              </Badge>
            </div>
          ))}
        </CardContent>
      </Card>
    </div>
  );
}

export function ExpiryDayElmView({ ruleMeta }: { ruleMeta: OptionChainRuleMetaDto }) {
  return (
    <Card className="border-amber-500/40 bg-slate-950/80" data-testid="expiry-elm-view">
      <CardHeader className="p-4 pb-2">
        <CardTitle className="flex items-center gap-2 text-sm text-amber-200">
          <ShieldAlert className="h-4 w-4" />
          Expiry-Day Extra Margin & Calendar Rules
        </CardTitle>
        <CardDescription className="text-xs text-slate-400">
          Conservative intraday margin enforced: {ruleMeta.margin_source_label}
        </CardDescription>
      </CardHeader>
      <CardContent className="grid gap-3 p-4 pt-1 md:grid-cols-4">
        <div className="rounded border border-slate-800 bg-slate-900/50 p-3">
          <div className="text-[10px] uppercase tracking-wider text-slate-400">Base Margin</div>
          <div className="mt-1 font-mono text-base font-semibold tabular-nums">
            {formatPaiseInr(ruleMeta.base_span_margin_paise)}
          </div>
        </div>
        <div className="rounded border border-amber-500/30 bg-amber-950/20 p-3">
          <div className="text-[10px] uppercase tracking-wider text-amber-300">Expiry +2% Extra Margin</div>
          <div className="mt-1 font-mono text-base font-semibold tabular-nums text-amber-200">
            {formatPaiseInr(ruleMeta.expiry_elm_addon_paise)}
          </div>
        </div>
        <div className="rounded border border-slate-800 bg-slate-900/50 p-3">
          <div className="text-[10px] uppercase tracking-wider text-slate-400">Calendar-Spread Benefit</div>
          <div className="mt-1 font-mono text-base font-semibold tabular-nums text-slate-200">
            {formatPaiseInr(ruleMeta.calendar_spread_benefit_paise)} (Zero)
          </div>
        </div>
        <div className="rounded border border-emerald-500/30 bg-emerald-950/20 p-3">
          <div className="text-[10px] uppercase tracking-wider text-emerald-300">Enforced Total</div>
          <div className="mt-1 font-mono text-base font-semibold tabular-nums text-emerald-200">
            {formatPaiseInr(ruleMeta.enforced_margin_paise)}
          </div>
        </div>
      </CardContent>
    </Card>
  );
}

export function McxContractsView({
  contracts,
  mcxCloseIst,
}: {
  contracts: McxContractStatusDto[];
  mcxCloseIst?: string | null;
}) {
  return (
    <div className="space-y-3" data-testid="mcx-contracts-view">
      <div className="flex flex-wrap items-center justify-between gap-2 rounded border border-slate-800 bg-slate-950/70 px-3 py-2 text-xs text-slate-300">
        <span className="flex items-center gap-1.5 font-medium text-slate-100">
          <Clock className="h-3.5 w-3.5 text-indigo-400" />
          Commodity Evening Close: {mcxCloseIst ?? "23:30 IST (auto-adjusted for US DST)"}
        </span>
        <span className="text-slate-400">0.05% Options Tax on sell · ₹41.80 per lakh exchange fee</span>
      </div>
      <div className="grid gap-3 md:grid-cols-2 lg:grid-cols-3">
        {contracts.map((c) => (
          <Card
            key={c.symbol}
            className={
              c.status === "BLOCKED"
                ? "border-rose-500/40 bg-rose-950/15"
                : "border-slate-800 bg-slate-950/70"
            }
          >
            <CardHeader className="p-3 pb-1">
              <div className="flex items-center justify-between">
                <CardTitle className="text-sm">{c.symbol}</CardTitle>
                <Badge
                  variant="outline"
                  className={
                    c.status === "BLOCKED"
                      ? "border-rose-500/50 text-rose-300"
                      : "border-emerald-500/50 text-emerald-300"
                  }
                >
                  {c.status === "BLOCKED" ? "Blocked" : "Approved"}
                </Badge>
              </div>
              <CardDescription className="text-[11px]">
                {c.display_name} · Lot {c.lot_size} · {c.session_hours_ist}
              </CardDescription>
            </CardHeader>
            <CardContent className="space-y-1 p-3 pt-1 text-xs text-slate-300">
              <p>{c.reason}</p>
              {c.tender_ramp_label && (
                <p className="font-mono text-[10px] text-amber-300">{c.tender_ramp_label}</p>
              )}
            </CardContent>
          </Card>
        ))}
      </div>
    </div>
  );
}

export function HistoricalRuleOverlayView({
  history,
  activeAsOfDate,
  onSelectAsOfDate,
}: {
  history: RuleHistoryEntryDto[];
  activeAsOfDate: string;
  onSelectAsOfDate: (date: string) => void;
}) {
  return (
    <Card className="border-slate-800 bg-slate-950/70" data-testid="historical-rules-view">
      <CardHeader className="p-4 pb-2">
        <CardTitle className="flex items-center gap-2 text-sm">
          <CheckCircle2 className="h-4 w-4 text-sky-400" />
          Historical Market Rules Timeline (2021–2026)
        </CardTitle>
        <CardDescription className="text-xs">
          Inspect how lot sizes, expiry weekdays, and statutory fees changed over time.
        </CardDescription>
      </CardHeader>
      <CardContent className="space-y-2 p-4 pt-1">
        {history.map((h) => {
          const active = activeAsOfDate === h.effective_date;
          return (
            <button
              key={h.effective_date}
              type="button"
              onClick={() => onSelectAsOfDate(h.effective_date)}
              className={`flex w-full flex-wrap items-center justify-between gap-2 rounded border p-2.5 text-left text-xs ${
                active
                  ? "border-sky-500 bg-sky-950/30"
                  : "border-slate-800 bg-slate-900/40 hover:border-slate-600"
              }`}
            >
              <div>
                <span className="font-mono font-semibold text-slate-100">{h.effective_date}</span>
                <span className="ml-2 text-slate-300">
                  Lot {h.lot_size} · {h.expiry_weekday_label} expiry
                </span>
                <div className="text-[11px] text-slate-400">{h.note}</div>
              </div>
              <Badge variant="outline" className="text-[10px]">
                {h.fee_regime_label}
              </Badge>
            </button>
          );
        })}
      </CardContent>
    </Card>
  );
}
