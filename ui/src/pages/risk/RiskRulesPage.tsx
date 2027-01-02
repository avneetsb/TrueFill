import { useCallback, useEffect, useState } from "react";
import {
  Calculator,
  History,
  RefreshCw,
  ShieldCheck,
  SlidersHorizontal,
  TriangleAlert,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  api,
  type AutonomousRulesLedgerRespDto,
  type ContiguousWindowsRespDto,
  type GovernorAuditRespDto,
  type PolicyChangeLogDto,
  type PolicyRuntimeStateDto,
  type PolicySnapshotDto,
  type PremarketPlanRespDto,
  type RiskRulesOverviewDto,
  type RulesHistoryEntryDto,
  type ShortMarginAuditsRespDto,
  type StressMatrixDto,
  type Top20QueueRespDto,
} from "@/lib/api";
import { BrokerCapitalCards } from "./BrokerCapitalCards";
import { DailyLossGaugeAndGuards } from "./DailyLossGaugeAndGuards";
import { LimitChangeModal } from "./LimitChangeModal";
import { PremarketFundsAndTop20Panel } from "./PremarketFundsAndTop20Panel";
import { RulesHistoryDrawer } from "./RulesHistoryDrawer";
import { SebiChecklistAndWarnings } from "./SebiChecklistAndWarnings";
import { StressMatrixHeatmap } from "./StressMatrixHeatmap";
import { WhatIfMarginModal } from "./WhatIfMarginModal";
import { WindowsCasGovernorPanel } from "./WindowsCasGovernorPanel";

export interface RiskRulesPageProps {
  onNotify?: (msg: string) => void;
}

type RiskTabId = "overview" | "premarket" | "windows" | "history";

/**
 * Unified **Risk & Rules** command center (`05.1`–`05.9` + `19.7`).
 * All numbers come directly from exact integer backend DTOs.
 */
