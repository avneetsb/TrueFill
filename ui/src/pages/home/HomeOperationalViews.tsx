import {
  formatBpsPct,
  formatPaiseCompactInr,
  formatPaiseInr,
  type HeaderSnapshotDto,
  type HomeSystemStatusDto,
  type PortfolioPnlDto,
  type PremarketPlanRespDto,
  type Top20QueueRespDto,
} from "@/lib/api";

export function LoadingSkeleton() {
  return (
    <div data-testid="home-loading" aria-busy="true" aria-label="Loading Home" className="space-y-3">
      <div className="h-24 animate-pulse rounded-xl bg-[#12151C] motion-reduce:animate-none" />
      <div className="grid gap-3 md:grid-cols-3">
        {[0, 1, 2].map((i) => (
          <div key={i} className="h-48 animate-pulse rounded-xl bg-[#12151C] motion-reduce:animate-none" />
        ))}
      </div>
      <div className="h-56 animate-pulse rounded-xl bg-[#12151C] motion-reduce:animate-none" />
    </div>
  );
}

export interface ErrorStateProps {
  message: string;
  onRetry: () => void;
}

export function ErrorState({ message, onRetry }: ErrorStateProps) {
  return (
    <div role="alert" data-testid="home-error" className="rounded-xl border border-rose-500/40 bg-rose-950/20 p-6 text-sm text-rose-100">
      <p className="font-semibold">Home could not load.</p>
      <p className="mt-1 text-rose-200/80">{message}</p>
      <button type="button" onClick={onRetry} className="mt-3 min-h-[44px] rounded border border-rose-300 px-4 font-semibold">
        Try again
      </button>
    </div>
  );
}

export interface ModeBannerProps {
  header: HeaderSnapshotDto;
  onSwitch: () => void;
}

/** Paper (practice) banner or live banner with the mode-switch entry point. */
export function ModeBanner({ header, onSwitch }: ModeBannerProps) {
  const live = header.safety_state === "LIVE";
  return (
    <div
      data-testid="mode-banner"
      className={`flex flex-wrap items-center justify-between gap-2 rounded-xl border p-3 text-xs ${
        live ? "border-rose-500/50 bg-rose-950/20 text-rose-100" : "border-blue-500/40 bg-blue-950/20 text-blue-100"
      }`}
    >
      <span>
        {live
          ? "You are trading with real money. Every order follows your safety limits."
          : "Practice mode — simulated money only. Nothing here touches your real accounts."}
      </span>
      {header.safety_state !== "KILLED" && (
        <button type="button" onClick={onSwitch} className="min-h-[44px] rounded border border-current px-3 font-semibold">
          {live ? "Switch to practice" : "Switch to live…"}
        </button>
      )}
    </div>
  );
}

export interface HaltedPanelProps {
  header: HeaderSnapshotDto;
  status: HomeSystemStatusDto | null;
}

/** Emergency-halted view (`02.8`): what stopped, when, and what happened to positions. */
export function HaltedPanel({ header, status }: HaltedPanelProps) {
  return (
    <section data-testid="halted-panel" role="alert" className="space-y-2 rounded-xl border border-rose-500/60 bg-rose-950/30 p-4 text-rose-100">
      <h2 className="text-base font-bold">Trading is stopped</h2>
      <p className="text-xs">
        {header.killed_reason ?? "Emergency stop is active."}
        {header.kill_tripped_at_ist ? ` · since ${header.kill_tripped_at_ist}` : ""}
        {header.kill_latency_ms != null ? ` · took ${header.kill_latency_ms} ms` : ""}
      </p>
      {header.kill_scope_label && <p className="text-xs">Scope: {header.kill_scope_label}</p>}
      <ul className="space-y-1 text-xs">
        {(status?.flatten_receipts ?? []).map((r) => (
          <li key={r.broker_id}>
            {r.broker_label}: {r.summary} ({r.open_count} open, {r.pending_orders} pending)
          </li>
        ))}
      </ul>
      <p className="text-xs text-rose-200/80">Use “Resume trading…” in the top bar when you are ready.</p>
    </section>
  );
}

