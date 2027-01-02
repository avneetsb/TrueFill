import { useCallback, useEffect, useState } from "react";
import { Download, Lock, ReceiptIndianRupee, RotateCcw, Upload } from "lucide-react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  formatPaiseInr,
  taxAddExpense,
  taxAmendFy,
  taxCreateEntity,
  taxExportPackUrl,
  taxGetAisTisReconciliation,
  taxGetSpeculativeBreakdown,
  taxGetSummary,
  taxGetTlhRadar,
  taxImportCsv,
  taxListDiffs,
  taxListEntities,
  taxListExpenses,
  taxLockFy,
  taxResolveDiff,
  taxUploadAisTisJson,
  type AisTisVarianceRowDto,
  type BrokerBreakdownDto,
  type TaxEntityDto,
  type TaxExpenseItemDto,
  type TaxFySummaryDto,
  type TaxReconDiffDto,
  type TaxTlhOpportunityDto,
} from "@/lib/api";
import { TaxAisTisFamilyPanTab } from "./tax/TaxAisTisFamilyPanTab";
import { TaxCaPackManifest } from "./tax/TaxCaPackManifest";
import { TaxCharts } from "./tax/TaxCharts";
import { TaxEmptyOnboarding, TaxLoadingSkeleton } from "./tax/TaxEmptyAndLoadingStates";
import {
  AddExpenseModal,
  ImportCsvModal,
  ResolveDiffModal,
  TotpLockOrAmendModal,
} from "./tax/TaxModalsAndDrawers";
import { TaxReconciliationAlerts } from "./tax/TaxReconciliationAlerts";
import { TaxSpeculativeSplitTab } from "./tax/TaxSpeculativeSplitTab";
import { TaxWorksheetTable } from "./tax/TaxWorksheetTable";

export interface TaxReconDiffItem {
  diff_id: string;
  broker_name: "Dhan" | "Zerodha" | "Fyers";
  diff_kind: string;
  delta_paise: number;
  resolved: boolean;
}

export interface ItrTaxDeskProps {
  onNotify?: (msg: string) => void;
  initialFy?: string;
  initialUnresolvedDiffs?: TaxReconDiffItem[];
}

const DEFAULT_ENTITIES: TaxEntityDto[] = [
  {
    pan_entity_id: "01950000-0000-7000-8000-000000000001",
    entity_code: "PRIMARY",
    display_label: "Primary Individual",
    masked_pan: "ABCDE****F",
    openbao_secret_ref: "secret/truefill/tax/primary_pan",
    entity_type: "INDIVIDUAL",
    default_tax_regime: "NEW_115BAC",
    opted_out_44ad_prior_5y: false,
    taxpayer_surcharge_slab_bps: 0,
    ca_profile_confirmed: false,
  },
  {
    pan_entity_id: "01950000-0000-7000-8000-000000000002",
    entity_code: "HUF_FAMILY",
    display_label: "Family HUF",
    masked_pan: "PQRST****Z",
    openbao_secret_ref: "secret/truefill/tax/huf_pan",
    entity_type: "HUF",
    default_tax_regime: "NEW_115BAC",
    opted_out_44ad_prior_5y: false,
    taxpayer_surcharge_slab_bps: 0,
    ca_profile_confirmed: false,
  },
];

const DEFAULT_AIS_TIS: AisTisVarianceRowDto[] = [
  {
    category: "Dividends",
    ais_reported_paise: 400_000,
    truefill_booked_paise: 400_000,
    delta_paise: 0,
    exceeds_1_inr: false,
  },
  {
    category: "Equity Short-Term Gains",
    ais_reported_paise: 2_400_050,
    truefill_booked_paise: 2_400_000,
    delta_paise: 50,
    exceeds_1_inr: false,
  },
  {
    category: "F&O Turnover",
    ais_reported_paise: 325_000_000,
    truefill_booked_paise: 325_000_000,
    delta_paise: 0,
    exceeds_1_inr: false,
  },
];

const DEFAULT_TLH: TaxTlhOpportunityDto[] = [
  {
    isin: "INE002A01018",
    open_qty: 100,
    gain_class: "Short-Term (STCG)",
    cost_basis_paise: 14_500_000,
    market_value_paise: 12_500_000,
    unrealized_loss_paise: 2_000_000,
    estimated_tax_offset_paise: 416_000,
  },
];

