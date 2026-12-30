import { useState } from "react";
import {
  BookOpen,
  Calendar,
  ChevronLeft,
  ChevronRight,
  Download,
  Pause,
  Play,
  ShieldCheck,
  Tag,
} from "lucide-react";
import {
  SimilarSetupsPanel,
  type SimilarSetupNeighbor,
} from "@/components/journal/SimilarSetupsPanel";
import {
  WaterfallChart,
  type AttributionWaterfallData,
} from "@/components/journal/WaterfallChart";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import { formatBpsPct, formatPaiseInr } from "@/lib/api";

export interface DecisionBlotterItem {
  decision_id: string;
  mode: string;
  taken: boolean;
  block_reason: string;
  skip_count: number;
  strategy_id: string;
  instrument_id: string;
  net_pnl_paise: number;
  operator_tags: string[];
  operator_notes: string;
}

export interface GhostTickItem {
  label: string;
  price_1e4: number;
  ghost_pnl_paise: number;
}

export interface AltActionCardItem {
  action: string;
  net_pnl_paise: number;
  delta_vs_actual_paise: number;
  partial_depth_capped: boolean;
}

export interface TimingPointItem {
  label: string;
  delta_paise: number;
  stopped_out: boolean;
}

export interface JournalRollupItem {
  period_key: string;
  group_by_val: string;
  trade_count: number;
  win_rate_bps: number;
  gross_pnl_paise: number;
  total_fees_paise: number;
  total_slippage_paise: number;
  net_pnl_paise: number;
}

export interface CalendarDayItem {
  date: string;
  trade_count: number;
  net_pnl_paise: number;
}

export interface ModelMatrixItem {
  model_id: string;
  is_rule_only_baseline: boolean;
  trade_count: number;
  win_rate_bps: number;
  net_pnl_paise: number;
  ml_alpha_over_rule_only_paise: number;
}

export interface StrategyMatrixItem {
  strategy_id: string;
  trade_count: number;
  win_rate_bps: number;
  net_pnl_paise: number;
  total_fees_paise: number;
  total_slippage_paise: number;
}

export interface RlEvolutionItem {
  generation_num: number;
  version_label: string;
  eval_window_end: string;
  win_rate_bps: number;
  rl_episodes_trained: number;
  net_pnl_paise: number;
  top_learned_adjustments: string[];
}

export interface DecisionReplayProps {
  initialDecisions?: DecisionBlotterItem[];
  initialWaterfall?: AttributionWaterfallData;
  initialGhostTicks?: GhostTickItem[];
  initialAltActions?: AltActionCardItem[];
  initialNeighbors?: SimilarSetupNeighbor[];
  initialRollups?: JournalRollupItem[];
  initialCalendarDays?: CalendarDayItem[];
  initialEntryCurve?: TimingPointItem[];
  initialExitCurve?: TimingPointItem[];
  initialEntryEffBps?: number;
  initialExitEffBps?: number;
  initialModelComparison?: ModelMatrixItem[];
  initialStrategyComparison?: StrategyMatrixItem[];
  initialRlEvolution?: RlEvolutionItem[];
  initialPostMortem?: {
    cadence: string;
    window_label: string;
    markdown: string;
    hallucination_guard_passed: boolean;
  };
  onSaveTags?: (decisionId: string, tags: string[], notes: string) => void;
  onExport?: (format: "CSV" | "NDJSON" | "PARQUET") => void;
  onNotify?: (msg: string) => void;
}

const DEFAULT_DECISIONS: DecisionBlotterItem[] = [
  {
    decision_id: "d8d8d8d8-d8d8-d8d8-d8d8-d8d8d8d8d8d8",
    mode: "PAPER",
    taken: true,
    block_reason: "NONE",
    skip_count: 1,
    strategy_id: "strat-orb-nifty",
    instrument_id: "NIFTY26JANFUT",
    net_pnl_paise: 464_700,
    operator_tags: ["opening-range", "clean-breakout"],
    operator_notes: "Clean opening breakout with tight spread.",
  },
  {
    decision_id: "dadadada-dada-dada-dada-dadadadadada",
    mode: "PAPER",
    taken: false,
    block_reason: "SPREAD_TOO_WIDE",
    skip_count: 14,
    strategy_id: "strat-orb-nifty",
    instrument_id: "BANKNIFTY26JANFUT",
    net_pnl_paise: 0,
    operator_tags: ["liquidity-filter"],
    operator_notes: "Skipped 14 wide-spread alerts.",
  },
];

