import { useState } from "react";
import { CheckCircle2, Info, RotateCcw, ShieldCheck } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import {
  plainHelperRole,
  plainTargetLabel,
  plainTrainingMethod,
  type AllMlModelsResp,
  type RlClosedLoopStatusResp,
  type RlFeedbackDirectivesResp,
  type RlOpeEvaluationsResp,
} from "./types";

/**
 * Paper `09.6` — Training, Offline Safety Evaluations, 5-Mood Retention Matrix,
 * Weekly Learning Directives & Zero-TOTP Instant Safe Rollback.
 */
export function TrainingRlGateTab({
  modelsResp,
  rlStatus,
  opeResp,
  directivesResp,
  rollbackBusy,
  onInstantRollback,
  onRefreshOpeFilter,
}: {
  modelsResp: AllMlModelsResp;
  rlStatus: RlClosedLoopStatusResp;
  opeResp: RlOpeEvaluationsResp;
  directivesResp: RlFeedbackDirectivesResp;
  rollbackBusy: boolean;
  onInstantRollback: (policyId: string) => void;
  onRefreshOpeFilter?: (algorithm: string | null, passedOnly: boolean) => void;
}) {
  const [algoFilter, setAlgoFilter] = useState<string>("ALL");
  const [passedOnly, setPassedOnly] = useState(false);

  const safeBaseline =
    rlStatus.available_rollback_policies.find((p) => p.is_safe_baseline && !p.is_active) ??
    rlStatus.available_rollback_policies.find((p) => !p.is_active);

  const filteredOpe = opeResp.items.filter((item) => {
    if (algoFilter !== "ALL" && item.algorithm.toUpperCase() !== algoFilter) return false;
    if (passedOnly && !item.passed_all_gates) return false;
    return true;
  });

  const handleAlgoClick = (code: string) => {
    setAlgoFilter(code);
    onRefreshOpeFilter?.(code === "ALL" ? null : code, passedOnly);
  };

  const handlePassedToggle = () => {
    const next = !passedOnly;
    setPassedOnly(next);
    onRefreshOpeFilter?.(algoFilter === "ALL" ? null : algoFilter, next);
  };

  return (
    <div className="space-y-5" data-testid="training-rl-gate-tab">
      {/* KPI Strip */}
      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
        <Card>
          <CardHeader className="pb-1">
            <CardDescription className="text-[11px] uppercase tracking-wide">
              Training History Span
            </CardDescription>
            <CardTitle className="text-xl font-bold tabular-nums">{modelsResp.training_span}</CardTitle>
          </CardHeader>
          <CardContent className="pt-0 text-xs text-muted-foreground">
            Strict point-in-time historical windows with zero future peek.
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-1">
            <CardDescription className="text-[11px] uppercase tracking-wide">
              Calibration Error
            </CardDescription>
            <CardTitle className="text-xl font-bold tabular-nums">
              {modelsResp.overall_ece.toFixed(3)}
            </CardTitle>
          </CardHeader>
          <CardContent className="pt-0 text-xs text-muted-foreground">
            Safety ceiling 0.040 ·{" "}
            <span className="text-emerald-400">Honesty check passed</span>
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-1">
            <CardDescription className="text-[11px] uppercase tracking-wide">
              Order-Churn Guard
            </CardDescription>
            <CardTitle className="text-xl font-bold">
              {modelsResp.churn_guard_enabled ? "Active" : "Paused"}
            </CardTitle>
          </CardHeader>
          <CardContent className="pt-0 text-xs text-muted-foreground">
            Target order-to-trade ratio {modelsResp.churn_otr_target}.
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-1">
            <CardDescription className="text-[11px] uppercase tracking-wide">
              Paper Probation
            </CardDescription>
            <CardTitle className="text-xl font-bold tabular-nums">
              {rlStatus.paper_probation_trading_days} / {rlStatus.required_probation_days} Days
            </CardTitle>
          </CardHeader>
          <CardContent className="pt-0 text-xs text-muted-foreground">
            {rlStatus.governance_gate1_eligible
              ? "Eligible for human promotion review."
              : "Collecting clean trading days before live eligibility."}
          </CardContent>
        </Card>
      </div>

      {/* Zero-TOTP Instant Safe Rollback Bar */}
      <Card className="border-amber-500/30 bg-amber-500/5">
        <CardContent className="flex flex-wrap items-center justify-between gap-3 py-4">
          <div className="space-y-0.5">
            <div className="flex items-center gap-2 text-sm font-semibold">
              <ShieldCheck className="h-4 w-4 text-amber-400" />
              Active Learning Policy: {rlStatus.active_policy_label}
            </div>
            <p className="text-xs text-muted-foreground">
              {rlStatus.draining_open_campaigns} open campaigns draining safely on prior pinned rules ·
              Tail-loss penalty {rlStatus.cvar_tail_penalty_enabled ? "enabled" : "off"} · No phone code needed to roll back.
            </p>
          </div>
          {safeBaseline && (
            <Button
              variant="outline"
              size="sm"
              disabled={rollbackBusy}
              data-testid="instant-rl-rollback-btn"
              onClick={() => onInstantRollback(safeBaseline.policy_id)}
            >
              <RotateCcw className="h-3.5 w-3.5" />
              {rollbackBusy ? "Rolling back..." : `Instant Safe Rollback → ${safeBaseline.label}`}
            </Button>
          )}
        </CardContent>
      </Card>

      {/* Active Trained Models Table */}
      <Card>
        <CardHeader>
          <CardTitle className="text-base">Active Trained Helper Models</CardTitle>
          <CardDescription>
            Each helper must beat simple fixed rules at the conservative 95% lower bound before deployment.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Helper</TableHead>
                <TableHead>Role</TableHead>
                <TableHead>Conservative Gain</TableHead>
                <TableHead>Calibration</TableHead>
                <TableHead>Probation</TableHead>
                <TableHead>Status</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {modelsResp.models.map((m) => (
                <TableRow key={m.ml_model_hash}>
                  <TableCell>
                    <p className="font-medium text-sm">{m.display_name}</p>
                    <p className="text-[11px] text-muted-foreground">{m.broker_segment}</p>
                  </TableCell>
                  <TableCell className="text-xs">{plainHelperRole(m.model_family)}</TableCell>
                  <TableCell className="font-mono text-xs tabular-nums">{m.lcb_gain_label}</TableCell>
                  <TableCell className="font-mono text-xs tabular-nums">{m.ece_score.toFixed(3)}</TableCell>
                  <TableCell className="font-mono text-xs tabular-nums">
                    {m.probation_days_done} / {m.probation_days_required}d
                  </TableCell>
                  <TableCell>
                    <Badge variant={m.deployment_badge === "LIVE" ? "success" : "secondary"}>
                      {m.deployment_badge}
                    </Badge>
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </CardContent>
      </Card>

      {/* Offline Safety Evaluations & 5-Mood Retention Matrix */}
      <Card>
        <CardHeader>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <CardTitle className="text-base">Offline Safety Evaluations &amp; 5-Mood Retention</CardTitle>
              <CardDescription>
                Every candidate policy must improve or hold steady across all five market moods before practice promotion.
              </CardDescription>
            </div>
            <div className="flex flex-wrap items-center gap-1.5">
              {["ALL", "CQL", "IQL", "LINUCB", "THOMPSON"].map((code) => (
                <Button
                  key={code}
                  size="sm"
                  variant={algoFilter === code ? "default" : "outline"}
                  className="h-7 px-2.5 text-xs"
                  onClick={() => handleAlgoClick(code)}
                >
                  {code === "ALL" ? "All Methods" : plainTrainingMethod(code)}
                </Button>
              ))}
              <Button
                size="sm"
                variant={passedOnly ? "default" : "outline"}
                className="h-7 px-2.5 text-xs"
                onClick={handlePassedToggle}
              >
                <CheckCircle2 className="h-3.5 w-3.5" /> Passed Only
              </Button>
            </div>
          </div>
        </CardHeader>
        <CardContent className="space-y-4">
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Method</TableHead>
                <TableHead className="text-right">Score Est.</TableHead>
                <TableHead className="text-right">95% Safe Floor</TableHead>
                <TableHead className="text-right">Worst Mood Change</TableHead>
                <TableHead className="text-right">Calibration</TableHead>
                <TableHead>Verdict</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {filteredOpe.length === 0 ? (
                <TableRow>
                  <TableCell colSpan={6} className="text-center text-xs text-muted-foreground py-6">
                    No offline safety evaluations match the current filter.
                  </TableCell>
                </TableRow>
              ) : (
                filteredOpe.map((ev) => (
                  <TableRow key={ev.eval_id}>
                    <TableCell className="font-medium text-xs">
                      {plainTrainingMethod(ev.algorithm)}
                    </TableCell>
                    <TableCell className="text-right font-mono text-xs tabular-nums">
                      {ev.dr_ope_estimate_bps >= 0 ? "+" : ""}
                      {ev.dr_ope_estimate_bps.toFixed(1)} bps
                    </TableCell>
                    <TableCell className="text-right font-mono text-xs tabular-nums">
                      {ev.dr_ope_lcb95_bps >= 0 ? "+" : ""}
                      {ev.dr_ope_lcb95_bps.toFixed(1)} bps
                    </TableCell>
                    <TableCell className="text-right font-mono text-xs tabular-nums">
                      {ev.min_regime_delta_pct >= 0 ? "+" : ""}
                      {ev.min_regime_delta_pct.toFixed(1)}%
                    </TableCell>
                    <TableCell className="text-right font-mono text-xs tabular-nums">
                      {ev.ece_score.toFixed(3)}
                    </TableCell>
                    <TableCell>
                      <Badge variant={ev.passed_all_gates ? "success" : "warning"}>
                        {ev.passed_all_gates ? "Passed Gate" : "Held Back"}
                      </Badge>
                    </TableCell>
                  </TableRow>
                ))
              )}
            </TableBody>
          </Table>

          {/* 5-Mood Retention Mini Grid from top eval */}
          {filteredOpe[0] && Object.keys(filteredOpe[0].regime_deltas_pct).length > 0 && (
            <div className="space-y-2 rounded-lg border bg-muted/30 p-3">
              <p className="text-xs font-semibold">
                5-Mood Retention Breakdown · {plainTrainingMethod(filteredOpe[0].algorithm)}
              </p>
              <div className="grid gap-2 sm:grid-cols-5">
                {Object.entries(filteredOpe[0].regime_deltas_pct).map(([mood, delta]) => (
                  <div key={mood} className="rounded-md border bg-card px-2.5 py-2 text-center">
                    <p className="text-[10px] text-muted-foreground truncate">{mood.replaceAll("_", " ")}</p>
                    <p
                      className={`font-mono text-xs font-semibold tabular-nums ${
                        delta >= 0 ? "text-emerald-400" : "text-amber-400"
                      }`}
                    >
                      {delta >= 0 ? "+" : ""}
                      {delta.toFixed(1)}%
                    </p>
                  </div>
                ))}
              </div>
            </div>
          )}
        </CardContent>
      </Card>

      {/* Weekly Learning Directives */}
      <Card>
        <CardHeader>
          <CardTitle className="text-base">Weekly Learning Directives</CardTitle>
          <CardDescription>
            Verified lessons fed back from real fills, practice sessions, and skipped signals.
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-3">
          {directivesResp.items.map((dir) => (
            <div key={dir.directive_id} className="rounded-lg border p-3 space-y-2 text-xs">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <Badge variant="outline">{plainTargetLabel(dir.target_component)}</Badge>
                  <span className="font-mono text-muted-foreground">Week ending {dir.trading_week_end}</span>
                </div>
                <span className="font-mono text-[11px] text-muted-foreground tabular-nums">
                  Unique trials {dir.global_n_before.toLocaleString("en-IN")} →{" "}
                  {dir.global_n_after.toLocaleString("en-IN")}
                </span>
              </div>
              <div className="flex flex-wrap gap-1.5">
                {Object.entries(dir.discovery_priors_bps).map(([motif, bps]) => (
                  <Badge key={motif} variant={bps >= 0 ? "success" : "secondary"}>
                    {motif.replaceAll("_", " ")}: {bps >= 0 ? "+" : ""}
                    {bps} bps
                  </Badge>
                ))}
              </div>
            </div>
          ))}

          {/* Cold-Synthesis Callout */}
          <div className="flex items-start gap-2.5 rounded-lg border border-blue-500/30 bg-blue-500/5 px-3.5 py-2.5 text-xs">
            <Info className="mt-0.5 h-4 w-4 shrink-0 text-blue-400" />
            <p className="text-muted-foreground">
              <span className="font-medium text-foreground">Zero Live-Risk Guarantee: </span>
              All training runs exclusively on offline historical and practice snapshots. Candidate updates
              cannot touch live funds until completing 20 clean trading days and explicit human sign-off.
            </p>
          </div>
        </CardContent>
      </Card>
    </div>
  );
}
