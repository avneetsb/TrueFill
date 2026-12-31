import { useState } from "react";
import { AlertTriangle, Brain, PauseCircle, PlayCircle, ShieldCheck } from "lucide-react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import { ActiveLocalAiCallout } from "@/views/LocalAiEnginePanel";

export interface MlModelScorecardItem {
  ml_model_hash: string;
  model_family: string;
  role: string;
  calibration_kind: string;
  val_brier_baseline: number;
  val_pr_auc: number;
  oos_sharpe_lift: number;
  health_state: "HEALTHY" | "WARN_PSI" | "FALLBACK_DEGRADED";
}

export interface AffinityCellItem {
  strategy_label: string;
  regime_key: string;
  mu_n: number;
  affinity_lcb: number;
  n_live: number;
}

export interface ShadowSlotItem {
  slot_num: number;
  strategy_name: string;
  shadow_days: number;
  shadow_trades: number;
  sharpe_lift: number;
  status: string;
}

export interface MlRegimeAutoFactoryProps {
  onNotify?: (msg: string) => void;
  initialModels?: MlModelScorecardItem[];
  initialPsi?: number;
  initialBrierDelta?: number;
  initialAutonomyEnabled?: boolean;
  initialBoundsError?: string | null;
}

const DEFAULT_MODELS: MlModelScorecardItem[] = [
  {
    ml_model_hash: "a1b2c3d4e5f60718293a4b5c6d7e8f90",
    model_family: "META_GBDT",
    role: "CHAMPION",
    calibration_kind: "ISOTONIC",
    val_brier_baseline: 0.162,
    val_pr_auc: 0.742,
    oos_sharpe_lift: 0.24,
    health_state: "HEALTHY",
  },
  {
    ml_model_hash: "99887766554433221100aabbccddeeff",
    model_family: "SURVIVAL_EXIT",
    role: "FALLBACK_DEGRADED",
    calibration_kind: "PLATT",
    val_brier_baseline: 0.181,
    val_pr_auc: 0.688,
    oos_sharpe_lift: 0.14,
    health_state: "FALLBACK_DEGRADED",
  },
];

const DEFAULT_AFFINITY: AffinityCellItem[] = [
  {
    strategy_label: "NIFTY-ORB-CONDOR-V4",
    regime_key: "Trending Low Volatility",
    mu_n: 0.64,
    affinity_lcb: 0.41,
    n_live: 42,
  },
  {
    strategy_label: "NIFTY-ORB-CONDOR-V4",
    regime_key: "Range Low Volatility",
    mu_n: 0.52,
    affinity_lcb: 0.31,
    n_live: 27,
  },
  {
    strategy_label: "BANKNIFTY-GAMMA-MEANREV",
    regime_key: "Range High Volatility",
    mu_n: 0.48,
    affinity_lcb: 0.25,
    n_live: 19,
  },
];

const FUNNEL_STAGES = [
  { stage: "1 · Market Gap Scoring", count: 48 },
  { stage: "2 · Candidate Idea Generation", count: 1200 },
  { stage: "3 · Fast Vectorized Screen", count: 240 },
  { stage: "4 · Walk-Forward & Overfit Gate", count: 36 },
  { stage: "5 · AI Lift Ablation Gate", count: 14 },
  { stage: "6 · Paper Shadow Tournament", count: 6 },
  { stage: "7 · Operator Review Dossier", count: 2 },
];

const DEFAULT_SHADOW_SLOTS: ShadowSlotItem[] = [
  {
    slot_num: 1,
    strategy_name: "NIFTY-VWAP-TREND-V3",
    shadow_days: 14,
    shadow_trades: 38,
    sharpe_lift: 0.21,
    status: "PAPER_SHADOW",
  },
  {
    slot_num: 2,
    strategy_name: "BANKNIFTY-VOL-IRON-V2",
    shadow_days: 11,
    shadow_trades: 31,
    sharpe_lift: 0.16,
    status: "PAPER_SHADOW",
  },
  {
    slot_num: 3,
    strategy_name: "GOLDM-BREAKOUT-V1",
    shadow_days: 6,
    shadow_trades: 18,
    sharpe_lift: 0.11,
    status: "GRACE_WINDOW",
  },
];

