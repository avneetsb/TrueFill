import { useCallback, useEffect, useState } from "react";
import {
  Activity,
  Gauge,
  GitBranch,
  HardDrive,
  RefreshCw,
  ScrollText,
  Trash2,
} from "lucide-react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import {
  api,
  formatBpsPct,
  type AutonomousRuleLedgerEntryDto,
  type AutonomousRulesLedgerRespDto,
  type CircularImpactReportDto,
  type ComputeSelfTestRunDto,
  type DagRunGraphDto,
  type DailyChecklistResponseDto,
  type DailyHostStorageStatusDto,
  type DailyStorageTieringDto,
  type DailyTasksDlqItemDto,
  type JobLogsTailDto,
  type JobRunHistoryResponseDto,
  type RuleUpdaterRunDto,
  type SnapshotPinDto,
  type StorageCleanupExecuteAckDto,
  type StorageCleanupPreviewDto,
  type WsLanesStatusDto,
} from "@/lib/api";
import { DailyChecklistAndGantt } from "./DailyChecklistAndGantt";
import {
  LiveLogSlideOverDrawer,
  RuleReviewModal,
  StorageCleanupPreviewModal,
  TaskDetailRetryModal,
} from "./DailyTasksModals";
import { HistoryCheckpointsDagTab } from "./HistoryCheckpointsDagTab";
import { LiveLogSpeedLanesTab } from "./LiveLogSpeedLanesTab";
import { RulesLedgerTab } from "./RulesLedgerTab";
import { classifyDiskTone, StorageOverviewSection } from "./StorageOverviewSection";

export type DailyTasksTabKey = "overview" | "rules" | "history" | "logs";

export interface DailyTasksStoragePageProps {
  initialTab?: DailyTasksTabKey;
  viewportHint?: "desktop" | "tablet" | "mobile";
  initialChecklist?: DailyChecklistResponseDto | null;
  initialStorage?: DailyHostStorageStatusDto | null;
  initialTiering?: DailyStorageTieringDto | null;
  initialPins?: SnapshotPinDto[];
  initialCirculars?: CircularImpactReportDto[];
  initialDlq?: DailyTasksDlqItemDto[];
  initialDag?: DagRunGraphDto | null;
  initialHistory?: JobRunHistoryResponseDto | null;
  initialLedger?: AutonomousRulesLedgerRespDto | null;
  initialLogs?: JobLogsTailDto | null;
  initialWsLanes?: WsLanesStatusDto | null;
  initialSpeedTest?: ComputeSelfTestRunDto | null;
  onError?: (msg: string) => void;
  onNotify?: (msg: string) => void;
}

/**
 * Daily Tasks & Storage Command Center covering Paper screens `06.1`–`06.9`.
 * Supports desktop (`1440px`), tablet (`768px`), and mobile (`390px`) layouts
 * with zero horizontal overflow, zero jargon, and zero manual trading controls.
 */
