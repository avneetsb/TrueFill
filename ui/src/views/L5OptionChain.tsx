import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  Activity,
  ChevronDown,
  ChevronRight,
  Layers,
  RefreshCw,
  SlidersHorizontal,
  WifiOff,
} from "lucide-react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { DealerHedgingBar } from "@/components/option-chain/DealerHedgingBar";
import { OptionChainKpiStrip } from "@/components/option-chain/OptionChainKpiStrip";
import {
  BackfillMissingStrikesModal,
  GreeksSettingsPanel,
  SnapshotVerifyPopup,
  UnderlyingSwitcherModal,
  WhatIfPayoffDrawer,
} from "@/components/option-chain/OptionChainModals";
import {
  DataCompletenessStrip,
  EdgeCaseWarningsView,
  ExpiryDayElmView,
  HistoricalRuleOverlayView,
  McxContractsView,
} from "@/components/option-chain/OptionChainSubViews";
import { PayoffCurveSvg } from "@/components/option-chain/PayoffCurveSvg";
import { StrikeDetailPanel } from "@/components/option-chain/StrikeDetailPanel";
import { ThetaDecaySvg } from "@/components/option-chain/ThetaDecaySvg";
import { VolatilitySmileSvg } from "@/components/option-chain/VolatilitySmileSvg";
import {
  api,
  formatBpsPct,
  formatIndianLakhsCr,
  formatPrice1e4,
  type ChainCatalogResponseDto,
  type OptionChainResponseDto,
  type OptionChainRowDto,
  type PayoffLegInputDto,
} from "@/lib/api";
import { ConflatedStreamClient, STREAM_STALE_MS } from "@/ws/ConflatedStreamClient";

export interface VirtualWindow {
  startIndex: number;
  endIndex: number;
  topSpacerPx: number;
  bottomSpacerPx: number;
}

/** Pure-React windowed row range calculation so 200+ strike ladders avoid DOM thrash. */
export function computeVirtualWindow(
  totalCount: number,
  rowHeightPx: number,
  viewportHeightPx: number,
  scrollTopPx: number,
  overscan = 6,
): VirtualWindow {
  if (totalCount <= 0) {
    return { startIndex: 0, endIndex: 0, topSpacerPx: 0, bottomSpacerPx: 0 };
  }
  const visibleRows = Math.max(1, Math.ceil(viewportHeightPx / rowHeightPx));
  const rawStart = Math.floor(scrollTopPx / rowHeightPx);
  const startIndex = Math.max(0, rawStart - overscan);
  const endIndex = Math.min(totalCount, rawStart + visibleRows + overscan);
  return {
    startIndex,
    endIndex,
    topSpacerPx: startIndex * rowHeightPx,
    bottomSpacerPx: Math.max(0, (totalCount - endIndex) * rowHeightPx),
  };
}

export type OptionChainViewMode =
  | "standard"
  | "payoff"
  | "warnings"
  | "expiry"
  | "mcx"
  | "history"
  | "empty";

export interface L5OptionChainProps {
  initialChain?: OptionChainResponseDto;
  onError?: (msg: string) => void;
  onOpenApprovals?: () => void;
  colorblind?: boolean;
  onToggleColorblind?: () => void;
  initialMode?: OptionChainViewMode;
  initialViewportHint?: "desktop" | "tablet" | "mobile";
  initialStaleAgeMs?: number;
  initialEmptyState?: boolean;
  initialDepthError?: boolean;
}

function provenanceLabel(code: string): string {
  switch (code) {
    case "LIVE_REAL":
      return "Live Feed";
    case "HIST_REAL":
      return "Historical";
    case "BACKFILL_SYNTH":
      return "Synthetic Fill";
    default:
      return code;
  }
}

function formatGreek1e4(raw: number): string {
  const val = BigInt(Math.trunc(raw));
  const neg = val < 0n;
  const abs = neg ? -val : val;
  const whole = abs / 10_000n;
  const frac = (abs % 10_000n).toString().padStart(4, "0");
  return `${neg ? "−" : ""}${whole.toString()}.${frac}`;
}

const ROW_HEIGHT_PX = 44;
const VIEWPORT_HEIGHT_PX = 520;