function mapLegacyDiffs(items: TaxReconDiffItem[]): TaxReconDiffDto[] {
  return items.map((d) => ({
    diff_id: d.diff_id,
    broker_id: d.broker_name === "Dhan" ? 1 : d.broker_name === "Fyers" ? 3 : 2,
    diff_kind: d.diff_kind,
    delta_paise: d.delta_paise,
    details_json: {},
    resolved: d.resolved,
    resolution_action: d.resolved ? "MARK_REVIEWED" : null,
    resolved_by_note: null,
  }));
}

const INITIAL_LEGACY_DIFFS: TaxReconDiffItem[] = [
  {
    diff_id: "diff-01",
    broker_name: "Zerodha",
    diff_kind: "AMOUNT_DIFF_GT_1INR",
    delta_paise: 1500,
    resolved: false,
  },
];

/**
 * Tax & ITR Desk (`/tax`, shortcut `g 0`, Paper Page 11 screens `11.1–11.9`):
 * - Server-computed integer Paise(i64) Indian ITR KPIs formatted strictly via `formatPaiseInr`
 * - STCG/LTCG pre/post-Budget 2024 split, ICAI turnover vs Sec 44AB gauge, Q1–Q4 Advance Tax
 * - Speculative intraday vs Non-Speculative F&O/MCX segregation & broker breakdown
 * - 3-Broker CSV Reconciliation (Max 50 MiB) with dry-run preview & mandatory diff audit notes
 * - Offline AIS/TIS JSON reconciliation (`±₹1.00` highlight) & masked Family/HUF PAN switcher
 * - Read-only March Tax-Loss Harvesting (TLH) Radar (zero manual trade buttons)
 * - 6-Digit Phone Code (Authenticator App) FY Lock / Amend & signed 8-file CA ZIP manifest.
 */
