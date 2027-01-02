import { useCallback, useEffect, useMemo, useState } from "react";
import {
  Ban,
  HardDrive,
  Lock,
  Pin,
  PinOff,
  Play,
  RefreshCw,
  SlidersHorizontal,
} from "lucide-react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Progress } from "@/components/ui/progress";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import {
  api,
  formatBpsPct,
  type ScreenerExcludedRespDto,
  type ScreenerFnoHistoryRespDto,
  type ScreenerMemberDto,
  type ScreenerQueuedSwapDto,
  type ScreenerScoresDto,
  type ScreenerTierBudgetsDto,
  type ScreenerUniverseDto,
  type UpdateWeightsRequest,
} from "@/lib/api";
import {
  QualityScoreBar,
  SelectionFunnelSvg,
  StorageBudgetBarSvg,
  TwelveMonthWinBars,
  formatBytesCompact,
  formatPaiseInr,
} from "./screener/SymbolPickerCharts";
import {
  BackupsDrawer,
  ExcludeLockGuardModal,
  PinTotpModal,
  WeightsEditorDrawer,
} from "./screener/SymbolPickerModals";
import {
  DiskBudgetTab,
  ExcludedBansTab,
  FnoHistoryTab,
  ReviewWarningsTab,
} from "./screener/SymbolPickerTabs";

type ActiveTab = "picks" | "warnings" | "excluded" | "history" | "disk";

export interface ScreenerUniverseProps {
  initialUniverse?: ScreenerUniverseDto;
  initialScores?: ScreenerScoresDto;
  initialExcluded?: ScreenerExcludedRespDto | null;
  initialFnoHistory?: ScreenerFnoHistoryRespDto | null;
  initialTierBudgets?: ScreenerTierBudgetsDto | null;
  initialTab?: ActiveTab;
  onError?: (msg: string) => void;
  onNotify?: (msg: string) => void;
}

function pinLabel(reason: string): string {
  switch (reason) {
    case "OPEN_POS":
      return "Open Position";
    case "LIVE_CERT":
      return "Live Certified";
    case "SHADOW_SLOT":
      return "Shadow Test";
    case "OPERATOR_PIN":
      return "Pinned by You";
    default:
      return "Auto-Ranked";
  }
}

function tierDisplayName(tier: string): string {
  switch (tier) {
    case "TIER_A_FULL_L5":
      return "Tier A · Full 5-Level";
    case "TIER_B_1S_L1":
      return "Tier B · 1s Top-of-Book";
    case "TIER_C_1M_BARS":
      return "Tier C · 1-Min Bars";
    default:
      return tier;
  }
}

function pctBar(used: number, cap: number): number {
  if (cap <= 0) return 0;
  return Math.min(100, Math.floor((used * 100) / cap));
}

