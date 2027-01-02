import { useEffect, useState } from "react";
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
import { JournalCalendarHeatmap } from "@/components/journal/JournalCalendarHeatmap";
import { JournalGroupViews } from "@/components/journal/JournalGroupViews";
import { JournalKpiStrip } from "@/components/journal/JournalKpiStrip";
import { JournalLeaksAndReconcile, type JournalLeaksData } from "@/components/journal/JournalLeaksAndReconcile";
import { JournalModelAndRlViews } from "@/components/journal/JournalModelAndRlViews";
import { ContractNoteDiffModal, JournalExportModal } from "@/components/journal/JournalOverlays";
import { JournalPeriodViews } from "@/components/journal/JournalPeriodViews";
import { JournalResponsiveViews } from "@/components/journal/JournalResponsiveViews";
import { JournalSkippedAndReplay } from "@/components/journal/JournalSkippedAndReplay";
import { JournalStatesGallery } from "@/components/journal/JournalStatesGallery";
import {
  LOSS_COLOR,
  MUTED_COLOR,
  PROFIT_COLOR,
  humanBroker,
  humanCadence,
  humanSkipReason,
  humanStrategy,
  pnlColor,
} from "@/components/journal/journalFormatters";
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
import {
  formatBpsPct,
  formatPaiseInr,
  journalGetAnalyticsSummary,
  journalGetCalendar,
  journalGetLeaksAndReconciliation,
  journalGetModelComparisons,
  journalGetRlEvolution,
  journalGetRollups,
  journalGetStrategyComparisons,
  journalResyncReconciliation,
  ledgerCreateExport,
  ledgerGetLatestPostmortem,
  ledgerListDecisions,
  ledgerPatchDecisionTags,
  type JournalAnalyticsSummaryApi,
} from "@/lib/api";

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
  /** When true, fetches live data from `/api/v1/journal/*` and `/api/v1/ledger/*`. Defaults to false for deterministic unit tests. */
  liveMode?: boolean;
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
    top_learned_adjustments: ["Skip breakout entries when quoted spread exceeds 0.15%"],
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
  markdown:
    "Daily Review: 2 taken trades, 2 winners, 14 skipped wide-spread alerts, exact net profit ₹7,767.00.",
  hallucination_guard_passed: true,
};

const DEFAULT_SUMMARY: JournalAnalyticsSummaryApi = {
  period: "monthly",
  calendar: "fy",
  mode: "PAPER",
  trade_count: 34,
  win_count: 23,
  loss_count: 11,
  win_rate_bps: 6_764,
  gross_pnl_paise: 692_000,
  total_fees_paise: 13_700,
  total_slippage_paise: 11_300,
  net_pnl_paise: 678_300,
  profit_factor_bps: 24_100,
  max_drawdown_paise: 98_400,
  avg_entry_efficiency_bps: 8_100,
  avg_exit_efficiency_bps: 7_900,
  avg_conviction_bps: 8_340,
  cas_compliant_100pct: true,
  storage_footer: "Journal Rollups & Timing: < 20 MB/yr · Archive: ~15 GB/yr live",
  itemized_waterfall: [
    { label: "Gross", paise: 692_000 },
    { label: "Broker", paise: -1_200 },
    { label: "STT/CTT", paise: -6_900 },
    { label: "Exchange", paise: -2_100 },
    { label: "SEBI", paise: -200 },
    { label: "Stamp", paise: -1_400 },
    { label: "GST", paise: -1_900 },
    { label: "Slippage", paise: -11_300 },
    { label: "Net Profit", paise: 678_300 },
  ],
  broker_scorecards: [
    { broker: "Zerodha", segment: "Stocks (Same-Day)", live_funds_paise: 42_000_000, trades: 64, conviction_bps: 8_210, fees_paise: 1_248_000, slip_bps: 14, rate_limit: "1.8 / 10 ord/s", tax_bucket: "Speculative Business" },
    { broker: "Dhan", segment: "F&O (Same-Day)", live_funds_paise: 68_000_000, trades: 48, conviction_bps: 8_450, fees_paise: 2_491_000, slip_bps: 26, rate_limit: "2.1 / 10 ord/s", tax_bucket: "Non-Speculative F&O" },
    { broker: "Fyers", segment: "Commodities (Same-Day)", live_funds_paise: 31_000_000, trades: 32, conviction_bps: 8_090, fees_paise: 1_012_000, slip_bps: 29, rate_limit: "24% of 200/min cap", tax_bucket: "Non-Speculative Commodities" },
  ],
  symbol_breakdown: [
    { symbol: "NIFTY", broker: "Dhan", long_paise: 1_840_000, short_paise: 1_374_000, slip_bps: 21, short_margin: "SPAN+ELM (+2% expiry)", total_paise: 3_214_000 },
    { symbol: "RELIANCE", broker: "Zerodha", long_paise: 911_000, short_paise: 842_000, slip_bps: 13, short_margin: "max(VaR+ELM, 20%)", total_paise: 1_753_000 },
    { symbol: "CRUDEOILM", broker: "Fyers", long_paise: 842_000, short_paise: 618_000, slip_bps: 28, short_margin: "~31% energy margin", total_paise: 1_460_000 },
  ],
  mood_breakdown: [
    { mood: "Steady Uptrend", trades: 42, win_rate_bps: 7_400, net_paise: 48_210_000 },
    { mood: "Calm Range", trades: 61, win_rate_bps: 6_800, net_paise: 31_940_000 },
    { mood: "High Volatility Spike", trades: 11, win_rate_bps: 3_600, net_paise: -4_820_000 },
  ],
  monthly_matrix: [
    { month: "APR 26", net_paise: 3_420_000, win_rate_bps: 6_100, note: "STT 2026 start" },
    { month: "MAY 26", net_paise: 5_890_000, win_rate_bps: 6_600, note: "Steady trend" },
    { month: "JUN 26", net_paise: -1_460_000, win_rate_bps: 4_400, note: "Event swings" },
    { month: "JUL 26", net_paise: 6_240_000, win_rate_bps: 6_800, note: "Strong F&O" },
    { month: "DEC 26", net_paise: 678_300, win_rate_bps: 6_764, note: "Current month" },
  ],
};

