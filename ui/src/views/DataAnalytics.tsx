import { useCallback, useEffect, useRef, useState } from "react";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import {
  api,
  type AnalyticsExportReportDto,
  type AnalyticsGapDto,
  type AnalyticsWsEvent,
  type CoverageSummaryDto,
  type ExportAnalyticsReportOptions,
  type FeedQualityDto,
  type OptionChainHealthDto,
  type ReadinessGatesResponseDto,
  type RulesReadinessMatrixDto,
  type StorageHealthDto,
  type StorageTieringBreakdownDto,
  type WsLaneHealthRowDto,
} from "@/lib/api";
import { CoverageHeatmapAndMix } from "./data-analytics/CoverageHeatmapAndMix";
import { FiveYearRulesMatrixTab } from "./data-analytics/FiveYearRulesMatrixTab";
import { GapsAndBackfillSection } from "./data-analytics/GapsAndBackfillSection";
import { OptionChainStrikeGrid } from "./data-analytics/OptionChainStrikeGrid";
import { ReadinessGatesSection } from "./data-analytics/ReadinessGatesSection";
import {
  AnalyticsLoadingSkeleton,
  ErrorRecoveryCard,
  FirstTimeScanWizard,
  PartialArchiveBanner,
} from "./data-analytics/StateCatalogViews";
import {
  ExportReportModal,
  StorageBudgetSection,
  SymbolStorageAuditDrawer,
} from "./data-analytics/StorageAndExportModals";
import { WsLanesAndFeedQualityTab } from "./data-analytics/WsLanesAndFeedQualityTab";

export interface DataAnalyticsInitialData {
  readiness?: ReadinessGatesResponseDto;
  coverage?: CoverageSummaryDto;
  gaps?: AnalyticsGapDto[];
  optionHealth?: OptionChainHealthDto[];
  feedQuality?: FeedQualityDto[];
  storageHealth?: StorageHealthDto;
  wsLaneHealth?: WsLaneHealthRowDto[];
  tiering?: StorageTieringBreakdownDto;
  rulesMatrix?: RulesReadinessMatrixDto;
}

export interface DataAnalyticsProps {
  initialData?: DataAnalyticsInitialData;
  onError?: (msg: string) => void;
  onNotify?: (msg: string) => void;
}