const MACRO_REGIMES = [
  { label: "Trending Low Vol", pct: 62 },
  { label: "Range Low Vol", pct: 14 },
  { label: "Range High Vol", pct: 11 },
  { label: "Trending High Vol", pct: 6 },
  { label: "Crisis / Panic", pct: 2 },
  { label: "Event / Expiry", pct: 5 },
];

const INTRADAY_REGIMES = [
  { label: "Calm Balanced", pct: 68 },
  { label: "Directional Impulse", pct: 20 },
  { label: "Whipsaw Chop", pct: 10 },
  { label: "Liquidity Vacuum", pct: 2 },
];

/**
 * View 8 · AI & Market Mood (`/ml-autofactory`, shortcut `g 8`, `tf-p4-f8-t2`, `tf-p4-f8-t3`):
 * - Active Local AI Engine status callout (`09.7`)
 * - Champion/Challenger model scorecards, 10-bin PSI + Brier drift gauges & 6-Digit Phone Code
 *   Clear Fallback modal
 * - 6-Macro + 4-Intraday regime probability bars, BOCPD sudden-shock meter & Bayesian Affinity
 *   heatmap
 * - 7-stage Automated Discovery Funnel, nightly budget burn bars, ranked `<= 10` Paper Shadow
 *   slots table, and independent `PAUSE AUTONOMY` toggle (strictly separate from Emergency Stop).
 */