const DEFAULT_WATERFALL: AttributionWaterfallData = {
  base_signal_paise: 380_000,
  regime_routing_paise: 55_000,
  ml_entry_exit_paise: 40_000,
  position_mgmt_paise: 0,
  l5_slippage_paise: 5_000,
  statutory_charges_paise: 5_300,
  net_pnl_paise: 464_700,
  discrepancy_paise: 0,
};

const DEFAULT_GHOST: GhostTickItem[] = [
  { label: "ENTRY", price_1e4: 245_005_000, ghost_pnl_paise: -2_450 },
  { label: "EXIT", price_1e4: 245_945_000, ghost_pnl_paise: 464_700 },
  { label: "+5m", price_1e4: 245_970_000, ghost_pnl_paise: 477_200 },
  { label: "EOD", price_1e4: 245_817_000, ghost_pnl_paise: 400_700 },
];

const DEFAULT_ALTS: AltActionCardItem[] = [
  { action: "Wider Stop (+0.5 ATR)", net_pnl_paise: 464_700, delta_vs_actual_paise: 0, partial_depth_capped: false },
  { action: "Tighter Trailing Stop", net_pnl_paise: 482_200, delta_vs_actual_paise: 17_500, partial_depth_capped: false },
  { action: "Hold to Next Horizon", net_pnl_paise: 477_200, delta_vs_actual_paise: 12_500, partial_depth_capped: false },
  { action: "Take Skipped Signal", net_pnl_paise: 477_200, delta_vs_actual_paise: 12_500, partial_depth_capped: false },
];

const DEFAULT_NEIGHBORS: SimilarSetupNeighbor[] = [
  {
    decision_id: "d9d9d9d9-d9d9-d9d9-d9d9-d9d9d9d9d9d9",
    mode: "PAPER",
    strategy_id: "strat-orb-nifty",
    instrument_id: "NIFTY26JANFUT",
    provenance_code: 1,
    distance: 0.0142,
    net_pnl_paise: 312_000,
    mae_bps: 110,
    mfe_bps: 540,
    exit_regret_paise: 4_000,
  },
];

const DEFAULT_ROLLUPS: JournalRollupItem[] = [
  {
    period_key: "FY2025-26",
    group_by_val: "DHAN",
    trade_count: 14,
    win_rate_bps: 7_142,
    gross_pnl_paise: 470_000,
    total_fees_paise: 5_300,
    total_slippage_paise: 5_000,
    net_pnl_paise: 464_700,
  },
  {
    period_key: "FY2026-27",
    group_by_val: "FYERS",
    trade_count: 9,
    win_rate_bps: 6_667,
    gross_pnl_paise: 317_000,
    total_fees_paise: 5_000,
    total_slippage_paise: 4_200,
    net_pnl_paise: 312_000,
  },
];

const DEFAULT_CALENDAR: CalendarDayItem[] = [
  { date: "2026-03-31", trade_count: 2, net_pnl_paise: 464_700 },
  { date: "2026-04-02", trade_count: 1, net_pnl_paise: -98_400 },
  { date: "2026-12-30", trade_count: 2, net_pnl_paise: 312_000 },
];

const DEFAULT_ENTRY_CURVE: TimingPointItem[] = [
  { label: "-15m", delta_paise: -18_000, stopped_out: false },
  { label: "-5m", delta_paise: -6_500, stopped_out: false },
  { label: "-1m", delta_paise: -900, stopped_out: false },
  { label: "+1m", delta_paise: 1_800, stopped_out: false },
  { label: "+5m", delta_paise: -4_200, stopped_out: false },
  { label: "+15m", delta_paise: -14_000, stopped_out: false },
];