export function DataAnalytics({ initialData, onError, onNotify }: DataAnalyticsProps) {
  const [tab, setTab] = useState("overview");
  const [readiness, setReadiness] = useState<ReadinessGatesResponseDto | null>(
    initialData?.readiness ?? null,
  );
  const [coverage, setCoverage] = useState<CoverageSummaryDto | null>(
    initialData?.coverage ?? null,
  );
  const [gaps, setGaps] = useState<AnalyticsGapDto[]>(initialData?.gaps ?? []);
  const [optionHealth, setOptionHealth] = useState<OptionChainHealthDto[]>(
    initialData?.optionHealth ?? [],
  );
  const [feedQuality, setFeedQuality] = useState<FeedQualityDto[]>(
    initialData?.feedQuality ?? [],
  );
  const [storageHealth, setStorageHealth] = useState<StorageHealthDto | null>(
    initialData?.storageHealth ?? null,
  );
  const [wsLaneHealth, setWsLaneHealth] = useState<WsLaneHealthRowDto[]>(
    initialData?.wsLaneHealth ?? [],
  );
  const [tiering, setTiering] = useState<StorageTieringBreakdownDto | null>(
    initialData?.tiering ?? null,
  );
  const [rulesMatrix, setRulesMatrix] = useState<RulesReadinessMatrixDto | null>(
    initialData?.rulesMatrix ?? null,
  );

  const [loading, setLoading] = useState(false);
  const [recomputing, setRecomputing] = useState(false);
  const [scanning, setScanning] = useState(false);
  const [rebalancing, setRebalancing] = useState(false);
  const [busyGapId, setBusyGapId] = useState<string | null>(null);
  const [busyAll, setBusyAll] = useState(false);
  const [exportOpen, setExportOpen] = useState(false);
  const [exporting, setExporting] = useState(false);
  const [lastReport, setLastReport] = useState<AnalyticsExportReportDto | null>(null);
  const [symbolAuditOpen, setSymbolAuditOpen] = useState(false);
  const [localError, setLocalError] = useState<string | null>(null);
  const [liveConnected, setLiveConnected] = useState(false);
  const wsRef = useRef<WebSocket | null>(null);

  const loadAll = useCallback(async () => {
    setLoading(true);
    setLocalError(null);
    try {
      const [rRes, cRes, gRes, oRes, fRes, sRes, wRes, tRes, mRes] = await Promise.all([
        api.analyticsReadiness(),
        api.analyticsCoverageSummary(),
        api.analyticsGaps(),
        api.analyticsOptionChainHealth(),
        api.analyticsFeedQuality(),
        api.analyticsStorageHealth(),
        api.analyticsWsLaneHealth(),
        api.storageTieringBreakdown(),
        api.analyticsRulesReadinessMatrix(),
      ]);
      setReadiness(rRes);
      setCoverage(cRes);
      setGaps(gRes);
      setOptionHealth(oRes);
      setFeedQuality(fRes);
      setStorageHealth(sRes);
      setWsLaneHealth(wRes);
      setTiering(tRes);
      setRulesMatrix(mRes);
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Could not load data analytics";
      setLocalError(msg);
      onError?.(msg);
    } finally {
      setLoading(false);
    }
  }, [onError]);

  useEffect(() => {
    if (!initialData) {
      void loadAll();
    }
  }, [initialData, loadAll]);

  // Live readiness & backfill WebSocket subscription (progressive enhancement).
  useEffect(() => {
    if (typeof window === "undefined" || typeof WebSocket === "undefined" || initialData) {
      return;
    }
    const proto = window.location.protocol === "https:" ? "wss:" : "ws:";
    const url = `${proto}//${window.location.host}/ws/v1/analytics/readiness`;
    let active = true;
    try {
      const ws = new WebSocket(url);
      wsRef.current = ws;
      ws.onopen = () => {
        if (active) setLiveConnected(true);
      };
      ws.onclose = () => {
        if (active) setLiveConnected(false);
      };
      ws.onerror = () => {
        if (active) setLiveConnected(false);
      };
      ws.onmessage = (evt) => {
        try {
          const parsed = JSON.parse(String(evt.data)) as AnalyticsWsEvent;
          if (
            (parsed.event_type === "READINESS_SNAPSHOT" || parsed.event_type === "READINESS_UPDATED") &&
            parsed.payload &&
            Array.isArray((parsed.payload as { stages?: unknown[] }).stages)
          ) {
            setReadiness(parsed.payload as unknown as ReadinessGatesResponseDto);
          } else if (parsed.event_type === "BACKFILL_PROGRESS" || parsed.event_type === "SCAN_COMPLETED") {
            void loadAll();
          }
        } catch {
          // Ignore malformed WS frame safely.
        }
      };
    } catch {
      setLiveConnected(false);
    }
    return () => {
      active = false;
      wsRef.current?.close();
      wsRef.current = null;
    };
  }, [initialData, loadAll]);

  const handleRecompute = async () => {
    setRecomputing(true);
    try {
      const updated = await api.recomputeAnalyticsReadiness();
      setReadiness(updated);
      onNotify?.("Readiness gates recomputed");
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Could not recompute readiness";
      setLocalError(msg);
      onError?.(msg);
    } finally {
      setRecomputing(false);
    }
  };

  const handleScan = async () => {
    setScanning(true);
    try {
      const ack = await api.analyticsScan();
      onNotify?.(`Archive scan finished (${ack.scan_state.toLowerCase()})`);
      await loadAll();
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Could not scan archive";
      setLocalError(msg);
      onError?.(msg);
    } finally {
      setScanning(false);
    }
  };

  const handleRestoreIntegrity = async () => {
    setScanning(true);
    try {
      const res = await api.analyticsIntegrityRestore();
      setReadiness(res.readiness);
      onNotify?.(res.message);
      await loadAll();
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Could not restore archive integrity";
      setLocalError(msg);
      onError?.(msg);
    } finally {
      setScanning(false);
    }
  };

  const handleBackfillGap = async (gapId: string) => {
    setBusyGapId(gapId);
    try {
      const ack = await api.triggerGapBackfill(gapId);
      setGaps((prev) =>
        prev.map((g) => (g.gap_id === gapId ? { ...g, status: ack.status, progress_pct: 25 } : g)),
      );
      onNotify?.("Historical backfill queued on background lane");
      const r = await api.analyticsReadiness();
      setReadiness(r);
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Could not start backfill";
      setLocalError(msg);
      onError?.(msg);
    } finally {
      setBusyGapId(null);
    }
  };

  const handleBackfillAll = async () => {
    setBusyAll(true);
    try {
      const res = await api.analyticsBackfillAll();
      onNotify?.(`Queued ${res.queued_count} missing-data backfill job(s)`);
      await loadAll();
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Could not queue backfills";
      setLocalError(msg);
      onError?.(msg);
    } finally {
      setBusyAll(false);
    }
  };

  const handleRebalanceFyers = async (tier: "STANDARD" | "PRIME") => {
    setRebalancing(true);
    try {
      await api.rebalanceBrokerWsLanes(tier);
      const updated = await api.analyticsWsLaneHealth();
      setWsLaneHealth(updated);
      onNotify?.(`Live quote lanes rebalanced for Fyers ${tier}`);
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Could not rebalance quote lanes";
      setLocalError(msg);
      onError?.(msg);
    } finally {
      setRebalancing(false);
    }
  };

  const handleExport = async (opts: ExportAnalyticsReportOptions) => {
    setExporting(true);
    try {
      const report = await api.exportAnalyticsReport(opts);
      setLastReport(report);
      onNotify?.(`Exported ${report.filename}`);
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Could not export report";
      setLocalError(msg);
      onError?.(msg);
    } finally {
      setExporting(false);
    }
  };

  const openGapCount = gaps.filter((g) => !g.holiday_exempt && g.status === "OPEN").length;
  const corruptFiles = coverage?.last_scan_corrupt_files ?? 0;
  const checkedPct = Math.round((coverage?.checked_pct_bps ?? 10_000) / 100);

  if (loading && !readiness && !coverage) {
    return <AnalyticsLoadingSkeleton />;
  }

  return (
    <div className="space-y-4" data-testid="data-analytics-view">
      {/* Unscanned First-Time Wizard (13.3) */}
      {coverage?.scan_state === "UNSCANNED" && (
        <FirstTimeScanWizard scanning={scanning} onStartScan={() => void handleScan()} />
      )}

      {/* Partial Archive Check Progress Banner (13.3) */}
      {checkedPct < 100 && coverage?.scan_state !== "UNSCANNED" && (
        <PartialArchiveBanner
          checkedPct={checkedPct}
          detail="Live quotes continue flowing safely while historical archive headers finish verifying."
        />
      )}

      {/* Error Recovery or Tamper Block Card (13.2 / 13.3) */}
      {(localError || corruptFiles > 0) && (
        <ErrorRecoveryCard
          message={
            corruptFiles > 0
              ? `${corruptFiles} archive file(s) failed integrity verification. Live trading stays halted automatically until repaired.`
              : (localError ?? "Unexpected error loading analytics")
          }
          corruptFiles={corruptFiles}
          busy={scanning || loading}
          onRetry={() => void loadAll()}
          onRestore={() => void handleRestoreIntegrity()}
        />
      )}

      <ReadinessGatesSection
        readiness={readiness}
        coverage={coverage}
        openGapCount={openGapCount}
        loading={loading}
        recomputing={recomputing}
        scanning={scanning}
        liveConnected={liveConnected}
        onRecompute={() => void handleRecompute()}
        onScan={() => void handleScan()}
        onOpenExport={() => setExportOpen(true)}
        onNavigateGaps={() => setTab("gaps")}
        onRestoreIntegrity={() => void handleRestoreIntegrity()}
      />

      <Tabs value={tab} onValueChange={setTab} className="space-y-4">
        <TabsList className="flex h-auto w-full flex-wrap justify-start gap-1">
          <TabsTrigger value="overview">Overview &amp; Heatmap</TabsTrigger>
          <TabsTrigger value="gaps">Gaps &amp; Option Chains ({openGapCount})</TabsTrigger>
          <TabsTrigger value="rules">5-Year Rules &amp; Archive</TabsTrigger>
          <TabsTrigger value="feeds">Live Feeds &amp; Storage</TabsTrigger>
        </TabsList>

        <TabsContent value="overview" className="space-y-4">
          <CoverageHeatmapAndMix
            calendarDays={coverage?.calendar_days ?? []}
            matrix={coverage?.symbol_calendar_matrix ?? []}
            provenanceByBroker={coverage?.provenance_by_broker ?? []}
            onSelectSymbol={() => setTab("gaps")}
          />
          <OptionChainStrikeGrid
            chains={optionHealth}
            onBackfillGap={(gid) => {
              setTab("gaps");
              if (gid) void handleBackfillGap(gid);
            }}
          />
        </TabsContent>

        <TabsContent value="gaps" className="space-y-4">
          <GapsAndBackfillSection
            gaps={gaps}
            busyGapId={busyGapId}
            busyAll={busyAll}
            onConfirmBackfill={(gid) => void handleBackfillGap(gid)}
            onBackfillAll={() => void handleBackfillAll()}
          />
          <OptionChainStrikeGrid
            chains={optionHealth}
            onBackfillGap={(gid) => {
              if (gid) void handleBackfillGap(gid);
            }}
          />
        </TabsContent>

        <TabsContent value="rules" className="space-y-4">
          <FiveYearRulesMatrixTab matrix={rulesMatrix} />
        </TabsContent>

        <TabsContent value="feeds" className="space-y-4">
          <WsLanesAndFeedQualityTab
            feedQuality={feedQuality}
            wsLaneHealth={wsLaneHealth}
            rebalancing={rebalancing}
            onRebalanceFyers={(tier) => void handleRebalanceFyers(tier)}
          />
          <StorageBudgetSection
            storageHealth={storageHealth}
            tiering={tiering}
            symbolAudit={coverage?.symbol_storage_audit ?? []}
            onOpenSymbolAudit={() => setSymbolAuditOpen(true)}
          />
        </TabsContent>
      </Tabs>

      <SymbolStorageAuditDrawer
        open={symbolAuditOpen}
        rows={coverage?.symbol_storage_audit ?? []}
        onClose={() => setSymbolAuditOpen(false)}
      />
      <ExportReportModal
        open={exportOpen}
        exporting={exporting}
        lastReport={lastReport}
        onClose={() => setExportOpen(false)}
        onExport={(opts) => void handleExport(opts)}
      />
    </div>
  );
}