export function ItrTaxDesk({
  onNotify,
  initialFy = "FY2025-26",
  initialUnresolvedDiffs = INITIAL_LEGACY_DIFFS,
}: ItrTaxDeskProps) {
  const [fyLabel, setFyLabel] = useState(initialFy);
  const [entityCode, setEntityCode] = useState("PRIMARY");
  const [entities, setEntities] = useState<TaxEntityDto[]>(DEFAULT_ENTITIES);
  const [summary, setSummary] = useState<TaxFySummaryDto | null>(null);
  const [diffs, setDiffs] = useState<TaxReconDiffDto[]>(() => mapLegacyDiffs(initialUnresolvedDiffs));
  const [expenses, setExpenses] = useState<TaxExpenseItemDto[]>([]);
  const [aisRows, setAisRows] = useState<AisTisVarianceRowDto[]>(DEFAULT_AIS_TIS);
  const [aisClean, setAisClean] = useState(true);
  const [tlh, setTlh] = useState<TaxTlhOpportunityDto[]>(DEFAULT_TLH);
  const [loading, setLoading] = useState(false);

  // Speculative breakdown hydrated from API or baseline defaults for SSR.
  const [specNet, setSpecNet] = useState(12_450_000);
  const [specTurn, setSpecTurn] = useState(48_900_000);
  const [nonSpecNet, setNonSpecNet] = useState(64_200_000);
  const [nonSpecTurn, setNonSpecTurn] = useState(325_000_000);
  const [sttDeducted, setSttDeducted] = useState(3_150_000);

  // Active section tab (`overview`, `worksheet`, `split`, `ais`, `manifest`).
  const [activeTab, setActiveTab] = useState<"overview" | "worksheet" | "split" | "ais" | "manifest">("overview");

  // Modals
  const [showImportModal, setShowImportModal] = useState(false);
  const [showExpenseModal, setShowExpenseModal] = useState(false);
  const [resolvingDiff, setResolvingDiff] = useState<TaxReconDiffDto | null>(null);
  const [totpModalMode, setTotpModalMode] = useState<"lock" | "amend" | null>(null);
  const [inlineTotp, setInlineTotp] = useState("");
  const [lockError, setLockError] = useState<string | null>(null);
  const [lockedVersion, setLockedVersion] = useState(0);

  const hydrate = useCallback(async () => {
    if (typeof window === "undefined") return;
    setLoading(true);
    try {
      const [entRes, sumRes, diffRes, expRes, specRes, aisRes, tlhRes] = await Promise.allSettled([
        taxListEntities(),
        taxGetSummary(fyLabel, entityCode),
        taxListDiffs(fyLabel, entityCode, "ALL"),
        taxListExpenses(fyLabel, entityCode),
        taxGetSpeculativeBreakdown(fyLabel, entityCode),
        taxGetAisTisReconciliation(fyLabel, entityCode),
        taxGetTlhRadar(fyLabel, entityCode),
      ]);
      if (entRes.status === "fulfilled" && entRes.value.entities.length > 0) {
        setEntities(entRes.value.entities);
      }
      if (sumRes.status === "fulfilled") {
        setSummary(sumRes.value);
        setLockedVersion(sumRes.value.locked_version);
      }
      if (diffRes.status === "fulfilled") {
        setDiffs(diffRes.value.diffs);
      }
      if (expRes.status === "fulfilled") {
        setExpenses(expRes.value.expenses);
      }
      if (specRes.status === "fulfilled") {
        setSpecNet(specRes.value.speculative_intraday_net_paise);
        setSpecTurn(specRes.value.speculative_icai_turnover_paise);
        setNonSpecNet(specRes.value.non_speculative_fno_mcx_net_paise);
        setNonSpecTurn(specRes.value.non_speculative_icai_turnover_paise);
        setSttDeducted(specRes.value.stt_deducted_36_1_xv_paise);
      }
      if (aisRes.status === "fulfilled" && aisRes.value.rows.length > 0) {
        setAisRows(aisRes.value.rows);
        setAisClean(aisRes.value.reconciled_clean);
      }
      if (tlhRes.status === "fulfilled" && tlhRes.value.opportunities.length > 0) {
        setTlh(tlhRes.value.opportunities);
      }
    } finally {
      setLoading(false);
    }
  }, [entityCode, fyLabel]);

  useEffect(() => {
    void hydrate();
  }, [hydrate]);

  const blockingCount = diffs.filter((d) => !d.resolved).length;
  const stcgTotal = summary
    ? summary.stcg_pre_budget_paise + summary.stcg_post_budget_paise
    : 2_400_000;
  const ltcgTotal = summary
    ? summary.ltcg_pre_budget_paise + summary.ltcg_post_budget_paise
    : 5_000_000;
  const turnoverTotal = summary ? summary.total_icai_turnover_paise : 373_900_000;
  const thresholdPaise = summary ? summary.sec_44ab_threshold_paise : 100_000_000_000;
  const advInterest = summary ? summary.total_advance_tax_interest_paise : 0;
  const brokerBreakdowns: BrokerBreakdownDto[] = summary?.broker_breakdowns ?? [];
  const snapshotState = summary?.snapshot_state ?? (lockedVersion > 0 ? "LOCKED" : "DRAFT");
  const isLocked = snapshotState === "LOCKED";

  const handleLockFy = async (code: string, reason = "FY locked by owner", itrAck?: string) => {
    if (blockingCount > 0) {
      setLockError(
        `Resolve ${blockingCount} highlighted reconciliation diff(s) before locking ${fyLabel}.`,
      );
      return;
    }
    if (code.trim().length !== 6) {
      setLockError("Enter a valid 6-Digit Phone Code (Authenticator App) to lock this Financial Year.");
      return;
    }
    setLockError(null);
    try {
      const res = await taxLockFy(fyLabel, code, {
        reason,
        itr_ack_number: itrAck,
        entity: entityCode,
      });
      setLockedVersion(res.version_num);
      onNotify?.(`${fyLabel} locked cleanly at v${res.version_num} with SHA-256 signed CA manifest.`);
      await hydrate();
    } catch (err) {
      setLockError(err instanceof Error ? err.message : "FY lock failed");
    }
  };

  const handleAmendFy = async (code: string, reason: string) => {
    setLockError(null);
    try {
      await taxAmendFy(fyLabel, code, { reason, entity: entityCode });
      onNotify?.(`${fyLabel} reopened for amendment revision.`);
      await hydrate();
    } catch (err) {
      setLockError(err instanceof Error ? err.message : "FY amendment failed");
    }
  };

  const hasZeroFills =
    summary !== null &&
    summary.total_icai_turnover_paise === 0 &&
    summary.stcg_pre_budget_paise === 0 &&
    summary.stcg_post_budget_paise === 0 &&
    summary.ltcg_pre_budget_paise === 0 &&
    summary.ltcg_post_budget_paise === 0 &&
    diffs.length === 0;

  return (
    <div className="space-y-6" data-testid="itr-tax-desk-view">
      {/* Header & Global Controls */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="flex items-center gap-2 text-lg font-semibold">
            <ReceiptIndianRupee className="h-5 w-5 text-primary" />
            Tax &amp; ITR Desk (Live Real-Money Trades Only)
          </h2>
          <p className="text-xs text-muted-foreground">
            Exact cross-broker Indian FIFO accounting, ICAI turnover audit tracker, Advance Tax
            installments, and CA-ready 8-file signed export pack.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2 text-xs">
          <label className="flex items-center gap-1.5">
            <span className="font-medium">PAN Entity</span>
            <select
              aria-label="Select PAN Entity"
              value={entityCode}
              onChange={(e) => setEntityCode(e.target.value)}
              className="rounded border bg-background px-2 py-1"
            >
              {entities.map((ent) => (
                <option key={ent.entity_code} value={ent.entity_code}>
                  {ent.display_label} ({ent.masked_pan})
                </option>
              ))}
            </select>
          </label>

          <label className="flex items-center gap-1.5">
            <span className="font-medium">Financial Year</span>
            <select
              aria-label="Select Financial Year"
              value={fyLabel}
              onChange={(e) => setFyLabel(e.target.value)}
              className="rounded border bg-background px-2 py-1"
            >
              <option value="FY2025-26">FY2025-26</option>
              <option value="FY2024-25">FY2024-25</option>
              <option value="FY2026-27">FY2026-27</option>
            </select>
          </label>

          <Button size="sm" variant="outline" onClick={() => setShowImportModal(true)}>
            <Upload className="h-3.5 w-3.5" /> Import CSV
          </Button>

          <a
            href={taxExportPackUrl(fyLabel, entityCode)}
            className="inline-flex items-center gap-1.5 rounded bg-primary px-3 py-1.5 font-medium text-primary-foreground hover:opacity-90"
          >
            <Download className="h-3.5 w-3.5" /> Download 8-File CA ZIP
          </a>
        </div>
      </div>

      {/* Section Tab Switcher */}
      <div className="flex flex-wrap gap-1 border-b pb-2 text-xs">
        {[
          { id: "overview", label: "Overview" },
          { id: "worksheet", label: "Brokers & Expenses" },
          { id: "split", label: "Speculative Split" },
          { id: "ais", label: "AIS / TIS & Family PAN" },
          { id: "manifest", label: "8-File CA Pack" },
        ].map((tab) => (
          <button
            key={tab.id}
            type="button"
            onClick={() => setActiveTab(tab.id as typeof activeTab)}
            className={`rounded px-3 py-1.5 font-medium transition ${
              activeTab === tab.id
                ? "bg-primary text-primary-foreground"
                : "text-muted-foreground hover:bg-muted"
            }`}
          >
            {tab.label}
          </button>
        ))}
      </div>

      {lockError && (
        <Alert variant="destructive" data-testid="tax-lock-error">
          <AlertTitle>FY Lock Blocked</AlertTitle>
          <AlertDescription>{lockError}</AlertDescription>
        </Alert>
      )}

      {loading && !summary && <TaxLoadingSkeleton />}

      {hasZeroFills && (
        <TaxEmptyOnboarding fyLabel={fyLabel} onImportClick={() => setShowImportModal(true)} />
      )}

      {/* Server-Computed Capital Gains & ICAI Turnover KPIs */}
      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <Card>
          <CardHeader className="pb-2">
            <CardDescription>Short-Term Gains (Sec 111A)</CardDescription>
            <CardTitle className="font-mono text-xl">{formatPaiseInr(stcgTotal)}</CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">
            Post-23 Jul 2024 rate: 20% (STT strictly excluded)
          </CardContent>
        </Card>
        <Card>
          <CardHeader className="pb-2">
            <CardDescription>Long-Term Gains (Sec 112A)</CardDescription>
            <CardTitle className="font-mono text-xl">{formatPaiseInr(ltcgTotal)}</CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">
            ₹1,25,000 annual exemption applied higher-rate-first
          </CardContent>
        </Card>
        <Card>
          <CardHeader className="pb-2">
            <CardDescription>ICAI Business Turnover vs Sec 44AB</CardDescription>
            <CardTitle className="font-mono text-xl">{formatPaiseInr(turnoverTotal)}</CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-emerald-600">
            {((turnoverTotal * 100) / thresholdPaise).toFixed(1)}% of ₹10 Cr digital audit threshold
          </CardContent>
        </Card>
        <Card>
          <CardHeader className="pb-2">
            <CardDescription>Advance Tax &amp; Sec 234B/234C</CardDescription>
            <CardTitle className="font-mono text-xl">{formatPaiseInr(advInterest)}</CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">
            Q1 15% · Q2 45% · Q3 75% · Q4 100% schedule
          </CardContent>
        </Card>
      </div>

      {/* Overview & Contextual Sections (default renders full summary for SSR compatibility) */}
      {(activeTab === "overview" || activeTab === "worksheet") && (
        <TaxCharts
          totalIcaiTurnoverPaise={turnoverTotal}
          sec44abThresholdPaise={thresholdPaise}
          sec44abAlert={summary?.sec_44ab_alert ?? "CLEAR"}
          stcgPreBudgetPaise={summary?.stcg_pre_budget_paise ?? 0}
          stcgPostBudgetPaise={summary?.stcg_post_budget_paise ?? 2_400_000}
          ltcgPreBudgetPaise={summary?.ltcg_pre_budget_paise ?? 0}
          ltcgPostBudgetPaise={summary?.ltcg_post_budget_paise ?? 5_000_000}
          quarters={summary?.advance_tax_quarters ?? []}
        />
      )}

      {(activeTab === "overview" || activeTab === "split") && (
        <TaxSpeculativeSplitTab
          speculativeNetPaise={specNet}
          speculativeTurnoverPaise={specTurn}
          nonSpeculativeNetPaise={nonSpecNet}
          nonSpeculativeTurnoverPaise={nonSpecTurn}
          sttDeductedPaise={sttDeducted}
        />
      )}

      {activeTab === "worksheet" && (
        <TaxWorksheetTable
          fyLabel={fyLabel}
          brokerBreakdowns={brokerBreakdowns}
          expenses={expenses}
          onOpenAddExpense={() => setShowExpenseModal(true)}
        />
      )}

      {activeTab === "overview" && (
        <div className="grid gap-4 lg:grid-cols-2">
          <Card>
            <CardHeader>
              <CardTitle className="flex items-center gap-2 text-base">
                <Upload className="h-4 w-4" /> 3-Broker CSV Reconciliation (Max 50 MiB)
              </CardTitle>
              <CardDescription>
                Upload Zerodha, Dhan, or Fyers tradebook CSVs; differences above ₹1.00 block FY lock.
              </CardDescription>
            </CardHeader>
            <CardContent className="space-y-4">
              <TaxReconciliationAlerts
                fyLabel={fyLabel}
                diffs={diffs}
                onSelectDiffToResolve={(diff) => setResolvingDiff(diff)}
              />

              <div className="flex flex-wrap items-end gap-2 border-t pt-3">
                <div className="flex-1 space-y-1">
                  <Label htmlFor="tax-lock-totp">
                    6-Digit Phone Code (Authenticator App) to {isLocked ? "Amend" : "Lock"} {fyLabel}
                  </Label>
                  <Input
                    id="tax-lock-totp"
                    value={inlineTotp}
                    onChange={(e) => setInlineTotp(e.target.value)}
                    placeholder="123456"
                    maxLength={6}
                  />
                </div>
                {isLocked ? (
                  <Button
                    size="sm"
                    variant="outline"
                    onClick={() => setTotpModalMode("amend")}
                  >
                    <RotateCcw className="h-3.5 w-3.5" /> Amend {fyLabel}
                  </Button>
                ) : (
                  <Button size="sm" onClick={() => void handleLockFy(inlineTotp)}>
                    <Lock className="h-3.5 w-3.5" /> Lock {fyLabel}
                  </Button>
                )}
              </div>
              {lockedVersion > 0 && (
                <p className="text-xs font-medium text-emerald-600">
                  Snapshot locked at version v{lockedVersion} — immutable CA ZIP ready.
                </p>
              )}
            </CardContent>
          </Card>

          <Card>
            <CardHeader>
              <CardTitle className="text-base">March Tax-Loss Harvesting (TLH) Radar</CardTitle>
              <CardDescription>
                Strictly informational read-only candidates (zero automatic or manual trade buttons).
              </CardDescription>
            </CardHeader>
            <CardContent className="space-y-2">
              {tlh.map((t) => (
                <div
                  key={t.isin}
                  className="flex flex-wrap items-center justify-between gap-2 rounded border px-3 py-2 text-xs"
                >
                  <div>
                    <p className="font-semibold">
                      {t.isin}{" "}
                      <Badge variant="secondary" className="ml-1">
                        {t.gain_class}
                      </Badge>
                    </p>
                    <p className="text-muted-foreground">
                      Qty {t.open_qty} · Unrealized Loss{" "}
                      <span className="font-mono">{formatPaiseInr(t.unrealized_loss_paise)}</span>
                    </p>
                  </div>
                  <span className="font-mono font-semibold text-emerald-600">
                    Est. Offset {formatPaiseInr(t.estimated_tax_offset_paise)}
                  </span>
                </div>
              ))}
            </CardContent>
          </Card>
        </div>
      )}

      {activeTab === "ais" && (
        <TaxAisTisFamilyPanTab
          fyLabel={fyLabel}
          entities={entities}
          activeEntityCode={entityCode}
          aisRows={aisRows}
          reconciledClean={aisClean}
          onSelectEntity={(code) => setEntityCode(code)}
          onOpenCreateEntity={() => {
            void (async () => {
              try {
                await taxCreateEntity({
                  entity_code: `ENTITY_${entities.length + 1}`,
                  display_label: `Family Member ${entities.length + 1}`,
                  masked_pan: "LMNOP****K",
                  openbao_secret_ref: `secret/truefill/tax/entity_${entities.length + 1}_pan`,
                  entity_type: "INDIVIDUAL",
                  default_tax_regime: "NEW_115BAC",
                });
                onNotify?.("Masked PAN entity created.");
                await hydrate();
              } catch (err) {
                setLockError(err instanceof Error ? err.message : "Could not create entity");
              }
            })();
          }}
          onUploadAisTisFile={(jsonText) => {
            void (async () => {
              try {
                await taxUploadAisTisJson(fyLabel, jsonText, entityCode);
                onNotify?.("AIS/TIS JSON reconciled cleanly.");
                await hydrate();
              } catch (err) {
                setLockError(err instanceof Error ? err.message : "AIS/TIS upload failed");
              }
            })();
          }}
        />
      )}

      {activeTab === "manifest" && (
        <TaxCaPackManifest
          fyLabel={fyLabel}
          entityCode={entityCode}
          snapshotState={snapshotState}
          lastManifestSha256={summary?.last_manifest_sha256 ?? null}
          snapshots={summary?.snapshots ?? []}
          onCopy={onNotify}
        />
      )}

      {/* Modals */}
      {showImportModal && (
        <ImportCsvModal
          fyLabel={fyLabel}
          onClose={() => setShowImportModal(false)}
          onPreview={async (csvText, format) => {
            const res = await taxImportCsv(fyLabel, csvText, {
              format,
              entity: entityCode,
              preview: true,
            });
            return res.preview ?? null;
          }}
          onCommit={async (csvText, format) => {
            const res = await taxImportCsv(fyLabel, csvText, {
              format,
              entity: entityCode,
            });
            onNotify?.(
              `Imported ${res.inserted} fills (${res.skipped_duplicates} duplicates skipped, ${res.new_diffs} diffs).`,
            );
            await hydrate();
          }}
        />
      )}

      {showExpenseModal && (
        <AddExpenseModal
          fyLabel={fyLabel}
          onClose={() => setShowExpenseModal(false)}
          onSubmit={async (payload) => {
            await taxAddExpense(fyLabel, { ...payload, entity: entityCode });
            onNotify?.("Business expense recorded.");
            await hydrate();
          }}
        />
      )}

      {resolvingDiff && (
        <ResolveDiffModal
          diff={resolvingDiff}
          onClose={() => setResolvingDiff(null)}
          onResolve={async (action, note) => {
            await taxResolveDiff(fyLabel, resolvingDiff.diff_id, {
              action,
              note,
              entity: entityCode,
            });
            onNotify?.("Reconciliation variance resolved and logged.");
            await hydrate();
          }}
        />
      )}

      {totpModalMode && (
        <TotpLockOrAmendModal
          mode={totpModalMode}
          fyLabel={fyLabel}
          onClose={() => setTotpModalMode(null)}
          onConfirm={async (code, reason, itrAck) => {
            if (totpModalMode === "lock") {
              await handleLockFy(code, reason, itrAck);
            } else {
              await handleAmendFy(code, reason);
            }
          }}
        />
      )}
    </div>
  );
}