const DEFAULT_EXIT_CURVE: TimingPointItem[] = [
  { label: "-15m", delta_paise: -22_000, stopped_out: false },
  { label: "-5m", delta_paise: -8_400, stopped_out: false },
  { label: "+1m", delta_paise: 6_400, stopped_out: false },
  { label: "+5m", delta_paise: 12_500, stopped_out: false },
  { label: "+15m", delta_paise: -42_000, stopped_out: true },
  { label: "EOD", delta_paise: -42_000, stopped_out: true },
];

const DEFAULT_MODELS: ModelMatrixItem[] = [
  {
    model_id: "gbdt-exit-v2",
    is_rule_only_baseline: false,
    trade_count: 24,
    win_rate_bps: 7_080,
    net_pnl_paise: 464_700,
    ml_alpha_over_rule_only_paise: 95_000,
  },
  {
    model_id: "RULE_ONLY_BASELINE",
    is_rule_only_baseline: true,
    trade_count: 24,
    win_rate_bps: 6_250,
    net_pnl_paise: 369_700,
    ml_alpha_over_rule_only_paise: 0,
  },
];

const DEFAULT_STRATS: StrategyMatrixItem[] = [
  {
    strategy_id: "strat-orb-nifty",
    trade_count: 23,
    win_rate_bps: 6_956,
    net_pnl_paise: 776_700,
    total_fees_paise: 10_300,
    total_slippage_paise: 9_200,
  },
  {
    strategy_id: "strat-vwap-eq",
    trade_count: 11,
    win_rate_bps: 4_545,
    net_pnl_paise: -98_400,
    total_fees_paise: 3_400,
    total_slippage_paise: 2_100,
  },
];

const DEFAULT_RL: RlEvolutionItem[] = [
  {
    generation_num: 1,
    version_label: "Gen 1",
    eval_window_end: "2026-11-15",
    win_rate_bps: 5_900,
    rl_episodes_trained: 12_500,
    net_pnl_paise: 420_000,
    top_learned_adjustments: ["Skip breakout entries when quoted spread exceeds 15 bps"],
  },
  {
    generation_num: 2,
    version_label: "Gen 2",
    eval_window_end: "2026-12-30",
    win_rate_bps: 6_670,
    rl_episodes_trained: 28_400,
    net_pnl_paise: 678_300,
    top_learned_adjustments: ["Tighten trailing exit after +1.5R during steady trend"],
  },
];

const DEFAULT_POSTMORTEM = {
  cadence: "DAILY_NSE_BSE",
  window_label: "2026-12-30",
  markdown: "Daily Review: 2 taken trades, 2 winners, 14 skipped wide-spread alerts, exact net profit ₹7,767.00.",
  hallucination_guard_passed: true,
};

function TimingSvgCurve({ title, points }: { title: string; points: TimingPointItem[] }) {
  const maxAbs = points.reduce((m, p) => Math.max(m, Math.abs(p.delta_paise)), 1);
  const w = 360;
  const h = 110;
  const midY = 55;
  const stepX = points.length > 1 ? Math.trunc((w - 40) / (points.length - 1)) : 0;

  const coords = points.map((p, idx) => {
    const x = 20 + idx * stepX;
    const y = midY - Math.round((p.delta_paise * 38) / maxAbs);
    return { x, y, ...p };
  });
  const polyline = coords.map((c) => `${c.x},${c.y}`).join(" ");

  return (
    <div className="space-y-2 rounded-lg border p-3">
      <div className="flex items-center justify-between text-xs font-medium">
        <span>{title}</span>
        {points.some((p) => p.stopped_out) && (
          <Badge variant="destructive" className="text-[10px]">
            Stop-Out Bounded
          </Badge>
        )}
      </div>
      <svg viewBox={`0 0 ${w} ${h}`} className="h-28 w-full" role="img" aria-label={title}>
        <line x1="16" y1={midY} x2={w - 16} y2={midY} stroke="currentColor" strokeOpacity="0.2" />
        <polyline fill="none" stroke="currentColor" strokeWidth="2" points={polyline} />
        {coords.map((c) => (
          <g key={c.label}>
            <circle
              cx={c.x}
              cy={c.y}
              r={c.stopped_out ? 5 : 3.5}
              fill={c.stopped_out ? "#e11d48" : c.delta_paise >= 0 ? "#10b981" : "#64748b"}
            />
            <text x={c.x} y={h - 4} textAnchor="middle" fontSize="9" fill="currentColor">
              {c.stopped_out ? `${c.label} ✕` : c.label}
            </text>
          </g>
        ))}
      </svg>
    </div>
  );
}