export function ScreenerUniverse({
  initialUniverse,
  initialScores,
  initialExcluded = null,
  initialFnoHistory = null,
  initialTierBudgets = null,
  initialTab = "picks",
  onError,
  onNotify,
}: ScreenerUniverseProps) {
  const [universe, setUniverse] = useState<ScreenerUniverseDto | null>(initialUniverse ?? null);
  const [scores, setScores] = useState<ScreenerScoresDto | null>(initialScores ?? null);
  const [excluded, setExcluded] = useState<ScreenerExcludedRespDto | null>(initialExcluded);
  const [fnoHistory, setFnoHistory] = useState<ScreenerFnoHistoryRespDto | null>(initialFnoHistory);
  const [tierBudgets, setTierBudgets] = useState<ScreenerTierBudgetsDto | null>(initialTierBudgets);
  const [tab, setTab] = useState<ActiveTab>(initialTab);
  const [brokerFilter, setBrokerFilter] = useState<string>("all");
  const [search, setSearch] = useState("");
  const [showSevenFactors, setShowSevenFactors] = useState(false);

  const [loading, setLoading] = useState(false);
  const [running, setRunning] = useState(false);
  const [localError, setLocalError] = useState<string | null>(null);

  const [pinModal, setPinModal] = useState<{ member: ScreenerMemberDto; mode: "pin" | "unpin" } | null>(null);
  const [excludeModal, setExcludeModal] = useState<ScreenerMemberDto | null>(null);
  const [weightsOpen, setWeightsOpen] = useState(false);
  const [backupsOpen, setBackupsOpen] = useState(false);
  const [modalBusy, setModalBusy] = useState(false);
  const [modalError, setModalError] = useState<string | null>(null);

  const loadData = useCallback(async () => {
    setLoading(true);
    setLocalError(null);
    try {
      const [uRes, sRes] = await Promise.all([api.screenerUniverse(), api.screenerScores()]);
      setUniverse(uRes);
      setScores(sRes);
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Could not load symbol picker";
      setLocalError(msg);
      onError?.(msg);
    } finally {
      setLoading(false);
    }
  }, [onError]);

  const loadSecondaryTab = useCallback(async (nextTab: ActiveTab) => {
    try {
      if (nextTab === "excluded" && !excluded) {
        setExcluded(await api.screenerExcluded());
      } else if (nextTab === "history" && !fnoHistory) {
        setFnoHistory(await api.screenerFnoHistory());
      } else if (nextTab === "disk" && !tierBudgets) {
        setTierBudgets(await api.screenerTierBudgets());
      }
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Could not load tab details";
      setLocalError(msg);
      onError?.(msg);
    }
  }, [excluded, fnoHistory, tierBudgets, onError]);

  useEffect(() => {
    if (initialUniverse === undefined) {
      void loadData();
    }
  }, [initialUniverse, loadData]);

  useEffect(() => {
    if (initialUniverse === undefined) {
      void loadSecondaryTab(tab);
    }
  }, [tab, initialUniverse, loadSecondaryTab]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setPinModal(null);
        setExcludeModal(null);
        setWeightsOpen(false);
        setBackupsOpen(false);
        setModalError(null);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const scoreByKey = useMemo(() => {
    const map = new Map<number, ScreenerScoresDto["scores"][number]>();
    for (const row of scores?.scores ?? []) {
      map.set(row.instrument_key, row);
    }
    return map;
  }, [scores]);

  const filteredMembers = useMemo(() => {
    const q = search.trim().toLowerCase();
    return (universe?.members ?? []).filter((m) => {
      if (brokerFilter !== "all" && !m.broker_segment.toLowerCase().includes(brokerFilter)) {
        return false;
      }
      if (!q) return true;
      return (
        m.canonical_id.toLowerCase().includes(q) ||
        (m.symbol_short ?? "").toLowerCase().includes(q) ||
        m.broker_segment.toLowerCase().includes(q)
      );
    });
  }, [universe, brokerFilter, search]);

  const handleRerun = async (runKind?: string) => {
    setRunning(true);
    setLocalError(null);
    try {
      const ack = await api.triggerScreenerRun(
        runKind ? { run_kind: runKind, target_tier_b_cap: 20 } : undefined,
      );
      onNotify?.(
        runKind === "EMERGENCY_DISK_SQUEEZE"
          ? `Disk squeeze complete: ${ack.tier_b_used} backups retained (Tier A untouched).`
          : `Symbol ranking refreshed across ${ack.evaluated_symbols} symbols.`,
      );
      await loadData();
      if (tierBudgets) setTierBudgets(await api.screenerTierBudgets());
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Symbol ranking rerun failed";
      setLocalError(msg);
      onError?.(msg);
    } finally {
      setRunning(false);
    }
  };

  const handlePinConfirm = async (totpCode: string, note: string, queueAfterExit: boolean) => {
    if (!pinModal) return;
    setModalBusy(true);
    setModalError(null);
    try {
      if (pinModal.mode === "pin") {
        await api.pinScreenerSymbol(pinModal.member.canonical_id, note, totpCode);
        onNotify?.(`Pinned ${pinModal.member.symbol_short ?? pinModal.member.canonical_id} into Tier A.`);
      } else {
        await api.unpinScreenerSymbol(pinModal.member.instrument_key, totpCode, queueAfterExit);
        onNotify?.(
          queueAfterExit
            ? `Queued automatic unpin for ${pinModal.member.symbol_short ?? pinModal.member.canonical_id} after trade closes.`
            : `Removed personal pin from ${pinModal.member.symbol_short ?? pinModal.member.canonical_id}.`,
        );
      }
      setPinModal(null);
      await loadData();
    } catch (err) {
      setModalError(err instanceof Error ? err.message : "Pin update failed");
    } finally {
      setModalBusy(false);
    }
  };

  const handleExcludeConfirm = async (reason: string, queueAfterExit: boolean) => {
    if (!excludeModal) return;
    setModalBusy(true);
    setModalError(null);
    try {
      await api.excludeScreenerSymbol(excludeModal.canonical_id, reason, queueAfterExit);
      onNotify?.(
        queueAfterExit
          ? `Queued ${excludeModal.symbol_short ?? excludeModal.canonical_id} for exclusion after trade closes.`
          : `Excluded ${excludeModal.symbol_short ?? excludeModal.canonical_id} from active ranking.`,
      );
      setExcludeModal(null);
      await loadData();
      setExcluded(await api.screenerExcluded());
    } catch (err) {
      setModalError(err instanceof Error ? err.message : "Could not exclude symbol");
    } finally {
      setModalBusy(false);
    }
  };

  const handleSaveWeights = async (weights: UpdateWeightsRequest, totpCode: string) => {
    setModalBusy(true);
    setModalError(null);
    try {
      await api.updateScreenerWeights(weights, totpCode);
      onNotify?.("Scoring weights updated and rankings recalculated.");
      setWeightsOpen(false);
      await loadData();
    } catch (err) {
      setModalError(err instanceof Error ? err.message : "Could not update weights");
    } finally {
      setModalBusy(false);
    }
  };

  const handleSwapDecision = async (
    swap: ScreenerQueuedSwapDto,
    decision: "APPROVE_FOR_SATURDAY" | "KEEP_INCUMBENT",
  ) => {
    const code = window.prompt("Enter 6-digit phone code to confirm swap decision:") ?? "";
    if (!/^\d{6}$/.test(code)) return;
    try {
      await api.decideScreenerSwap(swap.swap_id, decision, code);
      onNotify?.(`Recorded decision for ${swap.out_symbol_short} → ${swap.in_symbol_short}.`);
      await loadData();
    } catch (err) {
      setLocalError(err instanceof Error ? err.message : "Swap decision failed");
    }
  };

  const handleClearManualExclude = async (item: ScreenerExcludedRespDto["items"][number]) => {
    if (!item.canonical_id) return;
    try {
      await api.clearScreenerExclude(item.canonical_id);
      onNotify?.(`Restored ${item.symbol} back into scoring candidates.`);
      setExcluded(await api.screenerExcluded());
      await loadData();
    } catch (err) {
      setLocalError(err instanceof Error ? err.message : "Could not restore symbol");
    }
  };

  const hasMembers = (universe?.members ?? []).length > 0;
  const brokerCards = universe?.broker_cards ?? [];

  return (
    <div className="space-y-5" data-testid="symbol-picker-root">
      {/* Header */}
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h2 className="text-lg font-semibold tracking-tight">Symbol Picker</h2>
          <p className="text-sm text-muted-foreground">
            Active market-data rankings across Dhan F&amp;O, Zerodha Equities, and Fyers MCX. Open
            positions stay locked until flat.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Button variant="outline" size="sm" onClick={() => setBackupsOpen(true)} disabled={!hasMembers}>
            View 30 Backups
          </Button>
          <Button
            variant="outline"
            size="sm"
            onClick={() => {
              setModalError(null);
              setWeightsOpen(true);
            }}
            disabled={!universe?.weights}
          >
            <SlidersHorizontal className="h-3.5 w-3.5" />
            Edit Weights
          </Button>
          <Button variant="outline" size="sm" onClick={() => void loadData()} disabled={loading}>
            <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
            Refresh
          </Button>
          <Button size="sm" onClick={() => void handleRerun()} disabled={running}>
            <Play className="h-3.5 w-3.5" />
            {running ? "Scoring..." : "Run Ranking Now"}
          </Button>
        </div>
      </div>

      {localError && (
        <Alert variant="destructive" data-testid="symbol-picker-error">
          <AlertTitle>Symbol Picker Notice</AlertTitle>
          <AlertDescription className="flex items-center justify-between gap-2">
            <span>{localError}</span>
            <Button size="sm" variant="outline" onClick={() => void loadData()}>
              Retry
            </Button>
          </AlertDescription>
        </Alert>
      )}

      {/* Navigation Tabs (Paper 12.1, 12.2, 12.5, 12.6, 12.7) */}
      <div className="flex flex-wrap gap-1.5 border-b border-border pb-2" role="tablist" aria-label="Symbol Picker views">
        {(
          [
            ["picks", "Top Picks"],
            ["warnings", "Review Warnings"],
            ["excluded", "Excluded & Bans"],
            ["history", "5-Yr F&O History"],
            ["disk", "Pin/Exclude & Disk"],
          ] as const
        ).map(([id, label]) => (
          <Button
            key={id}
            role="tab"
            aria-selected={tab === id}
            variant={tab === id ? "default" : "ghost"}
            size="sm"
            onClick={() => setTab(id)}
          >
            {id === "excluded" && <Ban className="h-3.5 w-3.5" />}
            {id === "disk" && <HardDrive className="h-3.5 w-3.5" />}
            {label}
          </Button>
        ))}
      </div>

      {/* Empty / First-time / Loading state (Paper 12.3) */}
      {!universe && !loading && !localError && (
        <Card data-testid="symbol-picker-empty">
          <CardHeader>
            <CardTitle className="text-base">No Universe Snapshot Yet</CardTitle>
            <CardDescription>
              Run your first automatic ranking to populate Tier A (12 full-depth symbols) and Tier B
              (30 watchlist backups).
            </CardDescription>
          </CardHeader>
          <CardContent>
            <Button size="sm" onClick={() => void handleRerun()}>
              <Play className="h-3.5 w-3.5" /> Run First Ranking
            </Button>
          </CardContent>
        </Card>
      )}

      {universe && tab === "picks" && (
        <>
          {/* Mobile Watchlist View (Paper 12.8, < 768px) */}
          <div className="space-y-3 md:hidden" data-testid="symbol-picker-mobile">
            <div className="flex items-center justify-between">
              <span className="text-sm font-semibold text-foreground">Top Watchlist</span>
              <Badge variant="secondary">
                {universe.tier_a_used + universe.tier_b_used} Active
              </Badge>
            </div>
            <div className="space-y-2 rounded-xl border border-border bg-card p-3">
              {filteredMembers.slice(0, 12).map((m, idx) => (
                <div key={m.instrument_key} className="flex items-center justify-between gap-2 text-xs">
                  <span className="font-medium text-foreground">
                    #{m.rank ?? idx + 1} {m.symbol_short ?? m.canonical_id} ·{" "}
                    {formatBpsPct(m.composite_score_bps)}
                  </span>
                  <Badge variant={m.system_protected ? "secondary" : "outline"}>
                    {m.system_protected ? "Open Lock" : m.pin_reason === "OPERATOR_PIN" ? "Pinned" : "Tier-A"}
                  </Badge>
                </div>
              ))}
            </div>
          </div>

          {/* Tablet Ranks & Locks View (Paper 12.9, 768px–1023px) */}
          <div className="hidden gap-3 md:grid md:grid-cols-2 lg:hidden" data-testid="symbol-picker-tablet">
            <Card>
              <CardHeader className="pb-2">
                <CardTitle className="text-sm">Top Ranked Per Broker</CardTitle>
                <CardDescription>Integer quality score across all 3 brokers</CardDescription>
              </CardHeader>
              <CardContent className="space-y-2 text-xs font-mono">
                {brokerCards.map((b) => (
                  <div key={b.broker_key} className="flex justify-between gap-2">
                    <span>{b.display_name}</span>
                    <span className="text-emerald-400">{b.top_picks_count} picks</span>
                  </div>
                ))}
              </CardContent>
            </Card>
            <Card>
              <CardHeader className="pb-2">
                <CardTitle className="text-sm">Auto-Excluded &amp; Ban Guard</CardTitle>
                <CardDescription>Exchange PCA, T2T, and F&amp;O ban list</CardDescription>
              </CardHeader>
              <CardContent className="flex items-center justify-between text-xs">
                <span>{universe.funnel?.excluded_count ?? 0} symbols blocked automatically</span>
                <Button size="sm" variant="outline" onClick={() => setTab("excluded")}>
                  View List
                </Button>
              </CardContent>
            </Card>
          </div>

          {/* Desktop Tier Budget Cards (Paper 12.1) */}
          <div className="grid gap-4 md:grid-cols-3">
            <Card>
              <CardHeader className="pb-2">
                <CardDescription>Tier A · Full 5-Level Depth</CardDescription>
                <CardTitle className="text-xl tabular-nums">
                  {universe.tier_a_used} / {universe.tier_a_cap}
                </CardTitle>
              </CardHeader>
              <CardContent>
                <Progress
                  value={pctBar(universe.tier_a_used, universe.tier_a_cap)}
                  aria-label="Tier A budget usage"
                />
              </CardContent>
            </Card>
            <Card>
              <CardHeader className="pb-2">
                <CardDescription>Tier B · 1-Second Top-of-Book</CardDescription>
                <CardTitle className="text-xl tabular-nums">
                  {universe.tier_b_used} / {universe.tier_b_cap}
                </CardTitle>
              </CardHeader>
              <CardContent>
                <Progress
                  value={pctBar(universe.tier_b_used, universe.tier_b_cap)}
                  aria-label="Tier B budget usage"
                />
              </CardContent>
            </Card>
            <Card>
              <CardHeader className="pb-2">
                <CardDescription>Tier C · 1-Minute Bars</CardDescription>
                <CardTitle className="text-xl tabular-nums">
                  {universe.tier_c_used} / {universe.tier_c_cap}
                </CardTitle>
              </CardHeader>
              <CardContent>
                <Progress
                  value={pctBar(universe.tier_c_used, universe.tier_c_cap)}
                  aria-label="Tier C budget usage"
                />
              </CardContent>
            </Card>
          </div>

          {/* Broker Cards + Funnel + Storage Budget (Paper 12.1) */}
          {(brokerCards.length > 0 || universe.funnel || universe.storage_budget) && (
            <div className="grid gap-4 lg:grid-cols-2">
              {universe.funnel && <SelectionFunnelSvg funnel={universe.funnel} />}
              {universe.storage_budget && <StorageBudgetBarSvg budget={universe.storage_budget} />}
            </div>
          )}

          {brokerCards.length > 0 && (
            <div className="grid gap-3 md:grid-cols-3">
              {brokerCards.map((card) => (
                <Card key={card.broker_key}>
                  <CardHeader className="pb-2">
                    <div className="flex items-center justify-between">
                      <CardTitle className="text-sm">{card.display_name}</CardTitle>
                      <Badge variant={card.can_fund ? "secondary" : "destructive"}>
                        {card.top_picks_count} picks
                      </Badge>
                    </div>
                    <CardDescription className="text-xs">{card.description}</CardDescription>
                  </CardHeader>
                  <CardContent className="flex items-center justify-between text-xs font-mono">
                    <span>Cash: {formatPaiseInr(card.available_cash_paise)}</span>
                    <span>{formatBytesCompact(card.daily_data_bytes)}/day</span>
                  </CardContent>
                </Card>
              ))}
            </div>
          )}

          {/* Filter & Factor Toggle Toolbar */}
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap items-center gap-2">
              <input
                type="search"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="Filter symbols..."
                aria-label="Filter symbols"
                className="h-8 rounded-md border border-border bg-background px-3 text-xs text-foreground"
              />
              {(
                [
                  ["all", "All Brokers"],
                  ["dhan", "Dhan F&O"],
                  ["zerodha", "Zerodha EQ"],
                  ["fyers", "Fyers MCX"],
                ] as const
              ).map(([key, label]) => (
                <Button
                  key={key}
                  size="sm"
                  variant={brokerFilter === key ? "default" : "outline"}
                  onClick={() => setBrokerFilter(key)}
                >
                  {label}
                </Button>
              ))}
            </div>
            <Button
              size="sm"
              variant="outline"
              onClick={() => setShowSevenFactors((v) => !v)}
            >
              {showSevenFactors ? "Show 4-Pillar Summary" : "Show 7-Factor Breakdown"}
            </Button>
          </div>

          {/* Active Universe Table */}
          <Card>
            <CardHeader>
              <CardTitle className="text-base">Active Universe Members &amp; Pin Protection</CardTitle>
              <CardDescription>
                Symbols locked by an open position, active live certificate, or shadow slot cannot
                be removed until those positions close.
              </CardDescription>
            </CardHeader>
            <CardContent>
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead>Symbol</TableHead>
                    <TableHead>Broker Feed</TableHead>
                    <TableHead>Tier</TableHead>
                    <TableHead className="text-right">Score</TableHead>
                    <TableHead>Quality Breakdown</TableHead>
                    <TableHead>12-Mo</TableHead>
                    <TableHead className="text-right">Dwell</TableHead>
                    <TableHead>Pin Status</TableHead>
                    <TableHead className="text-right">Controls</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {filteredMembers.map((m) => {
                    const isOperatorPin = m.pin_reason === "OPERATOR_PIN";
                    const scoreRow = scoreByKey.get(m.instrument_key);
                    return (
                      <TableRow key={m.instrument_key} data-pin-reason={m.pin_reason}>
                        <TableCell>
                          <div className="font-mono text-xs font-medium">{m.canonical_id}</div>
                          {m.pending_demotion && (
                            <span className="text-[10px] text-amber-400">Queued after exit</span>
                          )}
                        </TableCell>
                        <TableCell className="text-xs">{m.broker_segment}</TableCell>
                        <TableCell>
                          <Badge variant={m.tier === "TIER_A_FULL_L5" ? "default" : "secondary"}>
                            {tierDisplayName(m.tier)}
                          </Badge>
                        </TableCell>
                        <TableCell className="text-right font-mono tabular-nums">
                          {formatBpsPct(m.composite_score_bps)}
                        </TableCell>
                        <TableCell className="min-w-[180px]">
                          <QualityScoreBar
                            pillars={m.four_pillar_bps ?? scoreRow?.four_pillar_bps}
                            factors={scoreRow?.factors}
                            showSevenFactors={showSevenFactors}
                          />
                        </TableCell>
                        <TableCell>
                          <TwelveMonthWinBars history={m.monthly_win_history} />
                        </TableCell>
                        <TableCell className="text-right font-mono text-xs tabular-nums">
                          {m.dwell_days}d
                        </TableCell>
                        <TableCell>
                          <Badge variant={m.system_protected ? "secondary" : "outline"}>
                            {m.system_protected && <Lock className="mr-1 h-3 w-3" />}
                            {pinLabel(m.pin_reason)}
                          </Badge>
                        </TableCell>
                        <TableCell className="text-right">
                          <div className="inline-flex items-center justify-end gap-1">
                            {m.system_protected ? (
                              <span className="inline-flex items-center gap-1 rounded border border-border px-2 py-1 text-[11px] text-muted-foreground">
                                <Lock className="h-3 w-3" /> System Locked
                              </span>
                            ) : (
                              <Button
                                size="sm"
                                variant={isOperatorPin ? "outline" : "secondary"}
                                onClick={() => {
                                  setModalError(null);
                                  setPinModal({ member: m, mode: isOperatorPin ? "unpin" : "pin" });
                                }}
                              >
                                {isOperatorPin ? (
                                  <>
                                    <PinOff className="h-3 w-3" /> Unpin
                                  </>
                                ) : (
                                  <>
                                    <Pin className="h-3 w-3" /> Pin
                                  </>
                                )}
                              </Button>
                            )}
                            <Button
                              size="sm"
                              variant="ghost"
                              onClick={() => {
                                setModalError(null);
                                setExcludeModal(m);
                              }}
                              aria-label={`Exclude ${m.symbol_short ?? m.canonical_id}`}
                            >
                              <Ban className="h-3 w-3" />
                            </Button>
                          </div>
                        </TableCell>
                      </TableRow>
                    );
                  })}
                </TableBody>
              </Table>
            </CardContent>
          </Card>

          {/* 7-Factor Raw Integer BPS Scoreboard */}
          {scores && scores.scores.length > 0 && (
            <Card>
              <CardHeader>
                <CardTitle className="text-base">7-Factor Score Breakdown (Integer bps)</CardTitle>
                <CardDescription>
                  Deterministic integer scoring (`0–10000` bps) with zero floating-point rounding.
                </CardDescription>
              </CardHeader>
              <CardContent>
                <Table>
                  <TableHeader>
                    <TableRow>
                      <TableHead>Symbol</TableHead>
                      <TableHead className="text-right">Turnover</TableHead>
                      <TableHead className="text-right">Spread</TableHead>
                      <TableHead className="text-right">Depth</TableHead>
                      <TableHead className="text-right">Volatility</TableHead>
                      <TableHead className="text-right">OI Density</TableHead>
                      <TableHead className="text-right">Margin</TableHead>
                      <TableHead className="text-right">Edge Probe</TableHead>
                    </TableRow>
                  </TableHeader>
                  <TableBody>
                    {scores.scores.slice(0, 12).map((row) => (
                      <TableRow key={row.instrument_key}>
                        <TableCell className="font-mono text-xs font-medium">
                          {row.canonical_id}
                        </TableCell>
                        <TableCell className="text-right font-mono text-xs tabular-nums">
                          {row.factors.liquidity_turnover_bps}
                        </TableCell>
                        <TableCell className="text-right font-mono text-xs tabular-nums">
                          {row.factors.spread_tightness_bps}
                        </TableCell>
                        <TableCell className="text-right font-mono text-xs tabular-nums">
                          {row.factors.top5_depth_resilience_bps}
                        </TableCell>
                        <TableCell className="text-right font-mono text-xs tabular-nums">
                          {row.factors.realized_vol_range_bps}
                        </TableCell>
                        <TableCell className="text-right font-mono text-xs tabular-nums">
                          {row.factors.option_oi_density_bps}
                        </TableCell>
                        <TableCell className="text-right font-mono text-xs tabular-nums">
                          {row.factors.margin_efficiency_bps}
                        </TableCell>
                        <TableCell className="text-right font-mono text-xs tabular-nums">
                          {row.factors.edge_probe_bps}
                        </TableCell>
                      </TableRow>
                    ))}
                  </TableBody>
                </Table>
              </CardContent>
            </Card>
          )}
        </>
      )}

      {universe && tab === "warnings" && (
        <ReviewWarningsTab
          universe={universe}
          onSwapDecision={(swap, decision) => void handleSwapDecision(swap, decision)}
          onSqueeze={() => void handleRerun("EMERGENCY_DISK_SQUEEZE")}
        />
      )}

      {tab === "excluded" && (
        <ExcludedBansTab
          data={excluded}
          onClearManual={(item) => void handleClearManualExclude(item)}
        />
      )}

      {tab === "history" && <FnoHistoryTab data={fnoHistory} />}

      {tab === "disk" && (
        <DiskBudgetTab
          budgets={tierBudgets}
          onOpenExclude={(canonicalId) => {
            const found = universe?.members.find((m) => m.canonical_id === canonicalId);
            if (found) {
              setModalError(null);
              setExcludeModal(found);
            }
          }}
        />
      )}

      {/* Modals & Drawers (Paper 12.4 & 12.7) */}
      {pinModal && (
        <PinTotpModal
          target={pinModal.member}
          mode={pinModal.mode}
          busy={modalBusy}
          error={modalError}
          onClose={() => setPinModal(null)}
          onConfirm={(code, note, queueAfterExit) => void handlePinConfirm(code, note, queueAfterExit)}
        />
      )}

      {excludeModal && (
        <ExcludeLockGuardModal
          target={excludeModal}
          busy={modalBusy}
          error={modalError}
          onClose={() => setExcludeModal(null)}
          onConfirm={(reason, queueAfterExit) => void handleExcludeConfirm(reason, queueAfterExit)}
        />
      )}

      {weightsOpen && universe?.weights && (
        <WeightsEditorDrawer
          current={universe.weights}
          busy={modalBusy}
          error={modalError}
          onClose={() => setWeightsOpen(false)}
          onSave={(w, code) => void handleSaveWeights(w, code)}
        />
      )}

      {backupsOpen && universe && (
        <BackupsDrawer members={universe.members} onClose={() => setBackupsOpen(false)} />
      )}
    </div>
  );
}