const DEFAULT_LEAKS: JournalLeaksData = {
  timing_leaks_paise: 1_864_000,
  timing_leaks_count: 7,
  if_followed_plan_paise: 14_349_000,
  slippage_spikes_count: 1,
  max_statement_diff_paise: 450,
  open_mcx_count: 1,
  plan_bridge: [
    { label: "Actual Net Profit", paise: 12_485_000 },
    { label: "Fix Chased Entries (3 trades)", paise: 751_000 },
    { label: "Fix Early Exits (3 trades)", paise: 895_000 },
    { label: "Opening Limit Rule (1 trade)", paise: 218_000 },
    { label: "Plan-Disciplined Net Profit", paise: 14_349_000 },
  ],
  statement_diffs: [
    {
      broker: "Zerodha",
      symbol: "RELIANCE",
      trade_id: "TF-2041",
      truefill_net_paise: 784_000,
      broker_note_net_paise: 783_550,
      diff_paise: 450,
      likely_cause: "Rounding difference in Stamp Duty & GST on split partial fills",
    },
  ],
  exceptions: [
    {
      kind: "CHASED_ENTRY",
      title: "Chased Entry Leak — BANKNIFTY 52200 PE",
      score: "52 / 100",
      delta_paise: -492_000,
      detail: "Filled 4 min 15 sec after breakout signal when option premium was +14.8% higher.",
    },
    {
      kind: "PREMATURE_EXIT",
      title: "Premature Exit Leak — BANKNIFTY 52200 PE",
      score: "38 / 100",
      delta_paise: -895_000,
      detail: "Exited early before trailing stop was touched. Holding +15 min captured extra profit.",
    },
    {
      kind: "SLIPPAGE_SPIKE",
      title: "Slippage Spike Alert — NIFTY 24500 CE",
      score: "2.4× Expected",
      delta_paise: -218_000,
      detail: "Opening-minute fill crossed wider book; switch to protective limit orders.",
    },
  ],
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
              style={{
                fill: c.stopped_out
                  ? LOSS_COLOR
                  : c.delta_paise >= 0
                    ? PROFIT_COLOR
                    : MUTED_COLOR,
              }}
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
  liveMode = false,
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
  const emptyWaterfall: AttributionWaterfallData = {
    base_signal_paise: 0,
    regime_routing_paise: 0,
    ml_entry_exit_paise: 0,
    position_mgmt_paise: 0,
    l5_slippage_paise: 0,
    statutory_charges_paise: 0,
    net_pnl_paise: 0,
    discrepancy_paise: 0,
  };
  const emptySummary: JournalAnalyticsSummaryApi = {
    period: "monthly",
    calendar: "fy",
    mode: "PAPER",
    trade_count: 0,
    win_count: 0,
    loss_count: 0,
    win_rate_bps: 0,
    gross_pnl_paise: 0,
    total_fees_paise: 0,
    total_slippage_paise: 0,
    net_pnl_paise: 0,
    profit_factor_bps: 0,
    max_drawdown_paise: 0,
    avg_entry_efficiency_bps: 0,
    avg_exit_efficiency_bps: 0,
    avg_conviction_bps: 0,
    cas_compliant_100pct: true,
    storage_footer: "Journal Rollups & Timing: < 20 MB/yr · Archive: ~15 GB/yr live",
    itemized_waterfall: [],
    broker_scorecards: [],
    symbol_breakdown: [],
    mood_breakdown: [],
    monthly_matrix: [],
  };
  const emptyLeaks: JournalLeaksData = {
    timing_leaks_paise: 0,
    timing_leaks_count: 0,
    if_followed_plan_paise: 0,
    slippage_spikes_count: 0,
    max_statement_diff_paise: 0,
    open_mcx_count: 0,
    plan_bridge: [],
    statement_diffs: [],
    exceptions: [],
  };
  const effectiveWaterfall =
    liveMode && initialWaterfall === DEFAULT_WATERFALL ? emptyWaterfall : initialWaterfall;
  const effectiveGhostTicks =
    liveMode && initialGhostTicks === DEFAULT_GHOST ? [] : initialGhostTicks;
  const effectiveAltActions =
    liveMode && initialAltActions === DEFAULT_ALTS ? [] : initialAltActions;
  const effectiveNeighbors =
    liveMode && initialNeighbors === DEFAULT_NEIGHBORS ? [] : initialNeighbors;
  const effectiveEntryCurve =
    liveMode && initialEntryCurve === DEFAULT_ENTRY_CURVE ? [] : initialEntryCurve;
  const effectiveExitCurve =
    liveMode && initialExitCurve === DEFAULT_EXIT_CURVE ? [] : initialExitCurve;
  const [decisions, setDecisions] = useState<DecisionBlotterItem[]>(
    liveMode && initialDecisions === DEFAULT_DECISIONS ? [] : initialDecisions,
  );
  const [rollups, setRollups] = useState<JournalRollupItem[]>(
    liveMode && initialRollups === DEFAULT_ROLLUPS ? [] : initialRollups,
  );
  const [calendarDays, setCalendarDays] = useState<CalendarDayItem[]>(
    liveMode && initialCalendarDays === DEFAULT_CALENDAR ? [] : initialCalendarDays,
  );
  const [models, setModels] = useState<ModelMatrixItem[]>(
    liveMode && initialModelComparison === DEFAULT_MODELS ? [] : initialModelComparison,
  );
  const [strategies, setStrategies] = useState<StrategyMatrixItem[]>(
    liveMode && initialStrategyComparison === DEFAULT_STRATS ? [] : initialStrategyComparison,
  );
  const [rlEvolution, setRlEvolution] = useState<RlEvolutionItem[]>(
    liveMode && initialRlEvolution === DEFAULT_RL ? [] : initialRlEvolution,
  );
  const [postMortem, setPostMortem] = useState(initialPostMortem);
  const [summary, setSummary] = useState<JournalAnalyticsSummaryApi>(
    liveMode ? emptySummary : DEFAULT_SUMMARY,
  );
  const [leaks, setLeaks] = useState<JournalLeaksData>(liveMode ? emptyLeaks : DEFAULT_LEAKS);
  const [loading, setLoading] = useState(false);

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
  const [exportOpen, setExportOpen] = useState(false);
  const [lastExportSha, setLastExportSha] = useState<string | null>(null);
  const [lastExportUrl, setLastExportUrl] = useState<string | null>(null);
  const [diffTradeId, setDiffTradeId] = useState<string | null>(null);

  useEffect(() => {
    if (!liveMode) return;
    let active = true;
    setLoading(true);
    Promise.allSettled([
      ledgerListDecisions({ limit: 50 }),
      journalGetRollups({ period, calendar: calendarMode, group_by: groupBy }),
      journalGetCalendar(),
      journalGetAnalyticsSummary({ period, calendar: calendarMode }),
      journalGetLeaksAndReconciliation(),
      journalGetModelComparisons(),
      journalGetStrategyComparisons(),
      journalGetRlEvolution(),
      ledgerGetLatestPostmortem(),
    ]).then((res) => {
      if (!active) return;
      if (res[0].status === "fulfilled" && res[0].value.items.length > 0) {
        const items = res[0].value.items;
        setDecisions(items);
        setSelectedId((prev) => prev || items[0].decision_id);
      }
      if (res[1].status === "fulfilled" && res[1].value.rows.length > 0) {
        setRollups(res[1].value.rows);
      }
      if (res[2].status === "fulfilled" && res[2].value.days.length > 0) {
        setCalendarDays(res[2].value.days);
      }
      if (res[3].status === "fulfilled") setSummary(res[3].value);
      if (res[4].status === "fulfilled") setLeaks(res[4].value);
      if (res[5].status === "fulfilled" && res[5].value.rows.length > 0) {
        setModels(res[5].value.rows);
      }
      if (res[6].status === "fulfilled" && res[6].value.rows.length > 0) {
        setStrategies(res[6].value.rows);
      }
      if (res[7].status === "fulfilled" && res[7].value.snapshots.length > 0) {
        setRlEvolution(res[7].value.snapshots);
      }
      if (res[8].status === "fulfilled") setPostMortem(res[8].value);
      setLoading(false);
    });
    return () => {
      active = false;
    };
  }, [liveMode, period, calendarMode, groupBy]);

  useEffect(() => {
    if (!playing || effectiveGhostTicks.length <= 1) return;
    const id = window.setInterval(() => {
      setScrubIndex((cur) => {
        if (cur + 1 >= effectiveGhostTicks.length) {
          setPlaying(false);
          return cur;
        }
        return cur + 1;
      });
    }, 900);
    return () => window.clearInterval(id);
  }, [playing, effectiveGhostTicks.length]);

  const visibleDecisions = decisions.filter((d) =>
    filterTaken === "ALL" ? true : filterTaken === "TAKEN" ? d.taken : !d.taken,
  );
  const activeTick = effectiveGhostTicks[scrubIndex] ?? effectiveGhostTicks[0];
  const activeDiff = leaks.statement_diffs.find((d) => d.trade_id === diffTradeId) ?? null;

  const handleReplayKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (e.key === " ") {
      e.preventDefault();
      setPlaying((p) => !p);
    } else if (e.key === "ArrowRight") {
      e.preventDefault();
      setScrubIndex((i) => Math.min(Math.max(0, effectiveGhostTicks.length - 1), i + 1));
    } else if (e.key === "ArrowLeft") {
      e.preventDefault();
      setScrubIndex((i) => Math.max(0, i - 1));
    }
  };

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    const tags = tagDraft
      .split(",")
      .map((s) => s.trim())
      .filter(Boolean);
    onSaveTags?.(selectedId, tags, noteDraft);
    if (liveMode && selectedId) {
      try {
        await ledgerPatchDecisionTags(selectedId, {
          operator_tags: tags,
          operator_notes: noteDraft,
        });
      } catch {
        onNotify?.("Could not save tags right now. Please try again.");
        return;
      }
    }
    onNotify?.("Saved trade tags and review notes (financial ledger amounts stay immutable).");
  };

  const handleExport = async (fmt: "CSV" | "NDJSON" | "PARQUET") => {
    onExport?.(fmt);
    onNotify?.(`Started ${fmt} journal export.`);
    if (liveMode) {
      try {
        const res = await ledgerCreateExport({ format: fmt, mode_filter: "ALL" });
        setLastExportSha(res.sha256_hex);
        setLastExportUrl(res.download_url ?? `/api/v1/ledger/exports/${res.export_id}/download`);
      } catch {
        onNotify?.(`Could not create ${fmt} export right now.`);
      }
    }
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
            <Button key={fmt} size="sm" variant="outline" onClick={() => void handleExport(fmt)}>
              <Download className="h-3.5 w-3.5" /> Export {fmt}
            </Button>
          ))}
          <Button size="sm" variant="secondary" onClick={() => setExportOpen(true)}>
            Export Checksum
          </Button>
        </div>
      </div>

      {loading && <JournalStatesGallery state="loading" />}

      {/* KPI Strip (08.1) */}
      <JournalKpiStrip
        netPnlPaise={summary.net_pnl_paise}
        winRateBps={summary.win_rate_bps}
        profitFactorBps={summary.profit_factor_bps}
        maxDrawdownPaise={summary.max_drawdown_paise}
        tradeCount={summary.trade_count}
        winCount={summary.win_count}
        lossCount={summary.loss_count}
        avgEntryEffBps={summary.avg_entry_efficiency_bps}
        avgExitEffBps={summary.avg_exit_efficiency_bps}
        totalFeesPaise={summary.total_fees_paise}
        casCompliant={summary.cas_compliant_100pct}
      />

      {/* Responsive Mobile Feed (08.16, 08.17, 19.6, 19.8) */}
      <JournalResponsiveViews
        netPnlPaise={summary.net_pnl_paise}
        winRateBps={summary.win_rate_bps}
        tradeCount={summary.trade_count}
        feesPaise={summary.total_fees_paise}
        decisions={visibleDecisions}
        brokers={summary.broker_scorecards}
      />

      {/* Period, Calendar (FY vs Cal), and Group Switchers */}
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
                {rollups.map((r) => (
                  <TableRow key={`${r.period_key}-${r.group_by_val}`}>
                    <TableCell className="font-mono text-xs">{r.period_key}</TableCell>
                    <TableCell className="font-medium">{humanBroker(r.group_by_val)}</TableCell>
                    <TableCell className="font-mono text-xs">
                      {r.trade_count} · {formatBpsPct(r.win_rate_bps)}
                    </TableCell>
                    <TableCell className="font-mono text-xs">
                      {formatPaiseInr(r.total_fees_paise)} / {formatPaiseInr(r.total_slippage_paise)}
                    </TableCell>
                    <TableCell
                      className="text-right font-mono font-semibold"
                      style={{ color: pnlColor(r.net_pnl_paise) }}
                    >
                      {formatPaiseInr(r.net_pnl_paise)}
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>

            <JournalCalendarHeatmap
              days={calendarDays}
              selectedDate={selectedDate}
              onSelectDate={setSelectedDate}
            />
          </div>
        </CardContent>
      </Card>

      {/* Period & Group Matrix Views (08.5–08.10, 08.15) */}
      <JournalPeriodViews
        period={period}
        calendarMode={calendarMode}
        rollups={rollups}
        monthlyMatrix={summary.monthly_matrix}
        itemizedWaterfall={summary.itemized_waterfall}
        storageFooter={summary.storage_footer}
      />

      <JournalGroupViews
        brokers={summary.broker_scorecards}
        symbols={summary.symbol_breakdown}
        moods={summary.mood_breakdown}
        strategies={strategies}
      />

      {/* Leaks, Exceptions & Reconciliation (08.2) */}
      <JournalLeaksAndReconcile
        data={leaks}
        onResync={() => {
          if (liveMode) {
            void journalResyncReconciliation().then(() =>
              onNotify?.("Re-checked broker contract notes."),
            );
          } else {
            onNotify?.("Re-checked broker contract notes.");
          }
        }}
        onInspectDiff={(id) => setDiffTradeId(id)}
      />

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
                    {d.instrument_id} · {humanStrategy(d.strategy_id)}
                  </div>
                  <div className="text-xs text-muted-foreground">
                    {d.taken
                      ? `Taken (${d.mode})`
                      : `Skipped ×${d.skip_count}: ${humanSkipReason(d.block_reason)}`}
                  </div>
                </div>
                <span className="font-mono font-semibold" style={{ color: pnlColor(d.net_pnl_paise) }}>
                  {formatPaiseInr(d.net_pnl_paise)}
                </span>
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
                  Simulated P&amp;L: {formatPaiseInr(activeTick?.ghost_pnl_paise ?? 0)}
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
                    setScrubIndex((i) => Math.min(Math.max(0, effectiveGhostTicks.length - 1), i + 1))
                  }
                >
                  <ChevronRight className="h-4 w-4" />
                </Button>
                <span className="text-xs text-muted-foreground">
                  Step {effectiveGhostTicks.length === 0 ? 0 : scrubIndex + 1} / {effectiveGhostTicks.length}
                </span>
              </div>
            </div>

            <div className="grid gap-2 sm:grid-cols-2">
              {effectiveAltActions.map((alt) => (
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

      {/* Skipped Signals Counterfactuals & Speed-Controlled Replay (08.11, 08.14) */}
      <JournalSkippedAndReplay
        skippedSummary={{
          losses_dodged_paise: 1_840_000,
          dodged_spread_paise: 960_000,
          winners_missed_paise: -810_000,
          manual_skips_paise: -570_000,
          net_filter_value_paise: 1_420_000,
        }}
        skippedCount={decisions.filter((d) => !d.taken).reduce((acc, d) => acc + d.skip_count, 0) || 14}
        ticks={effectiveGhostTicks}
      />

      {/* Entry/Exit Timing SVG Curves + Execution Efficiency Quadrant */}
      <div className="grid gap-6 lg:grid-cols-3">
        <TimingSvgCurve title="Entry Timing Counterfactual (-15m to +15m)" points={effectiveEntryCurve} />
        <TimingSvgCurve title="Risk-Bounded Exit Timing (-15m to EOD)" points={effectiveExitCurve} />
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
              <circle cx={effX} cy={effY} r="6" style={{ fill: PROFIT_COLOR }} />
              <text x="150" y="34" fontSize="9" fill="currentColor">Optimal</text>
            </svg>
          </CardContent>
        </Card>
      </div>

      {/* Zero-Paise Waterfall + Grounded Post-Mortem + Operator Tags */}
      <div className="grid gap-6 lg:grid-cols-2">
        <WaterfallChart waterfall={effectiveWaterfall} />

        <div className="space-y-4">
          <Card>
            <CardHeader>
              <div className="flex items-center justify-between gap-2">
                <CardTitle>Daily &amp; Weekly Verified Review</CardTitle>
                <Badge variant={postMortem.hallucination_guard_passed ? "success" : "warning"}>
                  <ShieldCheck className="mr-1 h-3.5 w-3.5" />
                  {postMortem.hallucination_guard_passed
                    ? "Verified Facts Shield"
                    : "Verified Template Summary"}
                </Badge>
              </div>
              <CardDescription>
                {humanCadence(postMortem.cadence)} · {postMortem.window_label}
              </CardDescription>
            </CardHeader>
            <CardContent className="text-sm">{postMortem.markdown}</CardContent>
          </Card>

          <Card>
            <CardHeader className="pb-2">
              <CardTitle className="flex items-center gap-2 text-sm">
                <Tag className="h-4 w-4" />
                Journal Tags &amp; Review Notes
              </CardTitle>
            </CardHeader>
            <CardContent>
              <form onSubmit={(e) => void handleSave(e)} className="space-y-2.5">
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

      {/* Model vs Rules-Only & Learning Timeline (08.12, 08.13) */}
      <JournalModelAndRlViews models={models} rlSnapshots={rlEvolution} />

      <SimilarSetupsPanel
        activeHeaderMode="PAPER"
        winRateBps={10_000}
        medianNetPaise={312_000}
        queryLatencyMs={2}
        neighbors={effectiveNeighbors}
        onSelectNeighbor={(id) => {
          setSelectedId(id);
          onNotify?.(`Loaded similar setup ${id.slice(0, 8)} for comparison.`);
        }}
      />

      {/* Overlays (08.4) */}
      <ContractNoteDiffModal
        open={Boolean(activeDiff)}
        tradeId={activeDiff?.trade_id ?? null}
        broker={activeDiff?.broker ?? ""}
        truefillNetPaise={activeDiff?.truefill_net_paise ?? 0}
        brokerNoteNetPaise={activeDiff?.broker_note_net_paise ?? 0}
        likelyCause={activeDiff?.likely_cause ?? ""}
        onClose={() => setDiffTradeId(null)}
      />
      <JournalExportModal
        open={exportOpen}
        lastSha256={lastExportSha}
        lastDownloadUrl={lastExportUrl}
        onExport={(fmt) => void handleExport(fmt)}
        onClose={() => setExportOpen(false)}
      />
    </div>
  );
}