export function DecisionReplay({
  initialDecisions = DEFAULT_DECISIONS,
  initialWaterfall = DEFAULT_WATERFALL,
  initialGhostTicks = DEFAULT_GHOST,
  initialAltActions = DEFAULT_ALTS,
  initialNeighbors = DEFAULT_NEIGHBORS,
  initialRollups = DEFAULT_ROLLUPS,
  initialCalendarDays = DEFAULT_CALENDAR,
  initialEntryCurve = DEFAULT_ENTRY_CURVE,
  initialExitCurve = DEFAULT_EXIT_CURVE,
  initialEntryEffBps = 8_100,
  initialExitEffBps = 7_900,
  initialModelComparison = DEFAULT_MODELS,
  initialStrategyComparison = DEFAULT_STRATS,
  initialRlEvolution = DEFAULT_RL,
  initialPostMortem = DEFAULT_POSTMORTEM,
  onSaveTags,
  onExport,
  onNotify,
}: DecisionReplayProps) {
  const [filterTaken, setFilterTaken] = useState<"ALL" | "TAKEN" | "SKIPPED">("ALL");
  const [selectedId, setSelectedId] = useState<string>(initialDecisions[0]?.decision_id ?? "");
  const [scrubIndex, setScrubIndex] = useState<number>(0);
  const [playing, setPlaying] = useState<boolean>(false);
  const [period, setPeriod] = useState<"daily" | "weekly" | "monthly" | "yearly">("yearly");
  const [calendarMode, setCalendarMode] = useState<"fy" | "cal">("fy");
  const [groupBy, setGroupBy] = useState<string>("broker");
  const [selectedDate, setSelectedDate] = useState<string | null>(null);
  const [tagDraft, setTagDraft] = useState<string>(
    initialDecisions[0]?.operator_tags.join(", ") ?? "",
  );
  const [noteDraft, setNoteDraft] = useState<string>(initialDecisions[0]?.operator_notes ?? "");

  const visibleDecisions = initialDecisions.filter((d) =>
    filterTaken === "ALL" ? true : filterTaken === "TAKEN" ? d.taken : !d.taken,
  );
  const activeTick = initialGhostTicks[scrubIndex] ?? initialGhostTicks[0];

  // Scope Space / ArrowLeft / ArrowRight strictly to the focused replay canvas!
  const handleReplayKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (e.key === " ") {
      e.preventDefault();
      setPlaying((p) => !p);
    } else if (e.key === "ArrowRight") {
      e.preventDefault();
      setScrubIndex((i) => Math.min(initialGhostTicks.length - 1, i + 1));
    } else if (e.key === "ArrowLeft") {
      e.preventDefault();
      setScrubIndex((i) => Math.max(0, i - 1));
    }
  };

  const handleSave = (e: React.FormEvent) => {
    e.preventDefault();
    const tags = tagDraft
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean);
    onSaveTags?.(selectedId, tags, noteDraft);
    onNotify?.("Saved trade tags and review notes (financial ledger amounts stay immutable).");
  };

  const effX = 20 + Math.round((Math.min(10_000, Math.max(0, initialEntryEffBps)) * 160) / 10_000);
  const effY = 180 - Math.round((Math.min(10_000, Math.max(0, initialExitEffBps)) * 160) / 10_000);

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="flex items-center gap-2 text-xl font-semibold tracking-tight">
            <BookOpen className="h-5 w-5" />
            Trade Journal &amp; Decision Replay
          </h2>
          <p className="text-sm text-muted-foreground">
            Review every taken trade and skipped alert, scrub post-exit outcomes, and inspect exact rupee analytics.
          </p>
        </div>
        <div className="flex flex-wrap gap-2">
          {(["CSV", "NDJSON", "PARQUET"] as const).map((fmt) => (
            <Button
              key={fmt}
              size="sm"
              variant="outline"
              onClick={() => {
                onExport?.(fmt);
                onNotify?.(`Started ${fmt} journal export.`);
              }}
            >
              <Download className="h-3.5 w-3.5" /> Export {fmt}
            </Button>
          ))}
        </div>
      </div>

      {/* Period, Calendar (FY vs Cal), and 8-Dimension Group Switchers */}
      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2">
            <Calendar className="h-5 w-5" />
            Performance Rollups &amp; Calendar Heatmap
          </CardTitle>
          <CardDescription>
            Compare Daily, Weekly, Monthly, or Yearly results across Indian Financial Year (Apr–Mar) and Calendar Year.
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-4">
          <div className="flex flex-wrap items-center gap-3 text-xs">
            <div className="flex items-center gap-1" role="group" aria-label="Period Switcher">
              {(["daily", "weekly", "monthly", "yearly"] as const).map((p) => (
                <Button
                  key={p}
                  size="sm"
                  variant={period === p ? "default" : "outline"}
                  onClick={() => setPeriod(p)}
                >
                  {p[0].toUpperCase() + p.slice(1)}
                </Button>
              ))}
            </div>
            <div className="flex items-center gap-1" role="group" aria-label="Calendar Switcher">
              <Button
                size="sm"
                variant={calendarMode === "fy" ? "default" : "outline"}
                onClick={() => setCalendarMode("fy")}
              >
                Indian FY (Apr–Mar)
              </Button>
              <Button
                size="sm"
                variant={calendarMode === "cal" ? "default" : "outline"}
                onClick={() => setCalendarMode("cal")}
              >
                Calendar (Jan–Dec)
              </Button>
            </div>
            <div className="flex flex-wrap items-center gap-1" role="group" aria-label="Group By Switcher">
              {[
                ["broker", "Broker"],
                ["strategy", "Strategy"],
                ["symbol", "Symbol"],
                ["regime", "Market Mood"],
                ["dow", "Day of Week"],
                ["hour", "Hour"],
                ["side", "Side"],
                ["tag", "Tag"],
              ].map(([key, label]) => (
                <Button
                  key={key}
                  size="sm"
                  variant={groupBy === key ? "secondary" : "ghost"}
                  onClick={() => setGroupBy(key)}
                >
                  {label}
                </Button>
              ))}
            </div>
          </div>

          <div className="grid gap-4 lg:grid-cols-2">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Period</TableHead>
                  <TableHead>Group</TableHead>
                  <TableHead>Trades / Win</TableHead>
                  <TableHead>Fees &amp; Slippage</TableHead>
                  <TableHead className="text-right">Net P&amp;L</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {initialRollups.map((r) => (
                  <TableRow key={`${r.period_key}-${r.group_by_val}`}>
                    <TableCell className="font-mono text-xs">{r.period_key}</TableCell>
                    <TableCell className="font-medium">{r.group_by_val}</TableCell>
                    <TableCell className="font-mono text-xs">
                      {r.trade_count} · {formatBpsPct(r.win_rate_bps)}
                    </TableCell>
                    <TableCell className="font-mono text-xs">
                      {formatPaiseInr(r.total_fees_paise)} / {formatPaiseInr(r.total_slippage_paise)}
                    </TableCell>
                    <TableCell className="text-right font-mono font-semibold">
                      {formatPaiseInr(r.net_pnl_paise)}
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>

            <div className="space-y-2 rounded-lg border p-3">
              <div className="flex items-center justify-between text-xs font-medium">
                <span>Daily P&amp;L Calendar Heatmap</span>
                {selectedDate && (
                  <Button size="sm" variant="ghost" onClick={() => setSelectedDate(null)}>
                    Clear Day Filter ({selectedDate})
                  </Button>
                )}
              </div>
              <div className="grid grid-cols-3 gap-2">
                {initialCalendarDays.map((day) => (
                  <button
                    key={day.date}
                    type="button"
                    onClick={() => setSelectedDate(day.date)}
                    className={`rounded-md border p-2 text-left text-xs ${
                      day.net_pnl_paise >= 0
                        ? "border-emerald-500/50 bg-emerald-500/15"
                        : "border-rose-500/50 bg-rose-500/15"
                    }`}
                  >
                    <div className="font-mono">{day.date}</div>
                    <div className="font-mono font-semibold">
                      {formatPaiseInr(day.net_pnl_paise)}
                    </div>
                    <div className="text-[10px] text-muted-foreground">
                      {day.trade_count} trade(s)
                    </div>
                  </button>
                ))}
              </div>
            </div>
          </div>
        </CardContent>
      </Card>

      {/* Taken / Skipped Blotter + Focused Replay Canvas */}
      <div className="grid gap-6 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <div className="flex items-center justify-between">
              <CardTitle>Decisions Blotter</CardTitle>
              <div className="flex gap-1">
                {(["ALL", "TAKEN", "SKIPPED"] as const).map((f) => (
                  <Button
                    key={f}
                    size="sm"
                    variant={filterTaken === f ? "default" : "outline"}
                    onClick={() => setFilterTaken(f)}
                  >
                    {f}
                  </Button>
                ))}
              </div>
            </div>
          </CardHeader>
          <CardContent className="space-y-2">
            {visibleDecisions.map((d) => (
              <button
                key={d.decision_id}
                type="button"
                onClick={() => {
                  setSelectedId(d.decision_id);
                  setTagDraft(d.operator_tags.join(", "));
                  setNoteDraft(d.operator_notes);
                }}
                className={`flex w-full items-center justify-between rounded-lg border p-3 text-left text-sm ${
                  selectedId === d.decision_id ? "border-primary bg-primary/5" : ""
                }`}
              >
                <div>
                  <div className="font-medium">
                    {d.instrument_id} · {d.strategy_id}
                  </div>
                  <div className="text-xs text-muted-foreground">
                    {d.taken
                      ? `Taken (${d.mode})`
                      : `Skipped ×${d.skip_count}: ${d.block_reason}`}
                  </div>
                </div>
                <span className="font-mono font-semibold">{formatPaiseInr(d.net_pnl_paise)}</span>
              </button>
            ))}
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Interactive Post-Exit Replay Scrubber</CardTitle>
            <CardDescription>
              Focus the replay box and use Space, Left Arrow, or Right Arrow to step through post-exit price action.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-4">
            <div
              tabIndex={0}
              role="region"
              aria-label="Replay Scrubber Canvas"
              onKeyDown={handleReplayKeyDown}
              className="rounded-lg border bg-muted/20 p-4 focus:outline-none focus:ring-2 focus:ring-primary"
            >
              <div className="flex items-center justify-between">
                <div className="text-sm font-medium">
                  Frame: <span className="font-mono">{activeTick?.label ?? "ENTRY"}</span>
                </div>
                <div className="font-mono text-sm font-semibold">
                  Ghost P&amp;L: {formatPaiseInr(activeTick?.ghost_pnl_paise ?? 0)}
                </div>
              </div>
              <div className="mt-3 flex items-center gap-2">
                <Button
                  size="sm"
                  variant="outline"
                  aria-label="Previous replay step"
                  onClick={() => setScrubIndex((i) => Math.max(0, i - 1))}
                >
                  <ChevronLeft className="h-4 w-4" />
                </Button>
                <Button
                  size="sm"
                  variant="outline"
                  aria-label="Toggle replay playback"
                  onClick={() => setPlaying((p) => !p)}
                >
                  {playing ? <Pause className="h-4 w-4" /> : <Play className="h-4 w-4" />}
                </Button>
                <Button
                  size="sm"
                  variant="outline"
                  aria-label="Next replay step"
                  onClick={() =>
                    setScrubIndex((i) => Math.min(initialGhostTicks.length - 1, i + 1))
                  }
                >
                  <ChevronRight className="h-4 w-4" />
                </Button>
                <span className="text-xs text-muted-foreground">
                  Step {scrubIndex + 1} / {initialGhostTicks.length}
                </span>
              </div>
            </div>

            <div className="grid gap-2 sm:grid-cols-2">
              {initialAltActions.map((alt) => (
                <div key={alt.action} className="rounded-md border p-2.5 text-xs">
                  <div className="font-medium">{alt.action}</div>
                  <div className="mt-1 font-mono font-semibold">
                    {formatPaiseInr(alt.net_pnl_paise)} (Δ {formatPaiseInr(alt.delta_vs_actual_paise)})
                  </div>
                </div>
              ))}
            </div>
          </CardContent>
        </Card>
      </div>

      {/* Entry/Exit Timing SVG Curves + Execution Efficiency Quadrant */}
      <div className="grid gap-6 lg:grid-cols-3">
        <TimingSvgCurve title="Entry Timing Counterfactual (-15m to +15m)" points={initialEntryCurve} />
        <TimingSvgCurve title="Risk-Bounded Exit Timing (-15m to EOD)" points={initialExitCurve} />
        <Card>
          <CardHeader className="pb-2">
            <CardTitle className="text-sm">Execution Efficiency Quadrant</CardTitle>
            <CardDescription className="text-xs">
              Entry {formatBpsPct(initialEntryEffBps)} · Exit {formatBpsPct(initialExitEffBps)}
            </CardDescription>
          </CardHeader>
          <CardContent>
            <svg viewBox="0 0 200 200" className="h-36 w-full" role="img" aria-label="Execution Efficiency Quadrant">
              <rect x="20" y="20" width="160" height="160" fill="none" stroke="currentColor" strokeOpacity="0.25" />
              <line x1="116" y1="20" x2="116" y2="180" stroke="currentColor" strokeDasharray="3 3" strokeOpacity="0.4" />
              <line x1="20" y1="84" x2="180" y2="84" stroke="currentColor" strokeDasharray="3 3" strokeOpacity="0.4" />
              <circle cx={effX} cy={effY} r="6" fill="#10b981" />
              <text x="150" y="34" fontSize="9" fill="currentColor">Optimal</text>
            </svg>
          </CardContent>
        </Card>
      </div>

      {/* Zero-Paise Waterfall + Grounded Post-Mortem + Operator Tags */}
      <div className="grid gap-6 lg:grid-cols-2">
        <WaterfallChart waterfall={initialWaterfall} />

        <div className="space-y-4">
          <Card>
            <CardHeader>
              <div className="flex items-center justify-between gap-2">
                <CardTitle>Daily &amp; Weekly Verified Review</CardTitle>
                <Badge variant={initialPostMortem.hallucination_guard_passed ? "success" : "warning"}>
                  <ShieldCheck className="mr-1 h-3.5 w-3.5" />
                  {initialPostMortem.hallucination_guard_passed
                    ? "Verified Facts Shield"
                    : "Deterministic Rust Fallback"}
                </Badge>
              </div>
              <CardDescription>
                {initialPostMortem.cadence} · {initialPostMortem.window_label}
              </CardDescription>
            </CardHeader>
            <CardContent className="text-sm">{initialPostMortem.markdown}</CardContent>
          </Card>

          <Card>
            <CardHeader className="pb-2">
              <CardTitle className="flex items-center gap-2 text-sm">
                <Tag className="h-4 w-4" />
                Journal Tags &amp; Review Notes
              </CardTitle>
            </CardHeader>
            <CardContent>
              <form onSubmit={handleSave} className="space-y-2.5">
                <Input
                  aria-label="Playbook and mistake tags"
                  value={tagDraft}
                  onChange={(e) => setTagDraft(e.target.value)}
                  placeholder="opening-range, clean-breakout"
                />
                <Input
                  aria-label="Operator review notes"
                  value={noteDraft}
                  onChange={(e) => setNoteDraft(e.target.value)}
                  placeholder="What went right or wrong?"
                />
                <Button size="sm" type="submit">
                  Save Notes
                </Button>
              </form>
            </CardContent>
          </Card>
        </div>
      </div>

      {/* Model vs Model vs Rule-Only, Strategy Comparison, and RL Evolution Timeline */}
      <div className="grid gap-6 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle>Model vs Model vs Rule-Only Matrix</CardTitle>
            <CardDescription>
              Exact rupee comparison isolating AI overlay value against pure deterministic rules.
            </CardDescription>
          </CardHeader>
          <CardContent>
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Model</TableHead>
                  <TableHead>Win Rate</TableHead>
                  <TableHead>AI Uplift</TableHead>
                  <TableHead className="text-right">Net P&amp;L</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {initialModelComparison.map((m) => (
                  <TableRow key={m.model_id}>
                    <TableCell className="font-medium">
                      {m.is_rule_only_baseline ? "Rule-Only Baseline" : m.model_id}
                    </TableCell>
                    <TableCell className="font-mono text-xs">
                      {formatBpsPct(m.win_rate_bps)}
                    </TableCell>
                    <TableCell className="font-mono text-xs">
                      {formatPaiseInr(m.ml_alpha_over_rule_only_paise)}
                    </TableCell>
                    <TableCell className="text-right font-mono font-semibold">
                      {formatPaiseInr(m.net_pnl_paise)}
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Strategy Comparison &amp; Fees/Slippage Drag</CardTitle>
            <CardDescription>
              Side-by-side strategy net profit, statutory fees, and order book slippage.
            </CardDescription>
          </CardHeader>
          <CardContent>
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Strategy</TableHead>
                  <TableHead>Win Rate</TableHead>
                  <TableHead>Fees / Slippage</TableHead>
                  <TableHead className="text-right">Net P&amp;L</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {initialStrategyComparison.map((s) => (
                  <TableRow key={s.strategy_id}>
                    <TableCell className="font-medium">{s.strategy_id}</TableCell>
                    <TableCell className="font-mono text-xs">
                      {formatBpsPct(s.win_rate_bps)}
                    </TableCell>
                    <TableCell className="font-mono text-xs">
                      {formatPaiseInr(s.total_fees_paise)} / {formatPaiseInr(s.total_slippage_paise)}
                    </TableCell>
                    <TableCell className="text-right font-mono font-semibold">
                      {formatPaiseInr(s.net_pnl_paise)}
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </CardContent>
        </Card>
      </div>

      <Card>
        <CardHeader>
          <CardTitle>Learning Evolution Timeline</CardTitle>
          <CardDescription>
            Generation-by-generation improvements learned from past trades and skipped setups.
          </CardDescription>
        </CardHeader>
        <CardContent className="grid gap-3 md:grid-cols-2">
          {initialRlEvolution.map((snap) => (
            <div key={snap.generation_num} className="rounded-lg border p-3 text-sm">
              <div className="flex items-center justify-between">
                <strong>
                  {snap.version_label} · {snap.eval_window_end}
                </strong>
                <Badge variant="secondary" className="font-mono">
                  {snap.rl_episodes_trained.toLocaleString("en-IN")} episodes
                </Badge>
              </div>
              <div className="mt-1 font-mono text-xs">
                Win Rate {formatBpsPct(snap.win_rate_bps)} · Net {formatPaiseInr(snap.net_pnl_paise)}
              </div>
              <ul className="mt-2 list-disc pl-4 text-xs text-muted-foreground">
                {snap.top_learned_adjustments.map((adj, i) => (
                  <li key={i}>{adj}</li>
                ))}
              </ul>
            </div>
          ))}
        </CardContent>
      </Card>

      <SimilarSetupsPanel
        activeHeaderMode="PAPER"
        winRateBps={10_000}
        medianNetPaise={312_000}
        queryLatencyMs={2}
        neighbors={initialNeighbors}
        onSelectNeighbor={(id) => {
          setSelectedId(id);
          onNotify?.(`Loaded similar setup ${id.slice(0, 8)} for comparison.`);
        }}
      />
    </div>
  );
}
