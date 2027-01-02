import { useCallback, useEffect, useState } from "react";
import { FlaskConical, Play, RefreshCw, ShieldCheck, SlidersHorizontal, Sparkles } from "lucide-react";
import {
  CoverageMatrixPanel,
  type CoverageCellItem,
  type MemoCacheStatsItem,
} from "@/components/strategy/CoverageMatrixPanel";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Skeleton } from "@/components/ui/skeleton";
import {
  fetchDiscoveryOverview,
  fetchTop20Queue,
  retryDiscoveryCampaign,
} from "@/lib/api";
import {
  FillCalibrationModal,
  RuleTreeDrawer,
  SendToPaperModal,
  StartRunModal,
} from "@/pages/strategy/DiscoveryModalsAndDrawers";
import { DiscoverySystemStatesPanel } from "@/pages/strategy/DiscoverySystemStatesPanel";
import { PaperReadyStrategySection } from "@/pages/strategy/PaperReadyStrategySection";
import { ScreeningFunnelAndCharts } from "@/pages/strategy/ScreeningFunnelAndCharts";
import { SixPillarMatrixPanel } from "@/pages/strategy/SixPillarMatrixPanel";
import { Top20ConvictionQueuePanel } from "@/pages/strategy/Top20ConvictionQueuePanel";
import { ZeroWinnersAndEdgeCasesPanel } from "@/pages/strategy/ZeroWinnersAndEdgeCasesPanel";
import type {
  DiscoveryOverviewResponse,
  DiscoveryWinnerCard,
  Top20QueueResponse,
} from "@/pages/strategy/types";

export type DiscoverySubTab =
  | "overview"
  | "top20"
  | "six-pillars"
  | "coverage"
  | "edge-cases"
  | "system";

export interface StrategyDiscoveryPageProps {
  liveMode?: boolean;
  colorblindPalette?: boolean;
  initialOverview?: DiscoveryOverviewResponse;
  initialTop20?: Top20QueueResponse;
  initialCoverageCells?: CoverageCellItem[];
  initialMemoStats?: MemoCacheStatsItem;
  onNotify?: (msg: string) => void;
}

const DEFAULT_MEMO_STATS: MemoCacheStatsItem = {
  used_gib_hundredths: 840,
  cap_gib_hundredths: 1_600,
  hit_rate_bps: 7_420,
  cached_entries: 18_420,
};

