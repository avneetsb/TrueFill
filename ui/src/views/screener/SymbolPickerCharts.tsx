import type { FourPillarScoreDto, ScreenerFactorsDto, ScreenerFunnelDto, ScreenerStorageBudgetDto } from "@/lib/api";

export function formatPaiseInr(paise?: number): string {
  if (paise === undefined || !Number.isFinite(paise)) return "₹0";
  const sign = paise < 0 ? "-" : "";
  const abs = BigInt(Math.trunc(Math.abs(paise)));
  const rupees = abs / 100n;
  const formatted = rupees.toLocaleString("en-IN");
  return `${sign}₹${formatted}`;
}

export function formatCroreFromPaise(paise?: number): string {
  if (paise === undefined || !Number.isFinite(paise) || paise <= 0) return "₹0 Cr";
  const crInt = BigInt(Math.trunc(paise)) / 1_000_000_000n;
  return `₹${crInt.toLocaleString("en-IN")} Cr`;
}

export function formatBytesCompact(bytes?: number): string {
  if (bytes === undefined || !Number.isFinite(bytes) || bytes <= 0) return "0 MB";
  const mb10 = Math.trunc((bytes * 10) / 1_000_000);
  if (mb10 >= 10_000) {
    const gb10 = Math.trunc(mb10 / 1_000);
    return `${Math.trunc(gb10 / 10)}.${gb10 % 10} GB`;
  }
  if (mb10 >= 10) {
    return `${Math.trunc(mb10 / 10)}.${mb10 % 10} MB`;
  }
  return `${Math.max(1, Math.trunc(bytes / 1_000))} KB`;
}

export function formatBpsScore(bps?: number): string {
  if (bps === undefined || !Number.isFinite(bps)) return "0";
  return String(Math.round(bps / 100));
}

export function SelectionFunnelSvg({ funnel }: { funnel: ScreenerFunnelDto }) {
  const rows = [
    { label: "Market Universe", count: funnel.market_universe_count, pct: 100, color: "var(--muted-foreground, #64748b)" },
    { label: "Watchlist Backups", count: funnel.watchlist_backup_count, pct: 56, color: "var(--chart-2, #38bdf8)" },
    { label: "Top-20 Active Pool", count: funnel.active_top20_cap, pct: 38, color: "var(--chart-1, #22c55e)" },
    { label: "Tier A Full Depth", count: funnel.active_tier_a_count, pct: 26, color: "var(--primary, #3b82f6)" },
    { label: "Blocked / Excluded", count: funnel.excluded_count, pct: 18, color: "var(--destructive, #ef4444)" },
  ];

  return (
    <div className="rounded-lg border border-border bg-card p-3" data-testid="symbol-picker-funnel">
      <div className="mb-2 flex items-center justify-between text-xs">
        <span className="font-semibold text-foreground">Selection Funnel</span>
        <span className="font-mono text-muted-foreground">
          {funnel.market_universe_count.toLocaleString("en-IN")} &rarr; {funnel.active_tier_a_count + funnel.watchlist_backup_count} &rarr; {funnel.active_tier_a_count}
        </span>
      </div>
      <svg viewBox="0 0 360 118" className="h-[118px] w-full" role="img" aria-label="Symbol selection funnel chart">
        {rows.map((row, idx) => {
          const y = idx * 23 + 4;
          const barW = Math.max(24, Math.round((row.pct * 195) / 100));
          return (
            <g key={row.label} transform={`translate(0, ${y})`}>
              <text x="0" y="13" fill="currentColor" fontSize="11" className="fill-muted-foreground">
                {row.label}
              </text>
              <rect x="122" y="2" width="195" height="14" rx="4" fill="currentColor" className="fill-muted/40" />
              <rect x="122" y="2" width={barW} height="14" rx="4" fill={row.color} />
              <text x="356" y="13" textAnchor="end" fontSize="11" fontWeight="600" className="fill-foreground font-mono">
                {row.count}
              </text>
            </g>
          );
        })}
      </svg>
    </div>
  );
}