export interface ClosedPanelProps {
  header: HeaderSnapshotDto;
  status: HomeSystemStatusDto | null;
}

/** Market closed / holiday (`02.9`). */
export function MarketClosedPanel({ header, status }: ClosedPanelProps) {
  return (
    <section data-testid="market-closed-panel" className="space-y-2 rounded-xl border border-[#323846] bg-[#0E1014] p-4 text-[#F3F5F8]">
      <h2 className="text-base font-semibold">Markets are closed{header.holiday_label ? ` — ${header.holiday_label}` : ""}</h2>
      <p className="text-xs text-[#A0A8B8]">Next session: {status?.next_open_label ?? "—"}</p>
      <ol className="space-y-1 text-xs">
        {(status?.next_session_steps ?? []).map((s) => (
          <li key={`${s.time_ist}-${s.title}`} className="flex justify-between border-b border-[#232730] py-1">
            <span>{s.time_ist} · {s.title}</span>
            <span className="text-[#A0A8B8]">{s.status}</span>
          </li>
        ))}
      </ol>
    </section>
  );
}

export interface PremarketPanelProps {
  header: HeaderSnapshotDto;
  plan: PremarketPlanRespDto | null;
}

/** Pre-market & closing-auction window (`02.6`). */
export function PremarketPanel({ header, plan }: PremarketPanelProps) {
  return (
    <section data-testid="premarket-panel" className="space-y-2 rounded-xl border border-amber-500/40 bg-amber-950/10 p-4 text-[#F3F5F8]">
      <h2 className="text-sm font-semibold">{header.cas_lockout_active ? "Closing-auction pause" : "Morning safety plan"}</h2>
      <p className="text-xs text-amber-100">{header.cas_lockout_message}</p>
      {plan && (
        <div className="grid gap-2 md:grid-cols-3">
          {(plan.brokers ?? []).map((b) => (
            <div key={b.broker_name} className="rounded-lg border border-[#232730] p-2 text-xs">
              <p className="font-semibold">{b.broker_name}</p>
              <p className="font-mono">Can deploy {formatPaiseCompactInr(b.deployable_margin_paise)}</p>
              <p className="font-mono">Loss room left {formatPaiseCompactInr(b.remaining_loss_headroom_paise)}</p>
              <p className="text-[#A0A8B8]">Cash share {formatBpsPct(b.cash_ratio_bps)}</p>
            </div>
          ))}
        </div>
      )}
      {plan && (plan.auto_flat_cutoffs_ist ?? []).length > 0 && (
        <p className="text-[11px] text-[#A0A8B8]">
          Automatic close-out: {(plan.auto_flat_cutoffs_ist ?? []).join(" · ")}
        </p>
      )}
    </section>
  );
}

export interface Top20MatrixProps {
  queue: Top20QueueRespDto | null;
}

/** Top-20 conviction queue matrix (`02.7`). Read-only. */
export function Top20Matrix({ queue }: Top20MatrixProps) {
  if (!queue) return null;
  return (
    <section data-testid="top20-matrix" className="rounded-xl border border-[#232730] bg-[#0E1014] p-4 text-[#F3F5F8]">
      <h2 className="text-sm font-semibold">Today&apos;s top ideas</h2>
      <p className="mb-2 text-[11px] text-[#A0A8B8]">
        {queue.above_floor_count ?? 0} of {queue.universe_total ?? 0} symbols clear the {formatBpsPct(queue.conviction_floor_bps ?? 0)} confidence bar · highest confidence gets capital first.
      </p>
      <ol className="space-y-1 text-xs">
        {(queue.queue ?? []).map((c) => (
          <li key={c.rank} className="grid grid-cols-[2rem_1fr_auto_auto] items-center gap-2 border-b border-[#232730] py-1">
            <span className="font-mono text-[#A0A8B8]">{c.rank}</span>
            <span>
              <span className="font-semibold">{c.strategy_label || c.symbol}</span>
              <span className="ml-1 text-[#A0A8B8]">{c.broker_name}</span>
            </span>
            <span className="font-mono">{formatBpsPct(c.conviction_bps)}</span>
            <span className="font-mono">
              {c.status === "ALLOCATED" ? formatPaiseCompactInr(c.allocated_margin_paise) : "Skipped"}
            </span>
          </li>
        ))}
      </ol>
    </section>
  );
}