export function L5OptionChain({
  initialChain,
  onError,
  onOpenApprovals,
  colorblind: controlledColorblind,
  onToggleColorblind,
  initialMode = "standard",
  initialViewportHint = "desktop",
  initialStaleAgeMs = 0,
  initialEmptyState = false,
  initialDepthError = false,
}: L5OptionChainProps) {
  const [exchange, setExchange] = useState(initialChain?.exchange ?? "NSE");
  const [underlying, setUnderlying] = useState(initialChain?.underlying ?? "NIFTY");
  const [expiry, setExpiry] = useState(initialChain?.expiry ?? "2026-12-31");
  const [asOfDate, setAsOfDate] = useState("");
  const [chain, setChain] = useState<OptionChainResponseDto | null>(
    initialEmptyState ? null : (initialChain ?? null),
  );
  const [catalog, setCatalog] = useState<ChainCatalogResponseDto | null>(null);
  const [loading, setLoading] = useState(false);
  const [localError, setLocalError] = useState<string | null>(null);
  const [scrollTop, setScrollTop] = useState(0);
  const [expandedStrike, setExpandedStrike] = useState<number | null>(null);
  const [mode, setMode] = useState<OptionChainViewMode>(initialEmptyState ? "empty" : initialMode);
  const [wideMode, setWideMode] = useState(false);
  const [showGexBars, setShowGexBars] = useState(true);
  const [localColorblind, setLocalColorblind] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [switcherOpen, setSwitcherOpen] = useState(false);
  const [backfillOpen, setBackfillOpen] = useState(false);
  const [verifyOpen, setVerifyOpen] = useState(false);
  const [payoffDrawerOpen, setPayoffDrawerOpen] = useState(false);
  const [simLegs, setSimLegs] = useState<PayoffLegInputDto[]>([]);
  const [streamStale, setStreamStale] = useState(initialStaleAgeMs >= STREAM_STALE_MS);
  const [oiFlashStrikes, setOiFlashStrikes] = useState<Record<number, boolean>>({});
  const flashTimerRef = useRef<number | null>(null);

  const colorblind = controlledColorblind ?? localColorblind;
  const toggleColorblind = onToggleColorblind ?? (() => setLocalColorblind((c) => !c));

  const loadChain = useCallback(
    async (opts?: { simulateHoliday?: boolean; nextAsOf?: string }) => {
      setLoading(true);
      setLocalError(null);
      try {
        const res = await api.optionChain({
          exchange,
          underlying,
          expiry,
          strikesAroundAtm: 10,
          asOfDate: opts?.nextAsOf ?? (asOfDate || undefined),
          simulateHoliday: opts?.simulateHoliday,
        });
        setChain(res);
        // Trigger brief 350 ms highlight flash on OI spike rows
        const spikes: Record<number, boolean> = {};
        for (const r of res.rows) {
          if (r.call.is_oi_spike || r.put.is_oi_spike) {
            spikes[r.strike_1e4] = true;
          }
        }
        if (Object.keys(spikes).length > 0) {
          setOiFlashStrikes(spikes);
          if (flashTimerRef.current) window.clearTimeout(flashTimerRef.current);
          flashTimerRef.current = window.setTimeout(() => setOiFlashStrikes({}), 350);
        }
      } catch (err) {
        const msg = err instanceof Error ? err.message : "Could not load option chain";
        setLocalError(msg);
        onError?.(msg);
      } finally {
        setLoading(false);
      }
    },
    [exchange, underlying, expiry, asOfDate, onError],
  );

  useEffect(() => {
    if (!initialChain && !initialEmptyState) {
      void loadChain();
    }
    return () => {
      if (flashTimerRef.current) window.clearTimeout(flashTimerRef.current);
    };
  }, [initialChain, initialEmptyState, loadChain]);

  // Connect existing ConflatedStreamClient (150 ms server conflation, 3 s stale watchdog)
  useEffect(() => {
    if (initialChain || initialEmptyState) return;
    if (typeof WebSocket === "undefined") return;
    const client = new ConflatedStreamClient({
      topics: [`tf.ticks.l5.*`, `tf.greeks.*`, `tf.bars.*`],
      onStatus: (status) => {
        setStreamStale(status === "stale");
      },
      onResync: () => {
        void loadChain();
      },
    });
    client.start();
    return () => {
      client.stop();
    };
  }, [initialChain, initialEmptyState, loadChain]);

  const openSwitcher = async () => {
    setSwitcherOpen(true);
    if (!catalog) {
      try {
        const res = await api.optionChainCatalog();
        setCatalog(res);
      } catch {
        // Non-blocking fallback
      }
    }
  };

  const handleSimulateLeg = (optionType: "CE" | "PE", side: "BUY" | "SELL", strike1e4: number) => {
    setSimLegs((prev) => [
      ...prev.slice(0, 7),
      { option_type: optionType, side, strike_1e4: strike1e4, lots: 1 },
    ]);
    setPayoffDrawerOpen(true);
  };

  const rows: OptionChainRowDto[] = useMemo(() => chain?.rows ?? [], [chain]);
  const maxOi = useMemo(
    () => Math.max(1, ...rows.flatMap((r) => [r.call.oi, r.put.oi])),
    [rows],
  );
  const virtualWin = useMemo(
    () => computeVirtualWindow(rows.length, ROW_HEIGHT_PX, VIEWPORT_HEIGHT_PX, scrollTop, 6),
    [rows.length, scrollTop],
  );
  const visibleRows = rows.slice(virtualWin.startIndex, virtualWin.endIndex);
  const selectedRow = rows.find((r) => r.strike_1e4 === expandedStrike) ?? null;

  const isMobile = initialViewportHint === "mobile";
  const isTablet = initialViewportHint === "tablet";
  const callBarBg = colorblind ? "bg-sky-500/20" : "bg-emerald-500/20";
  const putBarBg = colorblind ? "bg-orange-500/20" : "bg-rose-500/20";
  const callLtpClass = colorblind ? "text-sky-300" : "text-emerald-300";
  const putLtpClass = colorblind ? "text-orange-300" : "text-rose-300";

  const snapshotHash = chain?.snapshot_hash ?? "0".repeat(64);
  const expiries = chain?.available_expiries ?? ["2026-12-31"];

  const tabItems: Array<{ id: OptionChainViewMode; label: string }> = [
    { id: "standard", label: "Chain Matrix" },
    { id: "payoff", label: "Payoff & Smile" },
    { id: "warnings", label: "Edge Cases" },
    { id: "expiry", label: "Expiry Day Rules" },
    { id: "mcx", label: "MCX Commodities" },
    { id: "history", label: "Rule History" },
  ];

  return (
    <div className="space-y-3" data-testid="option-chain-screen">
      {/* Top Header & Mode Switcher */}
      <Card className="border-slate-800 bg-slate-950/80">
        <CardHeader className="p-3 sm:p-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap items-center gap-2">
              <Layers className="h-5 w-5 text-indigo-400" />
              <CardTitle className="text-base sm:text-lg">
                Option Chain — {underlying}
              </CardTitle>
              <Badge variant="outline" className="font-mono text-[11px]">
                {exchange} · {expiry}
              </Badge>
              {chain?.rule_meta && (
                <Badge variant="outline" className="border-indigo-500/40 text-[11px] text-indigo-200">
                  Lot {chain.rule_meta.lot_size} · Intraday Only
                </Badge>
              )}
              {streamStale && (
                <Badge
                  data-testid="data-paused-badge"
                  className="bg-amber-600 text-[10px] font-semibold uppercase tracking-wide text-slate-950"
                >
                  <WifiOff className="mr-1 h-3 w-3" />
                  DATA PAUSED
                </Badge>
              )}
            </div>
            <div className="flex flex-wrap items-center gap-1.5">
              <Button type="button" size="sm" variant="outline" onClick={() => void openSwitcher()}>
                Switch Symbol
              </Button>
              <select
                aria-label="Select expiry date"
                value={expiry}
                onChange={(e) => setExpiry(e.target.value)}
                className="h-8 rounded border border-slate-700 bg-slate-900 px-2 font-mono text-xs text-slate-100"
              >
                {expiries.map((exp) => (
                  <option key={exp} value={exp}>
                    {exp}
                  </option>
                ))}
              </select>
              <Button
                type="button"
                size="sm"
                variant="outline"
                onClick={() => setSettingsOpen((o) => !o)}
              >
                <SlidersHorizontal className="mr-1 h-3.5 w-3.5" />
                Settings
              </Button>
              <Button
                type="button"
                size="sm"
                variant="outline"
                onClick={() => {
                  if (simLegs.length === 0 && chain) {
                    setSimLegs([
                      { option_type: "CE", side: "BUY", strike_1e4: chain.atm_strike_1e4, lots: 1 },
                    ]);
                  }
                  setPayoffDrawerOpen(true);
                }}
              >
                <Activity className="mr-1 h-3.5 w-3.5" />
                Payoff Simulator
              </Button>
              <Button type="button" size="sm" onClick={() => void loadChain()} disabled={loading}>
                <RefreshCw className={`mr-1 h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
                Refresh
              </Button>
            </div>
          </div>
          <CardDescription className="mt-1 text-xs text-slate-400">
            Read-only market analytics, server-computed Greeks, and expiry scenario previews. Automated playbooks execute intraday only.
          </CardDescription>
          <div className="mt-2 flex flex-wrap gap-1.5" role="tablist" aria-label="Option chain views">
            {tabItems.map((tab) => (
              <Button
                key={tab.id}
                type="button"
                role="tab"
                aria-selected={mode === tab.id}
                size="sm"
                variant={mode === tab.id ? "default" : "outline"}
                className="h-7 text-[11px]"
                onClick={() => setMode(tab.id)}
              >
                {tab.label}
              </Button>
            ))}
          </div>
        </CardHeader>
      </Card>

      <GreeksSettingsPanel
        open={settingsOpen}
        wideMode={wideMode}
        showGexBars={showGexBars}
        colorblind={colorblind}
        onToggleWideMode={() => setWideMode((w) => !w)}
        onToggleGexBars={() => setShowGexBars((g) => !g)}
        onToggleColorblind={toggleColorblind}
        onClose={() => setSettingsOpen(false)}
      />

      {streamStale && (
        <Alert className="border-amber-500/50 bg-amber-950/30 text-amber-100" data-testid="stale-banner">
          <WifiOff className="h-4 w-4 text-amber-300" />
          <AlertTitle className="text-xs font-semibold">Live feed paused</AlertTitle>
          <AlertDescription className="text-xs">
            No quote heartbeat received in over 3 seconds. Displaying the last verified snapshot.
          </AlertDescription>
        </Alert>
      )}

      {localError && (
        <Alert variant="destructive">
          <AlertTitle>Could not load option chain</AlertTitle>
          <AlertDescription className="flex items-center justify-between gap-2 text-xs">
            <span>{localError}</span>
            <Button type="button" size="sm" variant="outline" onClick={() => void loadChain()}>
              Retry
            </Button>
          </AlertDescription>
        </Alert>
      )}

      {chain?.completeness && (
        <DataCompletenessStrip
          completeness={chain.completeness}
          onVerifySnapshot={() => setVerifyOpen(true)}
          onOpenBackfill={() => setBackfillOpen(true)}
        />
      )}

      {chain?.kpis && (
        <OptionChainKpiStrip kpis={chain.kpis} stale={streamStale} colorblind={colorblind} />
      )}

      {mode === "empty" || (!loading && (!chain || chain.rows.length === 0)) ? (
        <Card className="border-slate-800 bg-slate-950/70" data-testid="empty-holiday-state">
          <CardContent className="flex flex-col items-center justify-center gap-3 p-10 text-center">
            <Layers className="h-8 w-8 text-slate-500" />
            <div className="text-sm font-medium text-slate-200">
              {chain?.rule_meta?.holiday_label ?? "No option chain quotes loaded for this session."}
            </div>
            <p className="max-w-md text-xs text-slate-400">
              Markets may be closed for an exchange holiday or awaiting historical backfill. Switch symbols or retry when the session opens.
            </p>
            <div className="flex gap-2">
              <Button type="button" size="sm" variant="outline" onClick={() => void loadChain()}>
                Retry Load
              </Button>
              <Button type="button" size="sm" variant="outline" onClick={() => setBackfillOpen(true)}>
                Fill Missing Strikes
              </Button>
            </div>
          </CardContent>
        </Card>
      ) : null}

      {mode === "warnings" && chain?.completeness && (
        <EdgeCaseWarningsView
          completeness={chain.completeness}
          holidays={chain.upcoming_holidays ?? []}
          stale={streamStale}
        />
      )}

      {mode === "expiry" && chain?.rule_meta && (
        <ExpiryDayElmView ruleMeta={chain.rule_meta} />
      )}

      {mode === "mcx" && (
        <McxContractsView
          contracts={chain?.mcx_contracts ?? []}
          mcxCloseIst={chain?.rule_meta?.mcx_close_ist ?? null}
        />
      )}

      {mode === "history" && (
        <HistoricalRuleOverlayView
          history={chain?.rule_history ?? []}
          activeAsOfDate={asOfDate || chain?.rule_meta?.as_of_date || ""}
          onSelectAsOfDate={(nextDate) => {
            setAsOfDate(nextDate);
            void loadChain({ nextAsOf: nextDate });
          }}
        />
      )}

      {chain && mode === "payoff" && (
        <div className={`grid gap-3 ${isTablet ? "grid-cols-1" : "lg:grid-cols-2"}`}>
          {chain.active_strategy_payoff && (
            <PayoffCurveSvg
              title={chain.active_strategy_payoff.strategy_label}
              subtitle="Defined-risk sample payoff preview (read-only simulation)"
              points={chain.active_strategy_payoff.points}
              spot1e4={chain.spot_1e4}
              maxProfitPaise={chain.active_strategy_payoff.max_profit_paise}
              maxLossPaise={chain.active_strategy_payoff.max_loss_paise}
              maxProfitUnlimited={chain.active_strategy_payoff.max_profit_unlimited}
              maxLossUnlimited={chain.active_strategy_payoff.max_loss_unlimited}
              breakevens1e4={chain.active_strategy_payoff.breakevens_1e4}
              colorblind={colorblind}
            />
          )}
          {chain.svi && (
            <VolatilitySmileSvg
              svi={chain.svi}
              showGexBars={showGexBars}
              colorblind={colorblind}
            />
          )}
          {chain.dealer_gex && (
            <div className={isTablet ? "" : "lg:col-span-2"}>
              <DealerHedgingBar gex={chain.dealer_gex} colorblind={colorblind} />
            </div>
          )}
          {chain.theta_decay_curve && chain.theta_decay_curve.length > 0 && (
            <div className={isTablet ? "" : "lg:col-span-2"}>
              <ThetaDecaySvg points={chain.theta_decay_curve} />
            </div>
          )}
        </div>
      )}

      {chain && rows.length > 0 && mode === "standard" && (
        <>
          {chain.dealer_gex && (
            <DealerHedgingBar gex={chain.dealer_gex} colorblind={colorblind} />
          )}

          {/* Compact Payoff + Smile row on desktop / tablet */}
          {!isMobile && (
            <div className="grid gap-3 lg:grid-cols-2">
              {chain.active_strategy_payoff && (
                <PayoffCurveSvg
                  title={chain.active_strategy_payoff.strategy_label}
                  points={chain.active_strategy_payoff.points}
                  spot1e4={chain.spot_1e4}
                  maxProfitPaise={chain.active_strategy_payoff.max_profit_paise}
                  maxLossPaise={chain.active_strategy_payoff.max_loss_paise}
                  breakevens1e4={chain.active_strategy_payoff.breakevens_1e4}
                  compact
                  colorblind={colorblind}
                />
              )}
              {chain.svi && (
                <VolatilitySmileSvg
                  svi={chain.svi}
                  showGexBars={showGexBars}
                  compact
                  colorblind={colorblind}
                />
              )}
            </div>
          )}

          {/* Virtualized Option Chain Matrix */}
          <Card className="border-slate-800 bg-slate-950/80">
            <CardContent className="p-0">
              <div
                className="overflow-x-auto overflow-y-auto"
                style={{ maxHeight: VIEWPORT_HEIGHT_PX }}
                onScroll={(e) => setScrollTop(e.currentTarget.scrollTop)}
              >
                <table className="w-full min-w-[680px] border-collapse text-xs">
                  <thead className="sticky top-0 z-10 border-b border-slate-800 bg-slate-900 text-[10px] uppercase tracking-wider text-slate-400">
                    <tr>
                      <th className="px-2 py-2 text-right">CE OI</th>
                      {wideMode && <th className="px-2 py-2 text-right">CE ΔOI</th>}
                      <th className="px-2 py-2 text-right">CE IV</th>
                      <th className="px-2 py-2 text-right">CE Delta</th>
                      {wideMode && <th className="px-2 py-2 text-right">CE Theta</th>}
                      <th className="px-2 py-2 text-right">CE LTP</th>
                      <th className="bg-slate-950 px-3 py-2 text-center text-slate-200">Strike</th>
                      <th className="px-2 py-2 text-left">PE LTP</th>
                      {wideMode && <th className="px-2 py-2 text-left">PE Theta</th>}
                      <th className="px-2 py-2 text-left">PE Delta</th>
                      <th className="px-2 py-2 text-left">PE IV</th>
                      {wideMode && <th className="px-2 py-2 text-left">PE ΔOI</th>}
                      <th className="px-2 py-2 text-left">PE OI</th>
                      <th className="px-2 py-2 text-right">Source</th>
                    </tr>
                  </thead>
                  <tbody>
                    {virtualWin.topSpacerPx > 0 && (
                      <tr style={{ height: virtualWin.topSpacerPx }}>
                        <td colSpan={wideMode ? 14 : 10} />
                      </tr>
                    )}
                    {visibleRows.map((row) => {
                      const isExpanded = expandedStrike === row.strike_1e4;
                      const callBarPct = Math.round((row.call.oi / maxOi) * 100);
                      const putBarPct = Math.round((row.put.oi / maxOi) * 100);
                      const flashClass = oiFlashStrikes[row.strike_1e4]
                        ? "ring-1 ring-inset ring-amber-400/50 transition-shadow"
                        : "";
                      return (
                        <tr
                          key={row.strike_1e4}
                          data-testid={`chain-row-${row.strike_1e4}`}
                          onClick={() =>
                            setExpandedStrike(isExpanded ? null : row.strike_1e4)
                          }
                          className={`h-[44px] cursor-pointer border-b border-slate-800/70 hover:bg-slate-900/70 ${
                            row.is_atm ? "bg-indigo-950/35" : ""
                          } ${flashClass}`}
                        >
                          <td className="relative px-2 py-1 text-right font-mono tabular-nums text-slate-300">
                            <span
                              className={`pointer-events-none absolute inset-y-1 right-0 ${callBarBg}`}
                              style={{ width: `${callBarPct}%` }}
                            />
                            <span className="relative">{formatIndianLakhsCr(row.call.oi)}</span>
                          </td>
                          {wideMode && (
                            <td className="px-2 py-1 text-right font-mono tabular-nums text-slate-400">
                              {formatIndianLakhsCr(row.call.oi_change ?? 0)}
                            </td>
                          )}
                          <td className="px-2 py-1 text-right font-mono tabular-nums text-slate-400">
                            {formatBpsPct(row.call.iv_bps)}
                          </td>
                          <td className="px-2 py-1 text-right font-mono tabular-nums text-slate-300">
                            {formatGreek1e4(row.call.delta_1e4)}
                          </td>
                          {wideMode && (
                            <td className="px-2 py-1 text-right font-mono tabular-nums text-amber-300">
                              {formatGreek1e4(row.call.theta_1e4)}
                            </td>
                          )}
                          <td className={`px-2 py-1 text-right font-mono font-medium tabular-nums ${callLtpClass}`}>
                            ₹{formatPrice1e4(row.call.ltp_1e4)}
                          </td>
                          <td className="bg-slate-950/90 px-3 py-1 text-center font-mono font-semibold tabular-nums text-slate-100">
                            <span className="inline-flex items-center gap-1">
                              {isExpanded ? (
                                <ChevronDown className="h-3.5 w-3.5 text-indigo-400" />
                              ) : (
                                <ChevronRight className="h-3.5 w-3.5 text-slate-500" />
                              )}
                              {formatPrice1e4(row.strike_1e4)}
                              {row.is_atm && (
                                <Badge className="ml-1 bg-indigo-600 px-1 py-0 text-[9px]">ATM</Badge>
                              )}
                            </span>
                          </td>
                          <td className={`px-2 py-1 text-left font-mono font-medium tabular-nums ${putLtpClass}`}>
                            ₹{formatPrice1e4(row.put.ltp_1e4)}
                          </td>
                          {wideMode && (
                            <td className="px-2 py-1 text-left font-mono tabular-nums text-amber-300">
                              {formatGreek1e4(row.put.theta_1e4)}
                            </td>
                          )}
                          <td className="px-2 py-1 text-left font-mono tabular-nums text-slate-300">
                            {formatGreek1e4(row.put.delta_1e4)}
                          </td>
                          <td className="px-2 py-1 text-left font-mono tabular-nums text-slate-400">
                            {formatBpsPct(row.put.iv_bps)}
                          </td>
                          {wideMode && (
                            <td className="px-2 py-1 text-left font-mono tabular-nums text-slate-400">
                              {formatIndianLakhsCr(row.put.oi_change ?? 0)}
                            </td>
                          )}
                          <td className="relative px-2 py-1 text-left font-mono tabular-nums text-slate-300">
                            <span
                              className={`pointer-events-none absolute inset-y-1 left-0 ${putBarBg}`}
                              style={{ width: `${putBarPct}%` }}
                            />
                            <span className="relative">{formatIndianLakhsCr(row.put.oi)}</span>
                          </td>
                          <td className="px-2 py-1 text-right">
                            <div className="flex items-center justify-end gap-1">
                              {(row.call.crossed_book || row.put.crossed_book) && (
                                <Badge variant="destructive" className="text-[10px]">
                                  Crossed Book
                                </Badge>
                              )}
                              <Badge variant="outline" className="text-[10px]">
                                {provenanceLabel(row.call.provenance)}
                              </Badge>
                            </div>
                          </td>
                        </tr>
                      );
                    })}
                    {virtualWin.bottomSpacerPx > 0 && (
                      <tr style={{ height: virtualWin.bottomSpacerPx }}>
                        <td colSpan={wideMode ? 14 : 10} />
                      </tr>
                    )}
                  </tbody>
                </table>
              </div>
            </CardContent>
          </Card>

          {selectedRow && (
            <StrikeDetailPanel
              row={selectedRow}
              mobileSheet={isMobile}
              initialDepthError={initialDepthError}
              colorblind={colorblind}
              onClose={() => setExpandedStrike(null)}
              onSimulateLeg={handleSimulateLeg}
            />
          )}

          {isMobile && chain.active_strategy_payoff && (
            <PayoffCurveSvg
              title={chain.active_strategy_payoff.strategy_label}
              points={chain.active_strategy_payoff.points}
              spot1e4={chain.spot_1e4}
              maxProfitPaise={chain.active_strategy_payoff.max_profit_paise}
              maxLossPaise={chain.active_strategy_payoff.max_loss_paise}
              compact
              colorblind={colorblind}
            />
          )}

          {chain.theta_decay_curve && chain.theta_decay_curve.length > 0 && !isMobile && (
            <ThetaDecaySvg points={chain.theta_decay_curve} />
          )}
        </>
      )}

      {/* Honest Single-Host Storage Footer */}
      <footer className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-slate-800/80 bg-slate-950/60 px-3 py-2 text-[11px] text-slate-400">
        <span>
          Storage budget: ~15 GB/yr live · ~29 GB 5-yr bootstrap · &lt;= 45 GB cap on 256 GB SSD
        </span>
        <span className="font-mono">
          {chain?.rule_meta?.fee_regime_label ?? "Budget 2026 STT (0.15% OPT / 0.05% FUT)"}
        </span>
      </footer>

      {/* Modals & Drawers */}
      <WhatIfPayoffDrawer
        open={payoffDrawerOpen}
        exchange={exchange}
        underlying={underlying}
        expiry={expiry}
        spot1e4={chain?.spot_1e4 ?? 0}
        initialLegs={simLegs}
        colorblind={colorblind}
        onClose={() => setPayoffDrawerOpen(false)}
        onOpenApprovals={onOpenApprovals}
      />
      <UnderlyingSwitcherModal
        open={switcherOpen}
        catalog={catalog}
        activeUnderlying={underlying}
        onSelect={(ex, sym, exp) => {
          setExchange(ex);
          setUnderlying(sym);
          setExpiry(exp);
          setAsOfDate("");
        }}
        onClose={() => setSwitcherOpen(false)}
      />
      <BackfillMissingStrikesModal
        open={backfillOpen}
        underlying={underlying}
        onClose={() => setBackfillOpen(false)}
      />
      <SnapshotVerifyPopup
        open={verifyOpen}
        snapshotHash={snapshotHash}
        onClose={() => setVerifyOpen(false)}
      />
    </div>
  );
}