export function QualityScoreBar({
  pillars,
  factors,
  showSevenFactors,
}: {
  pillars?: FourPillarScoreDto;
  factors?: ScreenerFactorsDto;
  showSevenFactors: boolean;
}) {
  if (!showSevenFactors && pillars) {
    const segs = [
      { label: "Liquidity", val: pillars.liquidity_bps, color: "var(--chart-1, #22c55e)" },
      { label: "Volatility", val: pillars.volatility_bps, color: "var(--chart-2, #38bdf8)" },
      { label: "Tight Spreads", val: pillars.tight_spreads_bps, color: "var(--chart-3, #f59e0b)" },
      { label: "Clean Trend", val: pillars.clean_trend_bps, color: "var(--chart-4, #a78bfa)" },
    ];
    const total = segs.reduce((acc, s) => acc + Math.max(0, s.val), 0) || 1;
    return (
      <div className="space-y-1">
        <div className="flex h-2 w-full overflow-hidden rounded-full bg-muted" role="img" aria-label="Four-pillar quality score breakdown">
          {segs.map((s) => (
            <div
              key={s.label}
              title={`${s.label}: ${formatBpsScore(s.val)}`}
              style={{ width: `${Math.round((Math.max(0, s.val) * 100) / total)}%`, backgroundColor: s.color }}
            />
          ))}
        </div>
        <div className="flex flex-wrap gap-x-2 gap-y-0.5 text-[10px] text-muted-foreground font-mono">
          {segs.map((s) => (
            <span key={s.label}>
              {s.label.slice(0, 3)} {formatBpsScore(s.val)}
            </span>
          ))}
        </div>
      </div>
    );
  }

  if (factors) {
    const rows = [
      ["Turn", factors.liquidity_turnover_bps],
      ["Sprd", factors.spread_tightness_bps],
      ["Dpth", factors.top5_depth_resilience_bps],
      ["Vol", factors.realized_vol_range_bps],
      ["OI", factors.option_oi_density_bps],
      ["Mrgn", factors.margin_efficiency_bps],
      ["Edge", factors.edge_probe_bps],
    ] as const;
    return (
      <div className="grid grid-cols-7 gap-1 font-mono text-[10px]" data-testid="seven-factor-breakdown">
        {rows.map(([k, v]) => (
          <div key={k} className="rounded bg-muted/60 px-1 py-0.5 text-center">
            <div className="text-muted-foreground">{k}</div>
            <div className="font-semibold text-foreground">{v}</div>
          </div>
        ))}
      </div>
    );
  }

  return <span className="text-xs text-muted-foreground">—</span>;
}

export function TwelveMonthWinBars({ history }: { history?: number[] }) {
  const items = history && history.length > 0 ? history.slice(-12) : [1, 1, 0, 1, -1, 1, 1, 1, -1, 1, 1, 1];
  return (
    <div className="flex h-5 items-end gap-0.5" role="img" aria-label="12-month win history">
      {items.map((v, i) => (
        <span
          key={i}
          className={`w-1.5 rounded-t-sm ${
            v > 0
              ? "h-4 bg-emerald-500/80"
              : v < 0
                ? "h-2.5 bg-rose-500/75"
                : "h-1.5 bg-muted-foreground/40"
          }`}
          title={v > 0 ? "Positive month" : v < 0 ? "Negative month" : "Flat month"}
        />
      ))}
    </div>
  );
}

export function SwapTimelineHighlight() {
  return (
    <div className="rounded-md border border-border bg-muted/30 px-3 py-2 text-xs">
      <div className="mb-1 flex items-center justify-between font-medium text-foreground">
        <span>Zero-Gap Weekly Swap Handover</span>
        <span className="font-mono text-muted-foreground">650 ms overlap</span>
      </div>
      <svg viewBox="0 0 320 28" className="h-7 w-full" role="img" aria-label="650 millisecond swap handover timeline">
        <rect x="0" y="6" width="190" height="8" rx="4" fill="var(--chart-3, #f59e0b)" opacity="0.85" />
        <rect x="130" y="16" width="190" height="8" rx="4" fill="var(--chart-1, #22c55e)" opacity="0.9" />
        <text x="0" y="25" fontSize="9" className="fill-muted-foreground font-mono">Old Feed</text>
        <text x="320" y="12" textAnchor="end" fontSize="9" className="fill-muted-foreground font-mono">New Feed</text>
      </svg>
    </div>
  );
}

export function StorageBudgetBarSvg({ budget }: { budget: ScreenerStorageBudgetDto }) {
  const cap = Math.max(1, budget.ssd_cap_mb);
  const usedPct = Math.min(100, Math.round((budget.current_five_yr_used_mb * 100) / cap));
  const usedGb = (Math.trunc((budget.current_five_yr_used_mb * 10) / 1000) / 10).toFixed(1);
  const capGb = (Math.trunc((budget.ssd_cap_mb * 10) / 1000) / 10).toFixed(1);
  const liveGb = (Math.trunc((budget.live_annual_mb * 10) / 1000) / 10).toFixed(1);

  return (
    <div className="rounded-lg border border-border bg-card p-3" data-testid="storage-budget-bar">
      <div className="mb-1.5 flex items-center justify-between text-xs">
        <span className="font-semibold text-foreground">5-Year Local Storage Budget</span>
        <span className="font-mono text-muted-foreground">
          {usedGb} / {capGb} GB ({usedPct}%)
        </span>
      </div>
      <svg viewBox="0 0 360 18" className="h-4 w-full" role="img" aria-label={`Storage usage ${usedGb} of ${capGb} GB`}>
        <rect x="0" y="3" width="360" height="12" rx="6" fill="currentColor" className="fill-muted" />
        <rect
          x="0"
          y="3"
          width={Math.max(8, Math.round((usedPct * 360) / 100))}
          height="12"
          rx="6"
          fill={budget.trim_guard_active ? "var(--destructive, #ef4444)" : "var(--chart-1, #22c55e)"}
        />
      </svg>
      <div className="mt-1.5 flex flex-wrap items-center justify-between gap-2 text-[11px] text-muted-foreground">
        <span>~{liveGb} GB/yr live growth · Raw buffer {budget.raw_buffer_days}d</span>
        <span className={budget.trim_guard_active ? "font-semibold text-amber-400" : "text-emerald-400"}>
          {budget.trim_guard_active ? "Trim Guard Active" : "Healthy Headroom"}
        </span>
      </div>
    </div>
  );
}
