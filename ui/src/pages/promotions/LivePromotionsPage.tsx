import { useCallback, useEffect, useMemo, useState } from "react";
import { Award, RefreshCw, SlidersHorizontal } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import {
  approveGovernanceDossier,
  fetchGovernanceHistory,
  fetchGovernanceMatrix,
  fetchGovernanceMigrations,
  fetchGovernanceRetired,
  recheckGovernanceCash,
  rejectGovernanceDossier,
  startGovernanceMigration,
  transitionGovernanceDeployment,
  updateGovernanceRules,
  type GovBrokerSlotSummaryDto,
  type GovHistoryItemDto,
  type GovMatrixCellDto,
  type GovMigrationDto,
  type GovPromotionRulesDto,
  type GovRetiredStrategyDto,
} from "@/lib/api";
import { ActiveLiveBoardTab } from "./ActiveLiveBoardTab";
import {
  PromotionsEmptyOnboarding,
  PromotionsErrorBanner,
  PromotionsLoadingSkeleton,
} from "./EmptyLoadingErrorStates";
import {
  BrakeConfirmationModal,
  PromotionRulesDrawer,
  SwitchBrokerModal,
} from "./PromotionModals";
import { PromotionReviewDrawer } from "./PromotionReviewDrawer";
import { RetiredArchiveTab } from "./RetiredArchiveTab";
import { StepLadderSvg } from "./StepLadderSvg";
import {
  cellKey,
  DEFAULT_RULES,
  formatBpsPct,
  formatPaiseToInr,
  isLiveStage,
  isWatchOrDrainStage,
  plainStageLabel,
  stageBadgeTone,
  type PromotionsTab,
} from "./types";
import { WindingDownGuardrailsTab } from "./WindingDownGuardrailsTab";

export interface LivePromotionsPageProps {
  /** Optional seeded cells for isolated tests / offline previews. */
  initialCells?: GovMatrixCellDto[];
  initialSelectedIndex?: number | null;
  onNotify?: (msg: string) => void;
}

const TAB_DEFS: { id: PromotionsTab; label: string }[] = [
  { id: "matrix", label: "Review Queue" },
  { id: "live", label: "Active Live" },
  { id: "watch", label: "Watchlist & Wind Down" },
  { id: "migrations", label: "Broker Switches" },
  { id: "retired", label: "Retired Archive" },
  { id: "history", label: "Audit Log" },
];

/**
 * Paper `10.1`–`10.9` — Full Live Promotions Control Plane (`/lifecycle`, shortcuts `g 9` / `g p`).
 */
