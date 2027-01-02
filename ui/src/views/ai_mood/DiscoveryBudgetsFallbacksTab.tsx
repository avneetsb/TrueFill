import { useState } from "react";
import { AlertTriangle, Cpu, PauseCircle, PlayCircle, RefreshCw, ShieldCheck } from "lucide-react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { ActiveLocalAiCallout } from "@/views/LocalAiEnginePanel";
import { SuddenShiftTriggerCurveSvg } from "./AiMoodCharts";
import {
  plainHealthBadge,
  type AutoFactoryConfig,
  type AutoFactoryStatusResp,
  type ComputeStatusResp,
  type CurrentRegimeResp,
  type MlModelScorecard,
} from "./types";

/**
 * Paper `09.2` + `09.7` — Edge Fallbacks, Overnight Discovery Control,
 * Nightly Budgets, 64 GB Local AI RAM Gate & Inline Reset Paused Helper trigger.
 */
export function DiscoveryBudgetsFallbacksTab({
  regime,
  models,
  autoFactory,
  compute,
  localAiPreset,
  localAiModel,
  localAiReachable,
  localAiBaseUrl,
  toggleBusy,
  budgetBusy,
  budgetError,
  onToggleDiscovery,
  onSaveBudgets,
  onInspectShiftLog,
  onOpenResetModal,
  onRetryHealthCheck,
  onConfigureLocalAi,
}: {
  regime: CurrentRegimeResp;
  models: MlModelScorecard[];
  autoFactory: AutoFactoryStatusResp;
  compute: ComputeStatusResp;
  localAiPreset: "splash" | "omlx" | "openai_compatible" | "disabled";
  localAiModel: string;
  localAiReachable: boolean;
  localAiBaseUrl: string;
  toggleBusy: boolean;
  budgetBusy: boolean;
  budgetError: string | null;
  onToggleDiscovery: (enabled: boolean) => void;
  onSaveBudgets: (patch: Partial<AutoFactoryConfig>) => void;
  onInspectShiftLog: () => void;
  onOpenResetModal: (model: MlModelScorecard) => void;
  onRetryHealthCheck: (modelHash: string) => void;
  onConfigureLocalAi?: () => void;
}) {
  const [maxTrials, setMaxTrials] = useState(autoFactory.config.max_trials_per_night);
  const [maxGpuHours, setMaxGpuHours] = useState(autoFactory.config.max_gpu_hours);
  const [maxShadowSlots, setMaxShadowSlots] = useState(autoFactory.config.max_shadow_slots);
  const [preemptIst, setPreemptIst] = useState(autoFactory.config.preempt_before_open_ist);

  const degradedModels = models.filter((m) => m.health_state !== "HEALTHY");
  const shockPct = Math.round(regime.changepoint_prob * 100);
  const isPaused = !autoFactory.config.autonomy_enabled;

  return (
    <div className="space-y-5" data-testid="discovery-budgets-fallbacks-tab">
      {/* Paper 09.2 — Sudden Shift Alert & 2-Hour Curve */}
      <Card className={regime.shock_bypass_active ? "border-rose-500/40" : ""}>
        <CardHeader>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <CardTitle className="text-base">Sudden Shift Protection Trace</CardTitle>
              <CardDescription>
                Monitors rapid price shocks and immediately shifts back to safe simple rules if the line crosses{" "}
                {regime.shock_threshold_pct}%.
              </CardDescription>
            </div>
            <div className="flex items-center gap-2">
              <Badge variant={regime.shock_bypass_active ? "destructive" : "success"}>
                {regime.shock_bypass_active ? "Safe Rules Active" : `Calm · ${shockPct}%`}
              </Badge>
              <Button variant="outline" size="sm" onClick={onInspectShiftLog}>
                Inspect Shift Log
              </Button>
            </div>
          </div>
        </CardHeader>
        <CardContent>
          <SuddenShiftTriggerCurveSvg
            points={regime.shock_curve_2h}
            thresholdPct={regime.shock_threshold_pct}
          />
        </CardContent>
      </Card>

      {/* Paper 09.2 — Model Drift & Paused Helper Recovery */}
      <div className="grid gap-4 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle className="text-base">Live Priority &amp; Compute Yield</CardTitle>
            <CardDescription>
              Overnight discovery pauses automatically whenever live trading needs full machine speed.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-3 text-xs">
            <div className="flex items-center justify-between rounded-lg border px-3 py-2.5">
              <span>Live Trading Priority</span>
              <Badge variant={autoFactory.paused_for_live_priority ? "warning" : "success"}>
                {autoFactory.paused_for_live_priority ? "Yielding Compute" : "Clear Window"}
              </Badge>
            </div>
            <div className="flex items-center justify-between rounded-lg border px-3 py-2.5">
              <span>Allowed Overnight Window</span>
              <span className="font-mono">{autoFactory.allowed_window_ist || "16:30 – 08:30 IST"}</span>
            </div>
            <div className="flex items-center justify-between rounded-lg border px-3 py-2.5">
              <span>Weekly Machine Hours</span>
              <span className="font-mono tabular-nums">
                {autoFactory.weekly_gpu_hours_used.toFixed(1)} / {autoFactory.weekly_gpu_hours_cap.toFixed(1)} hrs
              </span>
            </div>
          </CardContent>
        </Card>

        {/* 64 GB Local AI RAM Gate Card */}
        <Card>
          <CardHeader>
            <div className="flex items-center justify-between gap-2">
              <CardTitle className="flex items-center gap-2 text-base">
                <Cpu className="h-4 w-4 text-primary" /> Local Machine Memory Gate
              </CardTitle>
              <Badge variant={compute.local_ai_eligible ? "success" : "warning"}>
                {compute.local_ai_eligible ? "64 GB+ Ready" : "Below 64 GB"}
              </Badge>
            </div>
            <CardDescription>
              Local AI helper runs automatically on machines with {compute.local_ai_ram_gate_gb} GB RAM or more at $0/day.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-3 text-xs">
            <div className="flex items-center justify-between rounded-lg border px-3 py-2.5">
              <span>Detected Machine</span>
              <span className="font-medium">{compute.host_profile_label || compute.chip_id}</span>
            </div>
            <div className="flex items-center justify-between rounded-lg border px-3 py-2.5">
              <span>Memory Available</span>
              <span className="font-mono font-semibold tabular-nums">{compute.total_ram_gb} GB</span>
            </div>
            <div className="flex items-center justify-between rounded-lg border px-3 py-2.5">
              <span>Active Engine Mode</span>
              <span>{compute.backend_active === "METAL" ? "Apple GPU Accelerated" : "CPU Safe Mode"}</span>
            </div>
          </CardContent>
        </Card>
      </div>

      {/* Paper 09.7 — Overnight Discovery Control & Nightly Budgets */}
      <Card>
        <CardHeader>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <CardTitle className="text-base">Overnight Discovery Control &amp; Nightly Budgets</CardTitle>
              <CardDescription>
                Live Trading Isolated · pausing overnight search never stops live risk guards or open positions.
              </CardDescription>
            </div>
            <Badge variant={isPaused ? "warning" : "success"}>
              {isPaused ? "Paused Independently" : "Active Overnight"}
            </Badge>
          </div>
        </CardHeader>
        <CardContent className="space-y-4">
          {/* Pause / Resume Banner */}
          <div
            className={`flex flex-wrap items-center justify-between gap-3 rounded-lg border p-3.5 ${
              isPaused ? "border-amber-500/40 bg-amber-500/5" : "border-emerald-500/30 bg-emerald-500/5"
            }`}
          >
            <div className="space-y-0.5">
              <div className="flex items-center gap-2 text-sm font-semibold">
                {isPaused ? "Pause Overnight Discovery" : "Overnight Discovery Running"}
                <Badge variant={isPaused ? "warning" : "success"}>{isPaused ? "PAUSED" : "RUNNING"}</Badge>
              </div>
              <p className="text-xs text-muted-foreground">
                {isPaused
                  ? "New idea searches are paused. Existing practice slots and live trading rules remain unaffected."
                  : "Scheduled to search new ideas off-hours and automatically yield before market open."}
              </p>
            </div>
            <Button
              variant={isPaused ? "default" : "outline"}
              size="sm"
              disabled={toggleBusy}
              data-testid="tab-toggle-discovery-btn"
              onClick={() => onToggleDiscovery(isPaused)}
            >
              {isPaused ? (
                <>
                  <PlayCircle className="h-4 w-4" /> Resume Discovery
                </>
              ) : (
                <>
                  <PauseCircle className="h-4 w-4" /> Pause Discovery
                </>
              )}
            </Button>
          </div>

          {/* Inline Budget Inputs */}
          <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
            <div className="space-y-1">
              <Label htmlFor="inline-max-trials">Max Nightly Trials</Label>
              <Input
                id="inline-max-trials"
                type="number"
                min={100}
                max={100000}
                value={maxTrials}
                onChange={(e) => setMaxTrials(Number(e.target.value))}
              />
            </div>
            <div className="space-y-1">
              <Label htmlFor="inline-max-gpu">Max GPU Hours</Label>
              <Input
                id="inline-max-gpu"
                type="number"
                step={0.5}
                min={0.5}
                max={18}
                value={maxGpuHours}
                onChange={(e) => setMaxGpuHours(Number(e.target.value))}
              />
            </div>
            <div className="space-y-1">
              <Label htmlFor="inline-slot-cap">Practice Slot Cap</Label>
              <Input
                id="inline-slot-cap"
                type="number"
                min={2}
                max={50}
                value={maxShadowSlots}
                onChange={(e) => setMaxShadowSlots(Number(e.target.value))}
              />
              <span className="text-[11px] text-muted-foreground">10 Active Max recommended</span>
            </div>
            <div className="space-y-1">
              <Label htmlFor="inline-preempt">Pause Before Open (IST)</Label>
              <Input
                id="inline-preempt"
                value={preemptIst}
                onChange={(e) => setPreemptIst(e.target.value)}
                placeholder="08:30"
              />
              <span className="text-[11px] text-muted-foreground">07:00 – 08:55 IST</span>
            </div>
          </div>

          {budgetError && (
            <Alert variant="destructive">
              <AlertTriangle className="h-4 w-4" />
              <AlertTitle>Budget limit error</AlertTitle>
              <AlertDescription className="text-xs">{budgetError}</AlertDescription>
            </Alert>
          )}

          <div className="flex justify-end">
            <Button
              size="sm"
              disabled={budgetBusy}
              data-testid="save-budget-limits-btn"
              onClick={() =>
                onSaveBudgets({
                  max_trials_per_night: maxTrials,
                  max_gpu_hours: maxGpuHours,
                  max_shadow_slots: maxShadowSlots,
                  preempt_before_open_ist: preemptIst.trim(),
                })
              }
            >
              {budgetBusy ? "Saving..." : "Save Budget Limits"}
            </Button>
          </div>
        </CardContent>
      </Card>

      {/* Host Local AI Engine Callout */}
      <ActiveLocalAiCallout
        preset={localAiPreset}
        model={localAiModel}
        reachable={localAiReachable}
        baseUrl={localAiBaseUrl}
        ramGb={compute.total_ram_gb}
        onConfigure={onConfigureLocalAi}
      />

      {/* Paused / Drifting AI Helpers Card */}
      <Card>
        <CardHeader>
          <CardTitle className="text-base">Model Drift Watch &amp; Recovery</CardTitle>
          <CardDescription>
            If a helper drifts beyond safe bounds, it pauses automatically and hands control to simple fixed rules.
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-2.5">
          {degradedModels.length === 0 ? (
            <div className="flex items-center gap-2 rounded-lg border border-emerald-500/30 bg-emerald-500/5 px-3.5 py-2.5 text-xs text-emerald-300">
              <ShieldCheck className="h-4 w-4" />
              All AI helpers are healthy and inside safe drift limits.
            </div>
          ) : (
            degradedModels.map((m) => {
              const badge = plainHealthBadge(m.health_state);
              return (
                <div
                  key={m.ml_model_hash}
                  className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-amber-500/30 bg-amber-500/5 px-3.5 py-3 text-xs"
                >
                  <div className="space-y-0.5">
                    <div className="flex items-center gap-2">
                      <span className="font-semibold text-foreground">{m.display_name}</span>
                      <Badge variant={badge.tone === "loss" ? "destructive" : "warning"}>
                        {badge.label}
                      </Badge>
                    </div>
                    <p className="text-muted-foreground">
                      Drift score {m.psi.toFixed(2)} · Safe simple rules remain active automatically.
                    </p>
                  </div>
                  <div className="flex items-center gap-2">
                    <Button
                      variant="outline"
                      size="sm"
                      onClick={() => onRetryHealthCheck(m.ml_model_hash)}
                    >
                      <RefreshCw className="h-3.5 w-3.5" /> Re-check Health
                    </Button>
                    <Button
                      size="sm"
                      data-testid="open-reset-helper-btn"
                      onClick={() => onOpenResetModal(m)}
                    >
                      Reset Paused AI Helper
                    </Button>
                  </div>
                </div>
              );
            })
          )}
        </CardContent>
      </Card>
    </div>
  );
}