export function DailyTasksStoragePage({
  initialTab = "overview",
  viewportHint = "desktop",
  initialChecklist = null,
  initialStorage = null,
  initialTiering = null,
  initialPins = [],
  initialCirculars,
  initialDlq,
  initialDag = null,
  initialHistory = null,
  initialLedger = null,
  initialLogs = null,
  initialWsLanes = null,
  initialSpeedTest = null,
  onError,
  onNotify,
}: DailyTasksStoragePageProps) {
  const [activeTab, setActiveTab] = useState<DailyTasksTabKey>(initialTab);
  const [checklist, setChecklist] = useState<DailyChecklistResponseDto | null>(initialChecklist);
  const [storage, setStorage] = useState<DailyHostStorageStatusDto | null>(initialStorage);
  const [tiering, setTiering] = useState<DailyStorageTieringDto | null>(initialTiering);
  const [pins, setPins] = useState<SnapshotPinDto[]>(initialPins);
  const [circulars, setCirculars] = useState<CircularImpactReportDto[]>(initialCirculars ?? []);
  const [dlq, setDlq] = useState<DailyTasksDlqItemDto[]>(initialDlq ?? []);
  const [dag, setDag] = useState<DagRunGraphDto | null>(initialDag);
  const [history, setHistory] = useState<JobRunHistoryResponseDto | null>(initialHistory);
  const [ledger, setLedger] = useState<AutonomousRulesLedgerRespDto | null>(initialLedger);
  const [updaterRuns, setUpdaterRuns] = useState<RuleUpdaterRunDto[]>([]);
  const [wsLanes, setWsLanes] = useState<WsLanesStatusDto | null>(initialWsLanes);
  const [speedTest, setSpeedTest] = useState<ComputeSelfTestRunDto | null>(initialSpeedTest);

  const [selectedLogJobId, setSelectedLogJobId] = useState<string>(
    initialChecklist?.tasks[0]?.task_id ?? "",
  );
  const [logs, setLogs] = useState<JobLogsTailDto | null>(initialLogs);
  const [logLevel, setLogLevel] = useState("ALL");
  const [loading, setLoading] = useState(false);
  const [loadingLogs, setLoadingLogs] = useState(false);
  const [localError, setLocalError] = useState<string | null>(null);
  const [busyAction, setBusyAction] = useState<string | null>(null);
  const [busyTaskId, setBusyTaskId] = useState<string | null>(null);
  const [replayingId, setReplayingId] = useState<string | null>(null);

  // Modals & Slide-Over Drawer
  const [inspectDlqItem, setInspectDlqItem] = useState<DailyTasksDlqItemDto | null>(null);
  const [cleanupOpen, setCleanupOpen] = useState(false);
  const [cleanupPreview, setCleanupPreview] = useState<StorageCleanupPreviewDto | null>(null);
  const [cleanupResult, setCleanupResult] = useState<StorageCleanupExecuteAckDto | null>(null);
  const [ruleModal, setRuleModal] = useState<{
    entry: AutonomousRuleLedgerEntryDto;
    mode: "approve" | "reject";
  } | null>(null);
  const [ruleModalError, setRuleModalError] = useState<string | null>(null);
  const [drawerOpen, setDrawerOpen] = useState(false);

  const hasSeededData =
    initialCirculars !== undefined ||
    initialDlq !== undefined ||
    initialChecklist !== null ||
    initialStorage !== null;

  const notify = useCallback(
    (msg: string) => {
      onNotify?.(msg);
    },
    [onNotify],
  );

  const reportError = useCallback(
    (msg: string) => {
      setLocalError(msg);
      onError?.(msg);
    },
    [onError],
  );

  const loadAll = useCallback(async () => {
    setLoading(true);
    setLocalError(null);
    try {
      const [
        checklistRes,
        storageRes,
        tieringRes,
        pinsRes,
        circularsRes,
        dlqRes,
        dagRes,
        historyRes,
        ledgerRes,
        lanesRes,
      ] = await Promise.all([
        api.jobsChecklist(),
        api.dailyHostStorage(),
        api.dailyStorageTiering(),
        api.listStoragePins(),
        api.rulesUpcoming(30),
        api.listDailyTasksDlq(),
        api.latestDagRun(),
        api.jobsHistory(30),
        api.autonomousRulesLedger(),
        api.brokerWsLanes().catch(() => null),
      ]);
      setChecklist(checklistRes);
      setStorage(storageRes);
      setTiering(tieringRes);
      setPins(pinsRes);
      setCirculars(circularsRes);
      setDlq(dlqRes);
      setDag(dagRes);
      setHistory(historyRes);
      setLedger(ledgerRes);
      if (lanesRes) setWsLanes(lanesRes);
      if (!selectedLogJobId && checklistRes.tasks[0]?.task_id) {
        setSelectedLogJobId(checklistRes.tasks[0].task_id);
      }
      api.rulesUpdaterRuns().then(setUpdaterRuns).catch(() => {});
    } catch (err) {
      reportError(err instanceof Error ? err.message : "Could not load daily tasks and storage");
    } finally {
      setLoading(false);
    }
  }, [reportError, selectedLogJobId]);

  useEffect(() => {
    if (!hasSeededData) {
      void loadAll();
    }
  }, [hasSeededData, loadAll]);

  const fetchLogs = useCallback(
    async (jobId: string, level: string) => {
      if (!jobId) return;
      setLoadingLogs(true);
      try {
        const res = await api.jobLogs(jobId, 100, level);
        setLogs(res);
      } catch (err) {
        reportError(err instanceof Error ? err.message : "Could not load task logs");
      } finally {
        setLoadingLogs(false);
      }
    },
    [reportError],
  );

  const handleOpenLogsDrawer = useCallback(
    (jobId: string) => {
      setSelectedLogJobId(jobId);
      setDrawerOpen(true);
      void fetchLogs(jobId, logLevel);
    },
    [fetchLogs, logLevel],
  );

  const handleOpenCleanup = useCallback(async () => {
    setCleanupOpen(true);
    setCleanupResult(null);
    try {
      const preview = await api.storageCleanupPreview();
      setCleanupPreview(preview);
    } catch (err) {
      reportError(err instanceof Error ? err.message : "Could not load cleanup preview");
    }
  }, [reportError]);

  const handleExecuteCleanup = useCallback(
    async (opts: {
      clear_raw_buffer: boolean;
      clear_losing_trials: boolean;
      age_tier_b_unpinned: boolean;
    }) => {
      setBusyAction("cleanup");
      try {
        const res = await api.storageCleanupExecute(opts);
        setCleanupResult(res);
        notify("Safe cleanup finished without touching tax records or pinned snapshots");
        void loadAll();
      } catch (err) {
        reportError(err instanceof Error ? err.message : "Safe cleanup failed");
      } finally {
        setBusyAction(null);
      }
    },
    [loadAll, notify, reportError],
  );

  const handleChangeRetention = useCallback(
    async (days: 7 | 14 | 30) => {
      setBusyAction("retention");
      try {
        const cap = storage?.search_cache_cap_gib ?? 20;
        await api.updateStorageRetention(days, cap);
        notify(`Raw capture retention updated to ${days} days`);
        await loadAll();
      } catch (err) {
        reportError(err instanceof Error ? err.message : "Could not update retention policy");
      } finally {
        setBusyAction(null);
      }
    },
    [loadAll, notify, reportError, storage?.search_cache_cap_gib],
  );

  const handleCreatePin = useCallback(
    async (label: string, scope: string) => {
      setBusyAction("pin");
      try {
        const pin = await api.createStoragePin(label, scope);
        setPins((prev) => [pin, ...prev]);
        notify(`Pinned snapshot "${label}"`);
      } catch (err) {
        reportError(err instanceof Error ? err.message : "Could not pin snapshot");
      } finally {
        setBusyAction(null);
      }
    },
    [notify, reportError],
  );

  const handleDeletePin = useCallback(
    async (pinId: string) => {
      try {
        await api.deleteStoragePin(pinId);
        setPins((prev) => prev.filter((p) => p.pin_id !== pinId));
        notify("Removed snapshot pin");
      } catch (err) {
        reportError(err instanceof Error ? err.message : "Could not remove snapshot pin");
      }
    },
    [notify, reportError],
  );

  const handleTaskAction = useCallback(
    async (taskId: string, action: "pause" | "resume" | "trigger") => {
      setBusyTaskId(taskId);
      try {
        if (action === "pause") await api.pauseJob(taskId);
        else if (action === "resume") await api.resumeJob(taskId);
        else await api.triggerJob(taskId);
        notify(`Task ${action} request accepted`);
        await loadAll();
      } catch (err) {
        reportError(err instanceof Error ? err.message : `Could not ${action} task`);
      } finally {
        setBusyTaskId(null);
      }
    },
    [loadAll, notify, reportError],
  );

  const handleReplayDlq = useCallback(
    async (dlqId: string, preserveCheckpoint = true) => {
      setReplayingId(dlqId);
      try {
        await api.replayDailyTasksDlq(dlqId, preserveCheckpoint);
        setDlq((prev) => prev.map((d) => (d.dlq_id === dlqId ? { ...d, replayed: true } : d)));
        setInspectDlqItem(null);
        notify("Failed task queued safely for replay");
      } catch (err) {
        reportError(err instanceof Error ? err.message : "Could not replay failed task");
      } finally {
        setReplayingId(null);
      }
    },
    [notify, reportError],
  );

  const handleCancelDag = useCallback(
    async (dagRunId: string) => {
      setBusyAction("cancel_dag");
      try {
        await api.cancelDagRun(dagRunId);
        notify("Active pre-market graph cancellation requested");
        await loadAll();
      } catch (err) {
        reportError(err instanceof Error ? err.message : "Could not cancel active graph");
      } finally {
        setBusyAction(null);
      }
    },
    [loadAll, notify, reportError],
  );

  const handleReconnectRunner = useCallback(async () => {
    setBusyAction("reconnect");
    try {
      await api.reconnectJobRunner();
      notify("Background task runner reconnected");
      await loadAll();
    } catch (err) {
      reportError(err instanceof Error ? err.message : "Could not reconnect runner");
    } finally {
      setBusyAction(null);
    }
  }, [loadAll, notify, reportError]);

  const handleRunSpeedTest = useCallback(async () => {
    setBusyAction("speedtest");
    setActiveTab("logs");
    try {
      const res = await api.computeSelfTest();
      setSpeedTest(res);
      notify("Hardware speed self-test completed");
    } catch (err) {
      reportError(err instanceof Error ? err.message : "Could not run speed self-test");
    } finally {
      setBusyAction(null);
    }
  }, [notify, reportError]);

  const handleSyncCirculars = useCallback(async () => {
    setBusyAction("sync_rules");
    try {
      await api.triggerRulesSync();
      notify("Exchange circular watcher check started");
      await loadAll();
    } catch (err) {
      reportError(err instanceof Error ? err.message : "Could not trigger circular check");
    } finally {
      setBusyAction(null);
    }
  }, [loadAll, notify, reportError]);

  const handleApproveRule = useCallback(
    async (entryId: string, totpCode: string) => {
      setBusyAction("rule_review");
      setRuleModalError(null);
      try {
        await api.approveAutonomousRule(entryId, totpCode);
        setRuleModal(null);
        notify("Rule update verified and activated");
        await loadAll();
      } catch (err) {
        setRuleModalError(err instanceof Error ? err.message : "Verification code rejected");
      } finally {
        setBusyAction(null);
      }
    },
    [loadAll, notify],
  );

  const handleRejectRule = useCallback(
    async (entryId: string, reason: string) => {
      setBusyAction("rule_review");
      setRuleModalError(null);
      try {
        await api.rejectAutonomousRule(entryId, reason);
        setRuleModal(null);
        notify("Rule update rejected with recorded reason");
        await loadAll();
      } catch (err) {
        setRuleModalError(err instanceof Error ? err.message : "Could not reject rule update");
      } finally {
        setBusyAction(null);
      }
    },
    [loadAll, notify],
  );

  const handleRebalanceFyers = useCallback(
    async (tier: "STANDARD" | "PRIME") => {
      try {
        await api.rebalanceBrokerWsLanes(tier);
        const lanes = await api.brokerWsLanes();
        setWsLanes(lanes);
        notify(`Updated Fyers stream plan to ${tier}`);
      } catch (err) {
        reportError(err instanceof Error ? err.message : "Could not rebalance feed lanes");
      }
    },
    [notify, reportError],
  );

  const diskTone = storage ? classifyDiskTone(storage.nvme_free_pct_bps) : "healthy";
  const runnerOnline = checklist?.runner.connected ?? true;

  return (
    <div
      className="min-w-0 space-y-5 overflow-x-hidden"
      data-viewport-hint={viewportHint}
      data-testid="daily-tasks-storage-page"
    >
      {/* Header Bar with Status Pills & Primary Actions */}
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="space-y-1">
          <h1 className="text-xl font-semibold tracking-tight text-foreground">
            Daily Tasks &amp; Storage
          </h1>
          <p className="text-xs text-muted-foreground">
            Pre-market checks, nightly compression, exchange circular watchers, and safe cleanup.
          </p>
          <div className="flex flex-wrap items-center gap-2 pt-1">
            <Badge variant="outline" className="text-[11px] tabular-nums">
              {checklist ? `${checklist.done_count}/${checklist.total_count} Done` : "Daily Checklist"}
            </Badge>
            <Badge
              variant={diskTone === "crimson" ? "destructive" : "outline"}
              className="text-[11px] tabular-nums"
              data-disk-tone={diskTone}
            >
              {storage ? `${formatBpsPct(storage.nvme_free_pct_bps)} Free` : "SSD Telemetry"}
            </Badge>
            <Badge
              variant={runnerOnline ? "secondary" : "destructive"}
              className="text-[11px]"
            >
              {runnerOnline ? "Runner Online" : "Runner Offline"}
            </Badge>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <Button
            size="sm"
            variant="outline"
            disabled={busyAction === "speedtest"}
            onClick={() => void handleRunSpeedTest()}
          >
            <Gauge className="size-3.5" />
            Hardware Speed Test
          </Button>
          <Button size="sm" variant="outline" onClick={() => void handleOpenCleanup()}>
            <Trash2 className="size-3.5" />
            Cleanup Preview
          </Button>
          <Button size="icon" variant="ghost" onClick={() => void loadAll()} aria-label="Refresh">
            <RefreshCw className={`size-4 ${loading ? "animate-spin" : ""}`} />
          </Button>
        </div>
      </div>

      {localError ? (
        <Alert variant="destructive">
          <AlertTitle>Could not update Daily Tasks &amp; Storage</AlertTitle>
          <AlertDescription className="text-xs">{localError}</AlertDescription>
        </Alert>
      ) : null}

      {/* 4 Sub-Tabs (06.1–06.7) */}
      <Tabs
        value={activeTab}
        onValueChange={(v) => setActiveTab(v as DailyTasksTabKey)}
        className="space-y-4"
      >
        <TabsList className="flex h-auto w-full flex-wrap justify-start gap-1">
          <TabsTrigger value="overview" className="gap-1.5 text-xs">
            <HardDrive className="size-3.5" />
            Overview &amp; Checklist
          </TabsTrigger>
          <TabsTrigger value="rules" className="gap-1.5 text-xs">
            <ScrollText className="size-3.5" />
            Rules Ledger
          </TabsTrigger>
          <TabsTrigger value="history" className="gap-1.5 text-xs">
            <GitBranch className="size-3.5" />
            History &amp; DAG
          </TabsTrigger>
          <TabsTrigger value="logs" className="gap-1.5 text-xs">
            <Activity className="size-3.5" />
            Live Log &amp; Speed
          </TabsTrigger>
        </TabsList>

        <TabsContent value="overview" className="space-y-4">
          <StorageOverviewSection
            loading={loading}
            checklist={checklist}
            storage={storage}
            tiering={tiering}
            pins={pins}
            busyAction={busyAction}
            onOpenCleanup={() => void handleOpenCleanup()}
            onChangeRetention={(d) => void handleChangeRetention(d)}
            onCreatePin={(label, scope) => void handleCreatePin(label, scope)}
            onDeletePin={(id) => void handleDeletePin(id)}
            onReconnectRunner={() => void handleReconnectRunner()}
          />
          <DailyChecklistAndGantt
            bands={checklist?.gantt_bands ?? []}
            tasks={checklist?.tasks ?? []}
            wsLanes={wsLanes}
            busyTaskId={busyTaskId}
            onPauseTask={(id) => void handleTaskAction(id, "pause")}
            onResumeTask={(id) => void handleTaskAction(id, "resume")}
            onTriggerTask={(id) => void handleTaskAction(id, "trigger")}
            onOpenLogs={handleOpenLogsDrawer}
            onRebalanceFyers={(tier) => void handleRebalanceFyers(tier)}
          />
          {/* Surface pending Circular Radar & Failed Task Replay Queue on SSR/overview when populated */}
          {hasSeededData && (circulars.length > 0 || dlq.length > 0) ? (
            <div className="space-y-4">
              {circulars.length > 0 ? (
                <RulesLedgerTab
                  ledger={ledger}
                  circulars={circulars}
                  updaterRuns={updaterRuns}
                  syncing={busyAction === "sync_rules"}
                  onSyncCirculars={() => void handleSyncCirculars()}
                  onReviewEntry={(entry, mode) => {
                    setRuleModalError(null);
                    setRuleModal({ entry, mode });
                  }}
                />
              ) : null}
              {dlq.length > 0 ? (
                <HistoryCheckpointsDagTab
                  dag={dag}
                  history={history}
                  dlq={dlq}
                  replayingId={replayingId}
                  cancellingDag={busyAction === "cancel_dag"}
                  onCancelDag={(id) => void handleCancelDag(id)}
                  onInspectDlq={(item) => setInspectDlqItem(item)}
                  onReplayDlq={(id) => void handleReplayDlq(id, true)}
                />
              ) : null}
            </div>
          ) : null}
        </TabsContent>

        <TabsContent value="rules">
          <RulesLedgerTab
            ledger={ledger}
            circulars={circulars}
            updaterRuns={updaterRuns}
            syncing={busyAction === "sync_rules"}
            onSyncCirculars={() => void handleSyncCirculars()}
            onReviewEntry={(entry, mode) => {
              setRuleModalError(null);
              setRuleModal({ entry, mode });
            }}
          />
        </TabsContent>

        <TabsContent value="history">
          <HistoryCheckpointsDagTab
            dag={dag}
            history={history}
            dlq={dlq}
            replayingId={replayingId}
            cancellingDag={busyAction === "cancel_dag"}
            onCancelDag={(id) => void handleCancelDag(id)}
            onInspectDlq={(item) => setInspectDlqItem(item)}
            onReplayDlq={(id) => void handleReplayDlq(id, true)}
          />
        </TabsContent>

        <TabsContent value="logs">
          <LiveLogSpeedLanesTab
            tasks={checklist?.tasks ?? []}
            selectedLogJobId={selectedLogJobId}
            logs={logs}
            levelFilter={logLevel}
            loadingLogs={loadingLogs}
            speedTest={speedTest}
            runningSpeedTest={busyAction === "speedtest"}
            wsLanes={wsLanes}
            onSelectLogJob={(id) => {
              setSelectedLogJobId(id);
              void fetchLogs(id, logLevel);
            }}
            onLevelFilterChange={(lvl) => {
              setLogLevel(lvl);
              void fetchLogs(selectedLogJobId, lvl);
            }}
            onRefreshLogs={() => void fetchLogs(selectedLogJobId, logLevel)}
            onRunSpeedTest={() => void handleRunSpeedTest()}
            onRebalanceFyers={(tier) => void handleRebalanceFyers(tier)}
          />
        </TabsContent>
      </Tabs>

      {/* Modals & Slide-Over Drawer (06.4, 06.5, 06.7) */}
      <TaskDetailRetryModal
        open={inspectDlqItem !== null}
        item={inspectDlqItem}
        busy={inspectDlqItem !== null && replayingId === inspectDlqItem.dlq_id}
        onClose={() => setInspectDlqItem(null)}
        onRetry={(id, preserve) => void handleReplayDlq(id, preserve)}
        onOpenLogs={(jobId) => {
          setInspectDlqItem(null);
          handleOpenLogsDrawer(jobId);
        }}
      />

      <StorageCleanupPreviewModal
        open={cleanupOpen}
        preview={cleanupPreview}
        busy={busyAction === "cleanup"}
        lastResult={cleanupResult}
        onClose={() => setCleanupOpen(false)}
        onExecute={(opts) => void handleExecuteCleanup(opts)}
      />

      <RuleReviewModal
        open={ruleModal !== null}
        entry={ruleModal?.entry ?? null}
        mode={ruleModal?.mode ?? "approve"}
        busy={busyAction === "rule_review"}
        error={ruleModalError}
        onClose={() => setRuleModal(null)}
        onApprove={(id, code) => void handleApproveRule(id, code)}
        onReject={(id, reason) => void handleRejectRule(id, reason)}
      />

      <LiveLogSlideOverDrawer
        open={drawerOpen}
        logs={logs}
        loading={loadingLogs}
        levelFilter={logLevel}
        onLevelFilterChange={(lvl) => {
          setLogLevel(lvl);
          void fetchLogs(selectedLogJobId, lvl);
        }}
        onRefresh={() => void fetchLogs(selectedLogJobId, logLevel)}
        onClose={() => setDrawerOpen(false)}
      />
    </div>
  );
}