export function LivePromotionsPage({
  initialCells,
  initialSelectedIndex = 0,
  onNotify,
}: LivePromotionsPageProps) {
  const [tab, setTab] = useState<PromotionsTab>("matrix");
  const [loading, setLoading] = useState<boolean>(!initialCells);
  const [error, setError] = useState<string | null>(null);
  const [drawerError, setDrawerError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  const [cells, setCells] = useState<GovMatrixCellDto[]>(initialCells ?? []);
  const [brokerSlots, setBrokerSlots] = useState<GovBrokerSlotSummaryDto[]>([]);
  const [rules, setRules] = useState<GovPromotionRulesDto>(DEFAULT_RULES);
  const [migrations, setMigrations] = useState<GovMigrationDto[]>([]);
  const [retired, setRetired] = useState<GovRetiredStrategyDto[]>([]);
  const [history, setHistory] = useState<GovHistoryItemDto[]>([]);
  const [selectedIdx, setSelectedIdx] = useState<number | null>(initialSelectedIndex);

  const [switchTarget, setSwitchTarget] = useState<GovMatrixCellDto | null>(null);
  const [brakeTarget, setBrakeTarget] = useState<{
    cell: GovMatrixCellDto;
    targetStage: "DRAIN_ONLY" | "RETIRED";
  } | null>(null);
  const [rulesOpen, setRulesOpen] = useState(false);

  const refreshAll = useCallback(async () => {
    setError(null);
    try {
      const [matrixRes, migRes, retRes, histRes] = await Promise.all([
        fetchGovernanceMatrix(),
        fetchGovernanceMigrations().catch(() => []),
        fetchGovernanceRetired().catch(() => []),
        fetchGovernanceHistory().catch(() => ({ items: [] })),
      ]);
      setCells(matrixRes.cells);
      setBrokerSlots(matrixRes.broker_slots);
      setRules(matrixRes.rules ?? DEFAULT_RULES);
      setMigrations(migRes);
      setRetired(retRes);
      setHistory(histRes.items ?? []);
    } catch (err) {
      if (!initialCells) {
        setError(err instanceof Error ? err.message : "Could not load live promotions.");
      }
    } finally {
      setLoading(false);
    }
  }, [initialCells]);

  useEffect(() => {
    if (!initialCells) {
      void refreshAll();
    }
  }, [initialCells, refreshAll]);

  const countsByStage = useMemo(() => {
    const counts: Record<string, number> = {};
    for (const c of cells) {
      counts[c.stage] = (counts[c.stage] ?? 0) + 1;
    }
    return counts;
  }, [cells]);

  const liveCells = useMemo(() => cells.filter((c) => isLiveStage(c.stage)), [cells]);
  const watchCells = useMemo(
    () => cells.filter((c) => isWatchOrDrainStage(c.stage)),
    [cells],
  );

  const active = selectedIdx !== null ? cells[selectedIdx] ?? null : null;

  const handleRecheckCash = async () => {
    try {
      const ack = await recheckGovernanceCash();
      setBrokerSlots(ack.broker_slots);
      onNotify?.(`Broker cash rechecked at ${ack.checked_at_ist}.`);
    } catch {
      onNotify?.("Could not refresh broker cash right now.");
    }
  };

  const handleApprove = async (totpCode: string, notes: string): Promise<boolean> => {
    if (!active) return false;
    setDrawerError(null);
    if (!active.open_dossier_id) {
      // Offline / seeded preview fallback
      setCells((prev) =>
        prev.map((c) =>
          cellKey(c) === cellKey(active)
            ? {
                ...c,
                stage: "MICRO_LIVE",
                plain_stage_label: plainStageLabel("MICRO_LIVE"),
                cert_expires_in_days: 30,
              }
            : c,
        ),
      );
      onNotify?.(`Approved ${active.strategy_name} (${active.broker_label}) for Small Live.`);
      return true;
    }
    setSubmitting(true);
    try {
      await approveGovernanceDossier(active.open_dossier_id, totpCode, notes);
      onNotify?.(`Approved ${active.strategy_name} (${active.broker_label}) for live trading.`);
      await refreshAll();
      return true;
    } catch (err) {
      setDrawerError(
        err instanceof Error ? err.message : "Could not save approval. Please try again.",
      );
      return false;
    } finally {
      setSubmitting(false);
    }
  };

  const handleReject = async (notes: string): Promise<boolean> => {
    if (!active) return false;
    setDrawerError(null);
    if (!active.open_dossier_id) {
      onNotify?.(`Held ${active.strategy_name} in Practice Tracking.`);
      return true;
    }
    setSubmitting(true);
    try {
      await rejectGovernanceDossier(active.open_dossier_id, "OPERATOR_CONCERN", notes);
      onNotify?.(`Held ${active.strategy_name} in Practice Tracking.`);
      await refreshAll();
      return true;
    } catch (err) {
      setDrawerError(err instanceof Error ? err.message : "Could not save hold decision.");
      return false;
    } finally {
      setSubmitting(false);
    }
  };

  const handleBrakeConfirm = async (reason: string, reasonCode?: string) => {
    if (!brakeTarget) return;
    const { cell, targetStage } = brakeTarget;
    if (initialCells) {
      setCells((prev) =>
        prev.map((c) =>
          cellKey(c) === cellKey(cell)
            ? {
                ...c,
                stage: targetStage,
                plain_stage_label: plainStageLabel(targetStage),
              }
            : c,
        ),
      );
      onNotify?.(`${cell.strategy_name} moved to ${plainStageLabel(targetStage)}.`);
      return;
    }
    await transitionGovernanceDeployment({
      strategy_id: cell.strategy_id,
      broker_account_id: cell.broker_account_id,
      target_stage: targetStage,
      reason,
      reason_code: reasonCode,
    });
    onNotify?.(`${cell.strategy_name} moved to ${plainStageLabel(targetStage)}.`);
    await refreshAll();
  };

  const handleSwitchConfirm = async (
    targetBrokerId: number,
    targetAccountId: string,
    totpCode: string,
  ) => {
    if (!switchTarget) return;
    await startGovernanceMigration(
      {
        strategy_id: switchTarget.strategy_id,
        old_broker_id: switchTarget.broker_id,
        old_broker_account_id: switchTarget.broker_account_id,
        new_broker_id: targetBrokerId,
        new_broker_account_id: targetAccountId,
        strategy_ir_hash_hex: "11".repeat(32),
        ml_model_hash_hex: "22".repeat(32),
        position_mgmt_hash_hex: "33".repeat(32),
        policy_hash_hex: "44".repeat(32),
        c_global_paise: switchTarget.capital_cap_paise,
        initial_old_used_paise: switchTarget.capital_cap_paise,
      },
      totpCode,
    );
    onNotify?.(`Safe broker switch started for ${switchTarget.strategy_name}.`);
    await refreshAll();
  };

  const handleSaveRules = async (next: GovPromotionRulesDto, totpCode?: string) => {
    const ack = await updateGovernanceRules(next, totpCode);
    setRules(ack.rules);
    onNotify?.(
      ack.loosened
        ? "Safety rules updated after phone code verification."
        : "Stricter safety rules saved immediately.",
    );
  };

  return (
    <div data-testid="lifecycle-matrix-view" className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="flex items-center gap-2 text-2xl font-semibold tracking-tight">
            <Award className="h-6 w-6 text-primary" />
            Live Promotions
          </h1>
          <p className="text-sm text-muted-foreground">
            Promote proven strategies with 11 safety checks and your 6-digit phone code. Emergency
            wind-down never asks for a code.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Button variant="outline" size="sm" onClick={handleRecheckCash}>
            <RefreshCw className="mr-1.5 h-3.5 w-3.5" />
            Recheck Cash
          </Button>
          <Button variant="outline" size="sm" onClick={() => setRulesOpen(true)}>
            <SlidersHorizontal className="mr-1.5 h-3.5 w-3.5" />
            Rules
          </Button>
        </div>
      </div>

      {error ? <PromotionsErrorBanner message={error} onRetry={refreshAll} /> : null}

      <StepLadderSvg countsByStage={countsByStage} />

      <div className="flex flex-wrap gap-1.5 border-b border-border/60 pb-2">
        {TAB_DEFS.map((t) => (
          <Button
            key={t.id}
            size="sm"
            variant={tab === t.id ? "default" : "ghost"}
            onClick={() => setTab(t.id)}
          >
            {t.label}
            {t.id === "watch" && watchCells.length > 0 ? (
              <Badge variant="destructive" className="ml-1.5 px-1.5 py-0 text-[10px]">
                {watchCells.length}
              </Badge>
            ) : null}
          </Button>
        ))}
      </div>

      {loading ? (
        <PromotionsLoadingSkeleton />
      ) : tab === "matrix" ? (
        cells.length === 0 ? (
          <PromotionsEmptyOnboarding onRecheckCash={handleRecheckCash} />
        ) : (
          <div className="grid grid-cols-1 gap-4 xl:grid-cols-[1.15fr_0.85fr]">
            <Card className="border-border/70 bg-card/85">
              <CardHeader className="pb-2">
                <CardTitle className="text-base">Strategy × 3 Brokers</CardTitle>
              </CardHeader>
              <CardContent className="overflow-x-auto">
                <Table>
                  <TableHeader>
                    <TableRow>
                      <TableHead>Strategy</TableHead>
                      <TableHead>Broker</TableHead>
                      <TableHead>Stage</TableHead>
                      <TableHead className="text-right">Cash Cushion</TableHead>
                      <TableHead className="text-right">Cap</TableHead>
                    </TableRow>
                  </TableHeader>
                  <TableBody>
                    {cells.map((cell, idx) => (
                      <TableRow
                        key={cellKey(cell)}
                        className={`cursor-pointer ${
                          selectedIdx === idx ? "bg-muted/50" : "hover:bg-muted/30"
                        }`}
                        onClick={() => {
                          setSelectedIdx(idx);
                          setDrawerError(null);
                        }}
                      >
                        <TableCell className="font-medium">{cell.strategy_name}</TableCell>
                        <TableCell className="text-xs text-muted-foreground">
                          {cell.broker_label}
                        </TableCell>
                        <TableCell>
                          <Badge variant={stageBadgeTone(cell.stage)}>
                            {plainStageLabel(cell.stage)}
                          </Badge>
                        </TableCell>
                        <TableCell className="text-right tabular-nums text-xs">
                          {formatBpsPct(cell.cash_headroom_bps)}
                        </TableCell>
                        <TableCell className="text-right tabular-nums text-xs">
                          {formatPaiseToInr(cell.capital_cap_paise)}
                        </TableCell>
                      </TableRow>
                    ))}
                  </TableBody>
                </Table>
              </CardContent>
            </Card>

            {active ? (
              <PromotionReviewDrawer
                cell={active}
                submitting={submitting}
                errorMessage={drawerError}
                onClose={() => setSelectedIdx(null)}
                onApprove={handleApprove}
                onReject={handleReject}
                onBrake={(targetStage) => setBrakeTarget({ cell: active, targetStage })}
              />
            ) : (
              <Card className="flex items-center justify-center border-dashed border-border/70 p-8 text-center text-sm text-muted-foreground">
                Select any strategy row to inspect its 11-item safety checklist.
              </Card>
            )}
          </div>
        )
      ) : tab === "live" ? (
        <ActiveLiveBoardTab
          cells={liveCells}
          brokerSlots={brokerSlots}
          onSwitchBroker={(cell) => setSwitchTarget(cell)}
          onBrake={(cell, targetStage) => setBrakeTarget({ cell, targetStage })}
        />
      ) : tab === "watch" ? (
        <WindingDownGuardrailsTab
          cells={watchCells}
          onBrake={(cell, targetStage) => setBrakeTarget({ cell, targetStage })}
        />
      ) : tab === "migrations" ? (
        <Card className="border-border/70 bg-card/85">
          <CardHeader className="pb-2">
            <CardTitle className="text-base">Zero-Overlap Broker Switches</CardTitle>
          </CardHeader>
          <CardContent>
            {migrations.length === 0 ? (
              <p className="py-8 text-center text-sm text-muted-foreground">
                No active broker switches right now.
              </p>
            ) : (
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead>Strategy</TableHead>
                    <TableHead>From → To</TableHead>
                    <TableHead className="text-right">Old Used</TableHead>
                    <TableHead className="text-right">New Cap</TableHead>
                    <TableHead>Status</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {migrations.map((m) => (
                    <TableRow key={m.migration_id}>
                      <TableCell className="font-medium">{m.strategy_name}</TableCell>
                      <TableCell className="text-xs">
                        {m.old_broker_label} → {m.new_broker_label}
                      </TableCell>
                      <TableCell className="text-right tabular-nums">
                        {formatPaiseToInr(m.old_used_paise)}
                      </TableCell>
                      <TableCell className="text-right tabular-nums">
                        {formatPaiseToInr(m.new_cap_paise)}
                      </TableCell>
                      <TableCell>
                        <Badge variant="secondary">{m.status}</Badge>
                      </TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            )}
          </CardContent>
        </Card>
      ) : tab === "retired" ? (
        <RetiredArchiveTab items={retired} />
      ) : (
        <Card className="border-border/70 bg-card/85">
          <CardHeader className="pb-2">
            <CardTitle className="text-base">Immutable Promotion Audit Log</CardTitle>
          </CardHeader>
          <CardContent>
            {history.length === 0 ? (
              <p className="py-8 text-center text-sm text-muted-foreground">
                No promotion events recorded yet.
              </p>
            ) : (
              <div className="space-y-2">
                {history.map((item) => (
                  <div
                    key={item.event_id}
                    className="flex flex-wrap items-center justify-between gap-2 rounded-md border border-border/50 bg-background/50 px-3 py-2 text-xs"
                  >
                    <div>
                      <span className="font-medium">{item.strategy_name}</span>{" "}
                      <span className="text-muted-foreground">({item.broker_label})</span>
                      <div className="text-muted-foreground">{item.summary}</div>
                    </div>
                    <div className="text-right text-[11px] text-muted-foreground">
                      <div>{item.actor}</div>
                      <div>{item.timestamp_ist}</div>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </CardContent>
        </Card>
      )}

      {switchTarget ? (
        <SwitchBrokerModal
          cell={switchTarget}
          brokerSlots={brokerSlots}
          onClose={() => setSwitchTarget(null)}
          onConfirm={handleSwitchConfirm}
        />
      ) : null}

      {brakeTarget ? (
        <BrakeConfirmationModal
          cell={brakeTarget.cell}
          targetStage={brakeTarget.targetStage}
          onClose={() => setBrakeTarget(null)}
          onConfirm={handleBrakeConfirm}
        />
      ) : null}

      {rulesOpen ? (
        <PromotionRulesDrawer
          currentRules={rules}
          onClose={() => setRulesOpen(false)}
          onSave={handleSaveRules}
        />
      ) : null}
    </div>
  );
}