export function MlRegimeAutoFactory({
  onNotify,
  initialModels = DEFAULT_MODELS,
  initialPsi = 0.08,
  initialBrierDelta = 0.012,
  initialAutonomyEnabled = false,
  initialBoundsError = null,
}: MlRegimeAutoFactoryProps) {
  const [models, setModels] = useState<MlModelScorecardItem[]>(initialModels);
  const [autonomyEnabled, setAutonomyEnabled] = useState<boolean>(initialAutonomyEnabled);
  const [clearTargetHash, setClearTargetHash] = useState<string | null>(null);
  const [totpCode, setTotpCode] = useState("");
  const [clearReason, setClearReason] = useState("Verified retraining complete");
  const [maxTrials, setMaxTrials] = useState(5000);
  const [boundsError, setBoundsError] = useState<string | null>(initialBoundsError);

  const handleToggleAutonomy = () => {
    const next = !autonomyEnabled;
    setAutonomyEnabled(next);
    onNotify?.(
      next
        ? "Nightly Automated Discovery enabled (Emergency Stop remains independent)."
        : "Nightly Automated Discovery paused (Live & Paper positions unaffected).",
    );
  };

  const handleSaveConfig = () => {
    if (maxTrials < 100 || maxTrials > 100_000) {
      setBoundsError("ERR_BOUNDS_VIOLATION: Nightly trial budget must stay between 100 and 100,000.");
      return;
    }
    setBoundsError(null);
    onNotify?.("Automated Discovery nightly budget bounds updated.");
  };

  const handleClearFallback = () => {
    if (!clearTargetHash || totpCode.trim().length !== 6) {
      return;
    }
    setModels((prev) =>
      prev.map((m) =>
        m.ml_model_hash === clearTargetHash
          ? { ...m, health_state: "HEALTHY", role: "CHAMPION" }
          : m,
      ),
    );
    setClearTargetHash(null);
    setTotpCode("");
    onNotify?.("Model fallback latch cleared after 6-Digit Phone Code confirmation.");
  };

  return (
    <div className="space-y-6" data-testid="ml-regime-autofactory-view">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="flex items-center gap-2 text-lg font-semibold">
            <Brain className="h-5 w-5 text-primary" />
            AI &amp; Market Mood
          </h2>
          <p className="text-xs text-muted-foreground">
            Model drift watch, causal market mood probabilities, Bayesian strategy affinity, and
            nightly automated strategy discovery.
          </p>
        </div>

        <div className="flex items-center gap-2">
          <Badge variant={autonomyEnabled ? "success" : "secondary"}>
            {autonomyEnabled ? "AUTONOMY ACTIVE" : "AUTONOMY PAUSED"}
          </Badge>
          <Button
            variant={autonomyEnabled ? "outline" : "default"}
            size="sm"
            data-testid="toggle-autonomy-btn"
            onClick={handleToggleAutonomy}
          >
            {autonomyEnabled ? (
              <>
                <PauseCircle className="h-4 w-4" /> PAUSE AUTONOMY
              </>
            ) : (
              <>
                <PlayCircle className="h-4 w-4" /> RESUME AUTONOMY
              </>
            )}
          </Button>
        </div>
      </div>

      <ActiveLocalAiCallout
        preset="splash"
        model="mlx-community/Qwen3.6-35B-A3B-6bit"
        reachable
      />

      {boundsError && (
        <Alert variant="destructive" data-testid="bounds-error-alert">
          <AlertTitle>Budget Bounds Rejected</AlertTitle>
          <AlertDescription>{boundsError}</AlertDescription>
        </Alert>
      )}

      {/* Champion / Challenger Scorecards & Drift Gauges */}
      <div className="grid gap-4 lg:grid-cols-3">
        <Card className="lg:col-span-2">
          <CardHeader>
            <CardTitle className="text-base">Champion &amp; Challenger Models</CardTitle>
            <CardDescription>
              Non-widening AI overlays fall back automatically to pure rule baselines on drift.
            </CardDescription>
          </CardHeader>
          <CardContent>
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Family</TableHead>
                  <TableHead>Role</TableHead>
                  <TableHead>Calibration</TableHead>
                  <TableHead>OOS Sharpe Lift</TableHead>
                  <TableHead>Health</TableHead>
                  <TableHead className="text-right">Action</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {models.map((m) => (
                  <TableRow key={m.ml_model_hash}>
                    <TableCell className="font-mono text-xs">{m.model_family}</TableCell>
                    <TableCell>{m.role}</TableCell>
                    <TableCell>{m.calibration_kind}</TableCell>
                    <TableCell className="font-mono">+{m.oos_sharpe_lift.toFixed(2)}</TableCell>
                    <TableCell>
                      <Badge
                        variant={
                          m.health_state === "HEALTHY"
                            ? "success"
                            : m.health_state === "WARN_PSI"
                              ? "warning"
                              : "destructive"
                        }
                      >
                        {m.health_state}
                      </Badge>
                    </TableCell>
                    <TableCell className="text-right">
                      {m.health_state === "FALLBACK_DEGRADED" ? (
                        <Button
                          size="sm"
                          variant="outline"
                          onClick={() => setClearTargetHash(m.ml_model_hash)}
                        >
                          Clear Fallback (6-Digit Phone Code)
                        </Button>
                      ) : (
                        <span className="inline-flex items-center gap-1 text-xs text-emerald-600">
                          <ShieldCheck className="h-3.5 w-3.5" /> Healthy
                        </span>
                      )}
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle className="text-base">Drift &amp; Sudden Shock Meter</CardTitle>
            <CardDescription>10-bin PSI, 50-trade Brier delta, and BOCPD shock guard.</CardDescription>
          </CardHeader>
          <CardContent className="space-y-3 text-xs">
            <div className="flex items-center justify-between rounded border px-3 py-2">
              <span>10-Bin Feature Drift (PSI)</span>
              <span className="font-mono font-semibold">{initialPsi.toFixed(3)} (&lt; 0.25)</span>
            </div>
            <div className="flex items-center justify-between rounded border px-3 py-2">
              <span>50-Trade Rolling Brier Delta</span>
              <span className="font-mono font-semibold">
                +{initialBrierDelta.toFixed(3)} (&lt; 0.05)
              </span>
            </div>
            <div className="flex items-center justify-between rounded border px-3 py-2">
              <span>Sudden Shock Changepoint Probability</span>
              <span className="font-mono font-semibold text-emerald-600">8.0% (De-risk @ 85%)</span>
            </div>
            <p className="text-[11px] text-muted-foreground">
              Any sudden regime shock above 85% bypasses smoothing and reduces risk within 3 bars.
            </p>
          </CardContent>
        </Card>
      </div>

      {/* 6-Macro + 4-Intraday Regimes & Bayesian Affinity Matrix */}
      <div className="grid gap-4 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle className="text-base">Dual-Horizon Market Mood Probabilities</CardTitle>
            <CardDescription>
              Strictly forward-only causal probabilities across 6 macro and 4 intraday states.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-4">
            <div className="space-y-2">
              <p className="text-xs font-semibold uppercase text-muted-foreground">
                6 Macro Market Regimes
              </p>
              {MACRO_REGIMES.map((r) => (
                <div key={r.label} className="space-y-1">
                  <div className="flex justify-between text-xs">
                    <span>{r.label}</span>
                    <span className="font-mono">{r.pct}%</span>
                  </div>
                  <div className="h-2 w-full rounded bg-muted">
                    <div
                      className="h-2 rounded bg-primary"
                      style={{ width: `${r.pct}%` }}
                    />
                  </div>
                </div>
              ))}
            </div>
            <div className="space-y-2 border-t pt-3">
              <p className="text-xs font-semibold uppercase text-muted-foreground">
                4 Intraday Flow Regimes
              </p>
              <div className="grid grid-cols-2 gap-2 text-xs">
                {INTRADAY_REGIMES.map((r) => (
                  <div
                    key={r.label}
                    className="flex items-center justify-between rounded border px-2.5 py-1.5"
                  >
                    <span>{r.label}</span>
                    <span className="font-mono font-semibold">{r.pct}%</span>
                  </div>
                ))}
              </div>
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle className="text-base">Bayesian Strategy × Market Mood Affinity</CardTitle>
            <CardDescription>
              Lower-confidence-bound affinity scores guide capital toward proven regime pairings.
            </CardDescription>
          </CardHeader>
          <CardContent>
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Strategy</TableHead>
                  <TableHead>Market Mood</TableHead>
                  <TableHead>Posterior Mean</TableHead>
                  <TableHead>Conservative LCB</TableHead>
                  <TableHead>Live Trades</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {DEFAULT_AFFINITY.map((cell) => (
                  <TableRow key={`${cell.strategy_label}-${cell.regime_key}`}>
                    <TableCell className="font-mono text-xs">{cell.strategy_label}</TableCell>
                    <TableCell className="text-xs">{cell.regime_key}</TableCell>
                    <TableCell className="font-mono text-xs">{cell.mu_n.toFixed(2)}</TableCell>
                    <TableCell className="font-mono text-xs font-semibold text-emerald-600">
                      {cell.affinity_lcb.toFixed(2)}
                    </TableCell>
                    <TableCell className="font-mono text-xs">{cell.n_live}</TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </CardContent>
        </Card>
      </div>

      {/* 7-Stage AutoFactory Funnel, Nightly Budgets & Paper Shadow Slots (<= 10) */}
      <div className="grid gap-4 lg:grid-cols-2" data-testid="autofactory-funnel-section">
        <Card>
          <CardHeader>
            <CardTitle className="text-base">7-Stage Automated Discovery Funnel</CardTitle>
            <CardDescription>
              Strict research isolation: zero live broker credentials, zero automatic promotion.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-3">
            {FUNNEL_STAGES.map((s) => (
              <div
                key={s.stage}
                className="flex items-center justify-between rounded border px-3 py-2 text-xs"
              >
                <span>{s.stage}</span>
                <span className="font-mono font-bold">{s.count}</span>
              </div>
            ))}
            <div className="space-y-2 border-t pt-3 text-xs">
              <div className="flex items-center justify-between">
                <span>Nightly Trial Budget Burn</span>
                <span className="font-mono">1,200 / {maxTrials.toLocaleString("en-IN")}</span>
              </div>
              <div className="flex items-center justify-between">
                <span>Compute Budget Burn (Local GPU)</span>
                <span className="font-mono">1.4 / 6.0 hrs · $0.00 Cloud LLM Spend</span>
              </div>
              <div className="flex items-end gap-2 pt-2">
                <div className="flex-1 space-y-1">
                  <Label htmlFor="af-max-trials">Max Trials Per Night (100–100,000)</Label>
                  <Input
                    id="af-max-trials"
                    type="number"
                    value={maxTrials}
                    onChange={(e) => setMaxTrials(Number(e.target.value))}
                  />
                </div>
                <Button size="sm" variant="outline" onClick={handleSaveConfig}>
                  Update Bounds
                </Button>
              </div>
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle className="text-base">Ranked Paper Shadow Slots (Max 10)</CardTitle>
            <CardDescription>
              Candidates complete minimum 10 days &amp; 30 shadow trades before human promotion review.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-3">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>#</TableHead>
                  <TableHead>Candidate Strategy</TableHead>
                  <TableHead>Days</TableHead>
                  <TableHead>Trades</TableHead>
                  <TableHead>Sharpe Lift</TableHead>
                  <TableHead>Status</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {DEFAULT_SHADOW_SLOTS.map((slot) => (
                  <TableRow key={slot.slot_num}>
                    <TableCell className="font-mono">{slot.slot_num}</TableCell>
                    <TableCell className="font-mono text-xs">{slot.strategy_name}</TableCell>
                    <TableCell className="font-mono text-xs">{slot.shadow_days}</TableCell>
                    <TableCell className="font-mono text-xs">{slot.shadow_trades}</TableCell>
                    <TableCell className="font-mono text-xs">
                      +{slot.sharpe_lift.toFixed(2)}
                    </TableCell>
                    <TableCell>
                      <Badge variant="secondary">{slot.status}</Badge>
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
            <p className="flex items-center gap-1.5 text-[11px] text-muted-foreground">
              <AlertTriangle className="h-3.5 w-3.5 text-amber-500" />
              Independent PAUSE AUTONOMY stops new nightly discovery without touching active live
              safety latches.
            </p>
          </CardContent>
        </Card>
      </div>

      {/* TOTP Clear Fallback Modal */}
      {clearTargetHash && (
        <div
          role="dialog"
          aria-modal="true"
          aria-label="Clear Model Fallback Confirmation"
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4"
        >
          <div className="w-full max-w-md space-y-4 rounded-lg border bg-background p-5 shadow-xl">
            <h3 className="text-base font-semibold">Clear Model Fallback Latch</h3>
            <p className="text-xs text-muted-foreground">
              Enter your 6-Digit Phone Code (Authenticator App) to restore model{" "}
              <code className="font-mono">{clearTargetHash.slice(0, 12)}</code> to active service.
            </p>
            <div className="space-y-2">
              <Label htmlFor="totp-clear-fallback">6-Digit Phone Code (Authenticator App)</Label>
              <Input
                id="totp-clear-fallback"
                value={totpCode}
                onChange={(e) => setTotpCode(e.target.value)}
                placeholder="123456"
                maxLength={6}
              />
            </div>
            <div className="space-y-2">
              <Label htmlFor="reason-clear-fallback">Audit Note</Label>
              <Input
                id="reason-clear-fallback"
                value={clearReason}
                onChange={(e) => setClearReason(e.target.value)}
              />
            </div>
            <div className="flex justify-end gap-2">
              <Button variant="outline" size="sm" onClick={() => setClearTargetHash(null)}>
                Cancel
              </Button>
              <Button size="sm" onClick={handleClearFallback}>
                Confirm &amp; Clear Fallback
              </Button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