export function StrategyDiscoveryPage({
  liveMode = true,
  colorblindPalette = false,
  initialOverview,
  initialTop20,
  initialCoverageCells,
  initialMemoStats = DEFAULT_MEMO_STATS,
  onNotify,
}: StrategyDiscoveryPageProps) {
  const [subTab, setSubTab] = useState<DiscoverySubTab>("overview");
  const [overview, setOverview] = useState<DiscoveryOverviewResponse | null>(initialOverview ?? null);
  const [top20, setTop20] = useState<Top20QueueResponse | null>(initialTop20 ?? null);
  const [loading, setLoading] = useState<boolean>(liveMode && !initialOverview);
  const [error, setError] = useState<string | null>(null);
  const [retrying, setRetrying] = useState(false);

  const [startRunOpen, setStartRunOpen] = useState(false);
  const [calibrationOpen, setCalibrationOpen] = useState(false);
  const [paperTarget, setPaperTarget] = useState<DiscoveryWinnerCard | null>(null);
  const [drawerWinner, setDrawerWinner] = useState<DiscoveryWinnerCard | null>(null);

  const loadData = useCallback(async () => {
    if (!liveMode) return;
    setError(null);
    try {
      const [ov, t20] = await Promise.all([
        fetchDiscoveryOverview(),
        fetchTop20Queue().catch(() => null),
      ]);
      setOverview(ov);
      if (t20) setTop20(t20);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not load Strategy Discovery data.");
    } finally {
      setLoading(false);
    }
  }, [liveMode]);

  useEffect(() => {
    if (liveMode && !initialOverview) {
      void loadData();
    }
  }, [liveMode, initialOverview, loadData]);

  const handleResumeCheckpoint = async (campaignId: string) => {
    setRetrying(true);
    try {
      await retryDiscoveryCampaign(campaignId);
      onNotify?.("Discovery run resumed safely from the saved checkpoint.");
      await loadData();
    } catch (err) {
      onNotify?.(err instanceof Error ? err.message : "Could not resume checkpoint.");
    } finally {
      setRetrying(false);
    }
  };

  const coverageCells: CoverageCellItem[] =
    initialCoverageCells ??
    (overview?.coverage_cells.map((c, idx) => ({
      cell_id: `cov-${idx}`,
      underlying: c.segment_label,
      timeframe_sec: 300,
      strategy_family: c.family_label,
      feature_set_id: "Core Indicators",
      ml_model_family: "Rule Based",
      regime_profile_id: "All Regimes",
      pos_mgmt_family: "Intraday Only",
      status:
        c.status === "WINNER_FOUND" ||
        c.status === "EXPLORING" ||
        c.status === "EXHAUSTED_DEAD" ||
        c.status === "RETIRED_ONLY"
          ? c.status
          : "UNEXPLORED",
      trials_tested: c.trials,
      holdout_touches: c.status === "WINNER_FOUND" ? 1 : 0,
      best_dsr_bps: c.status === "WINNER_FOUND" ? 9_640 : 6_200,
    })) ??
      []);

  const subTabs: { id: DiscoverySubTab; label: string }[] = [
    { id: "overview", label: "Overview" },
    { id: "top20", label: "Top-20 Queue" },
    { id: "six-pillars", label: "6-Pillar Matrix" },
    { id: "coverage", label: "Coverage Map" },
    { id: "edge-cases", label: "Edge Cases" },
    { id: "system", label: "Setup & Recovery" },
  ];

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <div className="flex items-center gap-2">
            <FlaskConical className="h-5 w-5 text-primary" />
            <h2 className="text-xl font-semibold tracking-tight">Strategy Discovery</h2>
            <Badge variant="outline" className="text-[11px]">
              Paper-Only Lab
            </Badge>
          </div>
          <p className="text-sm text-muted-foreground mt-0.5">
            Overnight strategy testing, strict 6-stage safety gates, and broker-locked paper graduation.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <Button size="sm" variant="outline" onClick={() => setCalibrationOpen(true)}>
            <SlidersHorizontal className="h-3.5 w-3.5 mr-1" />
            Fill Calibration
          </Button>
          {liveMode ? (
            <Button size="sm" variant="outline" onClick={() => void loadData()}>
              <RefreshCw className="h-3.5 w-3.5 mr-1" />
              Refresh
            </Button>
          ) : null}
          <Button size="sm" onClick={() => setStartRunOpen(true)}>
            <Play className="h-3.5 w-3.5 mr-1" />
            Start Discovery Run
          </Button>
        </div>
      </div>

      {error ? (
        <div className="rounded-lg border border-rose-500/40 bg-rose-500/10 p-3 text-xs text-rose-300">
          {error}
        </div>
      ) : null}

      {loading ? (
        <div className="space-y-4">
          <div className="grid grid-cols-2 gap-3 lg:grid-cols-5">
            {[1, 2, 3, 4, 5].map((i) => (
              <Skeleton key={i} className="h-20 w-full rounded-lg" />
            ))}
          </div>
          <Skeleton className="h-44 w-full rounded-lg" />
          <Skeleton className="h-64 w-full rounded-lg" />
        </div>
      ) : overview ? (
        <>
          <div className="grid grid-cols-2 gap-3 lg:grid-cols-5">
            <Card>
              <CardContent className="p-3.5">
                <div className="text-[11px] text-muted-foreground">Ideas Tested</div>
                <div className="text-2xl font-semibold tabular-nums mt-0.5">
                  {overview.total_tested.toLocaleString("en-IN")}
                </div>
                <div className="text-[11px] text-muted-foreground mt-0.5">
                  {overview.failed_count.toLocaleString("en-IN")} filtered safely
                </div>
              </CardContent>
            </Card>
            <Card>
              <CardContent className="p-3.5">
                <div className="text-[11px] text-muted-foreground">Passed All 6 Checks</div>
                <div
                  className={`text-2xl font-semibold tabular-nums mt-0.5 ${
                    colorblindPalette ? "text-sky-400" : "text-emerald-400"
                  }`}
                >
                  {overview.passed_all_6}
                </div>
                <div className="text-[11px] text-muted-foreground mt-0.5">
                  1 winner per broker segment
                </div>
              </CardContent>
            </Card>
            <Card>
              <CardContent className="p-3.5">
                <div className="text-[11px] text-muted-foreground">Avg After-Cost Score</div>
                <div className="text-2xl font-semibold tabular-nums mt-0.5">
                  {(overview.avg_after_cost_sharpe_bps / 10_000).toFixed(2)}
                </div>
                <div className="text-[11px] text-muted-foreground mt-0.5">
                  Budget 2026 fees included
                </div>
              </CardContent>
            </Card>
            <Card>
              <CardContent className="p-3.5">
                <div className="text-[11px] text-muted-foreground">Paper Slots Used</div>
                <div className="text-2xl font-semibold tabular-nums mt-0.5">
                  {overview.active_shadow_slots} / {overview.max_shadow_slots}
                </div>
                <div className="text-[11px] text-muted-foreground mt-0.5">Zero live orders</div>
              </CardContent>
            </Card>
            <Card className="col-span-2 lg:col-span-1">
              <CardContent className="p-3.5">
                <div className="text-[11px] text-muted-foreground">Background Worker</div>
                <div className="text-sm font-semibold mt-1 leading-snug">
                  {overview.worker_status}
                </div>
                <div className="text-[11px] text-muted-foreground mt-0.5">
                  Total unique trials: {overview.global_unique_trials_n.toLocaleString("en-IN")}
                </div>
              </CardContent>
            </Card>
          </div>

          <div
            className="flex flex-wrap gap-1.5 border-b border-border pb-2 overflow-x-auto"
            role="tablist"
            aria-label="Strategy discovery sections"
          >
            {subTabs.map((t) => {
              const active = subTab === t.id;
              return (
                <button
                  key={t.id}
                  type="button"
                  role="tab"
                  aria-selected={active}
                  onClick={() => setSubTab(t.id)}
                  className={`rounded-md px-3 py-1.5 text-xs font-medium whitespace-nowrap transition ${
                    active
                      ? "bg-primary text-primary-foreground"
                      : "text-muted-foreground hover:bg-muted hover:text-foreground"
                  }`}
                >
                  {t.label}
                </button>
              );
            })}
          </div>

          {subTab === "overview" ? (
            <div className="space-y-5">
              <ScreeningFunnelAndCharts
                funnel={overview.funnel}
                scatterPoints={overview.scatter_points}
                coverageCells={overview.coverage_cells}
                colorblindPalette={colorblindPalette}
                onSelectStrategy={(sid) => {
                  const found = overview.winners.find((w) => w.strategy_id === sid);
                  if (found) setDrawerWinner(found);
                }}
                onOpenCoverageMap={() => setSubTab("coverage")}
              />
              <PaperReadyStrategySection
                winners={overview.winners}
                colorblindPalette={colorblindPalette}
                onSendToPaper={(w) => setPaperTarget(w)}
                onInspectRules={(w) => setDrawerWinner(w)}
              />
            </div>
          ) : null}

          {subTab === "top20" ? (
            <Top20ConvictionQueuePanel queue={top20} colorblindPalette={colorblindPalette} />
          ) : null}

          {subTab === "six-pillars" ? (
            <SixPillarMatrixPanel
              matrix={overview.six_pillar_matrix}
              colorblindPalette={colorblindPalette}
            />
          ) : null}

          {subTab === "coverage" ? (
            <CoverageMatrixPanel
              cells={coverageCells}
              cumulativeUniqueTrialsN={overview.global_unique_trials_n}
              memoStats={initialMemoStats}
              colorblindPalette={colorblindPalette}
            />
          ) : null}

          {subTab === "edge-cases" ? (
            <ZeroWinnersAndEdgeCasesPanel
              edgeCases={overview.edge_cases}
              onReviewCalibration={() => setCalibrationOpen(true)}
              onStartRelaxedRun={() => setStartRunOpen(true)}
            />
          ) : null}

          {subTab === "system" ? (
            <DiscoverySystemStatesPanel
              systemStates={overview.system_states}
              retrying={retrying}
              onResumeCheckpoint={(id) => void handleResumeCheckpoint(id)}
              onOpenStartRun={() => setStartRunOpen(true)}
            />
          ) : null}

          <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-border/60 bg-muted/20 px-3.5 py-2.5 text-xs text-muted-foreground">
            <span className="inline-flex items-center gap-1.5">
              <Sparkles className="h-3.5 w-3.5 text-primary" />
              Duplicate checks skipped:{" "}
              <strong className="text-foreground tabular-nums">
                {overview.duplicate_checks_skipped.toLocaleString("en-IN")}
              </strong>{" "}
              (saved ~{overview.compute_hours_saved} compute hours)
            </span>
            <span className="inline-flex items-center gap-1.5">
              <ShieldCheck className="h-3.5 w-3.5 text-emerald-400" />
              Intraday MIS only · Zero live orders placed from this screen
            </span>
          </div>
        </>
      ) : null}

      <StartRunModal
        open={startRunOpen}
        onClose={() => setStartRunOpen(false)}
        onSubmitted={(msg) => {
          onNotify?.(msg);
          void loadData();
        }}
      />
      <SendToPaperModal
        winner={paperTarget}
        onClose={() => setPaperTarget(null)}
        onConfirmed={(msg) => {
          onNotify?.(msg);
          void loadData();
        }}
      />
      <FillCalibrationModal
        open={calibrationOpen}
        onClose={() => setCalibrationOpen(false)}
        onUpdated={(msg) => {
          onNotify?.(msg);
          void loadData();
        }}
      />
      <RuleTreeDrawer winner={drawerWinner} onClose={() => setDrawerWinner(null)} />
    </div>
  );
}