export function RiskRulesPage({ onNotify }: RiskRulesPageProps) {
  const [activeTab, setActiveTab] = useState<RiskTabId>("overview");
  const [overview, setOverview] = useState<RiskRulesOverviewDto | null>(null);
  const [stress, setStress] = useState<StressMatrixDto | null>(null);
  const [selectedBroker, setSelectedBroker] = useState("combined");
  const [premarketPlan, setPremarketPlan] = useState<PremarketPlanRespDto | null>(null);
  const [top20Queue, setTop20Queue] = useState<Top20QueueRespDto | null>(null);
  const [shortMargins, setShortMargins] = useState<ShortMarginAuditsRespDto | null>(null);
  const [contiguousWindows, setContiguousWindows] = useState<ContiguousWindowsRespDto | null>(null);
  const [governorAudit, setGovernorAudit] = useState<GovernorAuditRespDto | null>(null);
  const [ledger, setLedger] = useState<AutonomousRulesLedgerRespDto | null>(null);
  const [activePolicy, setActivePolicy] = useState<PolicySnapshotDto | null>(null);
  const [runtimeState, setRuntimeState] = useState<PolicyRuntimeStateDto | null>(null);
  const [rulesHistory, setRulesHistory] = useState<RulesHistoryEntryDto[]>([]);
  const [policyHistory, setPolicyHistory] = useState<PolicyChangeLogDto[]>([]);

  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [stressError, setStressError] = useState<string | null>(null);
  const [stressLoading, setStressLoading] = useState(false);
  const [refreshingBalances, setRefreshingBalances] = useState(false);
  const [syncingRules, setSyncingRules] = useState(false);

  const [whatIfOpen, setWhatIfOpen] = useState(false);
  const [limitsOpen, setLimitsOpen] = useState(false);
  const [historyOpen, setHistoryOpen] = useState(false);

  const loadAll = useCallback(async () => {
    setError(null);
    try {
      const ov = await api.rmsOverview();
      setOverview(ov);
      setStress(ov.stress);
    } catch (e) {
      setError(e instanceof Error ? e.message : "Could not load live risk overview.");
    } finally {
      setLoading(false);
    }

    const secondary = await Promise.allSettled([
      api.premarketPlan(),
      api.allocationTop20Queue(),
      api.riskShortMargins(),
      api.rulesContiguousWindows(),
      api.riskRateLimits(),
      api.autonomousRulesLedger(),
      api.policyActive(),
      api.policyRuntimeState(),
      api.rulesHistory(),
      api.policyHistory(),
    ]);

    if (secondary[0].status === "fulfilled") setPremarketPlan(secondary[0].value);
    if (secondary[1].status === "fulfilled") setTop20Queue(secondary[1].value);
    if (secondary[2].status === "fulfilled") setShortMargins(secondary[2].value);
    if (secondary[3].status === "fulfilled") setContiguousWindows(secondary[3].value);
    if (secondary[4].status === "fulfilled") setGovernorAudit(secondary[4].value);
    if (secondary[5].status === "fulfilled") setLedger(secondary[5].value);
    if (secondary[6].status === "fulfilled") setActivePolicy(secondary[6].value);
    if (secondary[7].status === "fulfilled") setRuntimeState(secondary[7].value);
    if (secondary[8].status === "fulfilled") {
      const rh = secondary[8].value as unknown;
      setRulesHistory(
        Array.isArray(rh)
          ? (rh as RulesHistoryEntryDto[])
          : Array.isArray((rh as { items?: RulesHistoryEntryDto[] })?.items)
            ? (rh as { items: RulesHistoryEntryDto[] }).items
            : [],
      );
    }
    if (secondary[9].status === "fulfilled") {
      const ph = secondary[9].value as unknown;
      setPolicyHistory(
        Array.isArray(ph)
          ? (ph as PolicyChangeLogDto[])
          : Array.isArray((ph as { entries?: PolicyChangeLogDto[] })?.entries)
            ? (ph as { entries: PolicyChangeLogDto[] }).entries
            : [],
      );
    }
  }, []);

  useEffect(() => {
    void loadAll();
  }, [loadAll]);

  // Live stream refresh subscription (falls back cleanly when WS is unavailable).
  useEffect(() => {
    if (typeof window === "undefined" || typeof WebSocket === "undefined") return;
    const proto = window.location.protocol === "https:" ? "wss:" : "ws:";
    let ws: WebSocket | null = null;
    try {
      ws = new WebSocket(`${proto}//${window.location.host}/ws/v1/stream`);
      ws.onmessage = (ev) => {
        try {
          const msg = JSON.parse(String(ev.data)) as { topic?: string };
          if (
            msg.topic &&
            (msg.topic.includes("rms") ||
              msg.topic.includes("policy") ||
              msg.topic.includes("rules"))
          ) {
            void loadAll();
          }
        } catch {
          // Ignore non-JSON heartbeat frames.
        }
      };
    } catch {
      // Ignore WS connection errors in offline/test environments.
    }
    return () => {
      ws?.close();
    };
  }, [loadAll]);

  const handleSelectBroker = useCallback(async (slug: string) => {
    setSelectedBroker(slug);
    setStressLoading(true);
    setStressError(null);
    try {
      const nextStress = await api.rmsAccountStress(slug);
      setStress(nextStress);
    } catch (e) {
      setStressError(e instanceof Error ? e.message : "Failed to load broker stress matrix.");
    } finally {
      setStressLoading(false);
    }
  }, []);

  const handleRefreshBalances = async () => {
    setRefreshingBalances(true);
    try {
      const next = await api.riskRefreshPremarketPlan();
      setPremarketPlan(next);
      onNotify?.("Pre-market broker balances refreshed.");
      await loadAll();
    } catch (e) {
      onNotify?.(e instanceof Error ? e.message : "Could not refresh broker balances.");
    } finally {
      setRefreshingBalances(false);
    }
  };

  const handleSyncRules = async () => {
    setSyncingRules(true);
    try {
      await api.triggerRulesSync();
      onNotify?.("Exchange rules checked and synced.");
      await loadAll();
    } catch (e) {
      onNotify?.(e instanceof Error ? e.message : "Could not sync exchange rules.");
    } finally {
      setSyncingRules(false);
    }
  };

  const handleApproveStaged = async (entryId: string, totpCode: string, reason: string) => {
    await api.rulesApproveStaged(entryId, reason, totpCode);
    onNotify?.(`Approved exchange rule update ${entryId}.`);
    await loadAll();
  };

  const handleRejectStaged = async (entryId: string, reason: string) => {
    await api.rulesRejectStaged(entryId, reason);
    onNotify?.(`Rejected exchange rule update ${entryId}.`);
    await loadAll();
  };

  return (
    <div className="space-y-5" data-testid="risk-rules-page">
      {/* Header bar */}
      <header className="flex flex-wrap items-start justify-between gap-3 rounded-xl border border-[#232730] bg-[#0E1014] p-4">
        <div>
          <div className="flex flex-wrap items-center gap-2">
            <ShieldCheck className="h-5 w-5 text-emerald-400" />
            <h1 className="text-lg font-semibold text-[#F3F5F8]">Risk &amp; Rules</h1>
            <Badge variant="secondary" className="text-[10px]">
              Automated Intraday Protection
            </Badge>
            {overview?.is_flat_account && (
              <Badge variant="success" className="text-[10px]">
                All Accounts Flat
              </Badge>
            )}
          </div>
          <p className="mt-1 text-xs text-[#8B93A7]">
            Live broker capital, exchange safety checks, crash stress grid, and daily risk limits.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <Button
            size="sm"
            variant="outline"
            onClick={() => setWhatIfOpen(true)}
            className="h-8 gap-1.5 text-xs"
            data-testid="open-what-if-btn"
          >
            <Calculator className="h-3.5 w-3.5" /> What-If Margin Preview
          </Button>
          <Button
            size="sm"
            variant="outline"
            onClick={() => setLimitsOpen(true)}
            className="h-8 gap-1.5 text-xs"
            data-testid="open-limits-btn"
          >
            <SlidersHorizontal className="h-3.5 w-3.5" /> Change Risk Limits
          </Button>
          <Button
            size="sm"
            variant="outline"
            onClick={() => setHistoryOpen(true)}
            className="h-8 gap-1.5 text-xs"
            data-testid="open-history-btn"
          >
            <History className="h-3.5 w-3.5" /> Fee &amp; Lot Log
          </Button>
          <Button
            size="sm"
            variant="outline"
            onClick={() => void loadAll()}
            className="h-8 gap-1.5 text-xs"
            aria-label="Refresh risk data"
          >
            <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
            Refresh
          </Button>
        </div>
      </header>

      {/* Sub-navigation tabs */}
      <nav
        className="flex flex-wrap gap-1.5 rounded-xl border border-[#232730] bg-[#0E1014] p-1.5"
        aria-label="Risk and Rules sections"
      >
        {(
          [
            { id: "overview", label: "Overview & Stress" },
            { id: "premarket", label: "Pre-Market & Top-20" },
            { id: "windows", label: "Windows & Rate Limits" },
            { id: "history", label: "Rules History & Overrides" },
          ] as Array<{ id: RiskTabId; label: string }>
        ).map((tab) => (
          <button
            key={tab.id}
            type="button"
            onClick={() => {
              setActiveTab(tab.id);
              if (tab.id === "history") setHistoryOpen(true);
            }}
            className={`rounded-lg px-3 py-1.5 text-xs font-medium transition-colors ${
              activeTab === tab.id
                ? "bg-[#1C2029] text-[#F3F5F8]"
                : "text-[#8B93A7] hover:bg-[#14171E] hover:text-[#F3F5F8]"
            }`}
          >
            {tab.label}
          </button>
        ))}
      </nav>

      {/* Loading skeleton */}
      {loading && !overview && (
        <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4" aria-label="Loading risk overview">
          {[1, 2, 3, 4].map((n) => (
            <div
              key={n}
              className="h-28 animate-pulse rounded-xl border border-[#232730] bg-[#0E1014]"
            />
          ))}
        </div>
      )}

      {/* Degraded / error recovery state */}
      {error && !overview && (
        <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-rose-500/40 bg-rose-950/30 p-4 text-xs text-rose-100">
          <div className="flex items-center gap-2">
            <TriangleAlert className="h-4 w-4 text-rose-400" />
            <span>{error}</span>
          </div>
          <Button size="sm" variant="outline" onClick={() => void loadAll()} className="gap-1.5 text-xs">
            <RefreshCw className="h-3.5 w-3.5" /> Retry
          </Button>
        </div>
      )}

      {/* Overview & Stress */}
      {overview && activeTab === "overview" && (
        <div className="space-y-5">
          <BrokerCapitalCards
            overview={overview}
            selectedBrokerSlug={selectedBroker}
            onSelectBroker={(slug) => void handleSelectBroker(slug)}
          />
          {stress && (
            <StressMatrixHeatmap
              stress={stress}
              brokerSlug={selectedBroker}
              onChangeBroker={(slug) => void handleSelectBroker(slug)}
              loading={stressLoading}
              error={stressError}
              onRetry={() => void handleSelectBroker(selectedBroker)}
            />
          )}
          <SebiChecklistAndWarnings
            checklist={overview.checklist}
            passedCount={overview.checks_passed_count}
            totalCount={overview.checks_total_count}
            banWatch={overview.ban_watch}
            warnings={overview.warnings}
            syncingRules={syncingRules}
            onRefreshRules={() => void handleSyncRules()}
          />
          <DailyLossGaugeAndGuards overview={overview} />
        </div>
      )}

      {/* Pre-Market & Top-20 */}
      {activeTab === "premarket" && (
        <PremarketFundsAndTop20Panel
          premarketPlan={premarketPlan}
          top20Queue={top20Queue}
          shortMargins={shortMargins}
          refreshing={refreshingBalances}
          onRefreshBalances={() => void handleRefreshBalances()}
        />
      )}

      {/* Windows & Rate Limits */}
      {activeTab === "windows" && (
        <WindowsCasGovernorPanel
          contiguousWindows={contiguousWindows}
          governorAudit={governorAudit}
          ledger={ledger}
          onApproveStaged={handleApproveStaged}
          onRejectStaged={handleRejectStaged}
        />
      )}

      {/* Rules History summary */}
      {activeTab === "history" && (
        <div className="rounded-xl border border-[#232730] bg-[#0E1014] p-5 text-xs text-[#A0A8B8]">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h2 className="text-sm font-semibold text-[#F3F5F8]">
                Rules History, Limit Changes &amp; Manual Overrides
              </h2>
              <p className="mt-1">
                {rulesHistory.length} rule log entries · {policyHistory.length} signed limit changes
              </p>
            </div>
            <Button size="sm" onClick={() => setHistoryOpen(true)} className="text-xs">
              Open Fee &amp; Lot Log Drawer
            </Button>
          </div>
        </div>
      )}

      <WhatIfMarginModal open={whatIfOpen} onClose={() => setWhatIfOpen(false)} />
      <LimitChangeModal
        open={limitsOpen}
        onClose={() => setLimitsOpen(false)}
        activePolicy={activePolicy}
        profiles={overview?.limit_profiles ?? []}
        antiTiltActive={Boolean(runtimeState?.anti_tilt_active)}
        cooldownRemainingSecs={
          overview?.warnings.cooldown_remaining_secs ??
          Number(runtimeState?.cooldown_remaining_secs ?? 0)
        }
        onSaved={(msg) => {
          onNotify?.(msg);
          void loadAll();
        }}
      />
      <RulesHistoryDrawer
        open={historyOpen}
        onClose={() => setHistoryOpen(false)}
        rulesHistory={rulesHistory}
        policyHistory={policyHistory}
        onOverrideCreated={(msg) => {
          onNotify?.(msg);
          void loadAll();
        }}
      />
    </div>
  );
}