export interface PaperSummaryProps {
  pnl: PortfolioPnlDto;
}

/** Practice-mode progress (`02.5`). */
export function PaperSummary({ pnl }: PaperSummaryProps) {
  const p = pnl.paper_summary;
  if (!p) return null;
  return (
    <section data-testid="paper-summary" className="space-y-1 rounded-xl border border-blue-500/30 bg-[#0E1014] p-4 text-xs text-[#F3F5F8]">
      <h2 className="text-sm font-semibold">Practice progress</h2>
      <p>Practice capital {formatPaiseCompactInr(p.simulated_capital_paise)} · today {formatPaiseInr(p.simulated_day_pnl_paise)}</p>
      <p>Simulated fees included: {formatPaiseInr(p.mock_fees_paise)} · ready for your review: {p.ready_for_promotion_count}</p>
    </section>
  );
}

export interface ChecklistProps {
  status: HomeSystemStatusDto;
  onNavigate: (view: string) => void;
}

/** First-run checklist (`02.3` empty state) shown until every step is done. */
export function OnboardingChecklist({ status, onNavigate }: ChecklistProps) {
  const items = status.onboarding_checklist ?? [];
  const open = items.filter((i) => !i.done);
  if (open.length === 0) return null;
  return (
    <section data-testid="onboarding-checklist" className="rounded-xl border border-[#323846] bg-[#0E1014] p-4 text-[#F3F5F8]">
      <h2 className="text-sm font-semibold">Finish setting up</h2>
      <ul className="mt-2 space-y-1 text-xs">
        {items.map((i) => (
          <li key={i.step_id} className="flex items-center justify-between gap-2">
            <span>{i.done ? "✓" : "○"} {i.label}</span>
            {!i.done && i.target_view && (
              <button type="button" onClick={() => onNavigate(i.target_view as string)} className="min-h-[44px] rounded border border-[#323846] px-3">
                Open
              </button>
            )}
          </li>
        ))}
      </ul>
    </section>
  );
}

export interface SystemStripProps {
  status: HomeSystemStatusDto;
  onTightenLimits: () => void;
}

/** Host, storage, vault, research and safety-limit summary strip. */
export function SystemStrip({ status, onTightenLimits }: SystemStripProps) {
  const st = status.storage_summary;
  if (!st) return null;
  return (
    <section data-testid="system-strip" className="grid gap-2 rounded-xl border border-[#232730] bg-[#0E1014] p-4 text-xs text-[#F3F5F8] md:grid-cols-3">
      <p>This machine: {status.host_profile_label}</p>
      <p>Storage: ~{st.live_gb_yr} GB/yr live · ~{st.bootstrap_5yr_gb} GB 5-yr bootstrap · &lt;= {st.ssd_cap_gb} GB cap on {st.baseline_ssd_gb} GB SSD</p>
      <p>Secret vault: {status.usb_vault_status}</p>
      <p>Rule watchers healthy: {status.rules_watchers_ok}/{status.rules_watchers_total}</p>
      <p>Overnight research: {status.overnight_research_status} ({status.overnight_research_pct}% · {status.overnight_candidates_tested} ideas tested)</p>
      <p>
        Daily loss limit {formatPaiseCompactInr(status.daily_loss_cap_paise)} · max slippage {status.max_slippage_bps} bps{" "}
        <button type="button" onClick={onTightenLimits} className="ml-1 min-h-[44px] underline">
          Tighten
        </button>
      </p>
    </section>
  );
}
