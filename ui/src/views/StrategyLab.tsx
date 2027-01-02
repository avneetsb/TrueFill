import { useState } from "react";
import { CheckCircle2, Copy, FlaskConical, Play, ShieldCheck, XCircle } from "lucide-react";
import {
  CoverageMatrixPanel,
  type CoverageCellItem,
  type MemoCacheStatsItem,
} from "@/components/strategy/CoverageMatrixPanel";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { StrategyDiscoveryPage } from "@/pages/strategy/StrategyDiscoveryPage";
import { formatPaiseInr } from "@/lib/api";

export interface StrategyIrSummary {
  strategy_id: string;
  canonical_ast_hex: string;
  origin: string;
  payoff_template: string;
  ast_node_count: number;
  human_rules: string[];
}

export interface StrategyGauntletSummary {
  strategy_id: string;
  global_n: number;
  dsr: number;
  pbo: number;
  cpcv_sharpe: number;
  wfo_oos_sharpe: number;
  plateau_retention: number;
  stress_2x_sharpe: number;
  real_only_passed: boolean;
  holdout_passed: boolean;
  overall_passed: boolean;
  min_required_capital_paise: number;
}

export interface PositionAttributionItem {
  bucket: string;
  pnl_paise: number;
}

export interface StrategyLabProps {
  liveMode?: boolean;
  colorblindPalette?: boolean;
  initialIr?: StrategyIrSummary;
  initialGauntlet?: StrategyGauntletSummary;
  initialAttribution?: PositionAttributionItem[];
  initialCoverageCells?: CoverageCellItem[];
  initialMemoStats?: MemoCacheStatsItem;
  onLaunchCampaign?: (req: {
    segment: string;
    payoff_template: string;
    max_micro_batches: number;
  }) => Promise<void> | void;
  onNotify?: (msg: string) => void;
}

const DEFAULT_IR: StrategyIrSummary = {
  strategy_id: "c0c0c0c0-c0c0-c0c0-c0c0-c0c0c0c0c0c0",
  canonical_ast_hex: "9a4f82e10b7d31c6e8a105f29c4b1177",
  origin: "EVOLUTION",
  payoff_template: "FUT_DIRECTIONAL",
  ast_node_count: 14,
  human_rules: [
    "ENTER LONG when 14-bar RSI > 55 AND Order Book Imbalance > 0.25 AND Trend Strength > 22",
    "EXIT when Trailing Stop (1.8x ATR) triggers OR Intraday Safe Close Cutoff approaches",
    "POSITION SIZING: Risk capped at 1.0% of account equity; House-Money scaling enabled",
  ],
};

const DEFAULT_GAUNTLET: StrategyGauntletSummary = {
  strategy_id: "c0c0c0c0-c0c0-c0c0-c0c0-c0c0c0c0c0c0",
  global_n: 1420,
  dsr: 0.974,
  pbo: 0.067,
  cpcv_sharpe: 1.92,
  wfo_oos_sharpe: 1.64,
  plateau_retention: 0.84,
  stress_2x_sharpe: 1.21,
  real_only_passed: true,
  holdout_passed: true,
  overall_passed: true,
  min_required_capital_paise: 32_500_000,
};

const DEFAULT_ATTRIBUTION: PositionAttributionItem[] = [
  { bucket: "Base Signal Entry/Exit", pnl_paise: 380_000 },
  { bucket: "House-Money Pyramiding", pnl_paise: 62_000 },
  { bucket: "Partial Profit Runners", pnl_paise: 34_500 },
  { bucket: "Expiry Rolls & Free-Trade Hedge", pnl_paise: 18_200 },
];

const DEFAULT_CELLS: CoverageCellItem[] = [
  {
    cell_id: "seed-1",
    underlying: "NIFTY",
    timeframe_sec: 300,
    strategy_family: "MOMENTUM_BREAKOUT",
    feature_set_id: "CORE_7_FAMILIES",
    ml_model_family: "GBDT_EXIT",
    regime_profile_id: "TRENDING_LOW_VOL",
    pos_mgmt_family: "HOUSE_MONEY",
    status: "WINNER_FOUND",
    trials_tested: 44,
    holdout_touches: 1,
    best_dsr_bps: 9_740,
    latest_trial_id: "trial-9a4f82",
  },
  {
    cell_id: "seed-2",
    underlying: "BANKNIFTY",
    timeframe_sec: 300,
    strategy_family: "IRON_CONDOR",
    feature_set_id: "GREEKS_IV",
    ml_model_family: "RULE_ONLY",
    regime_profile_id: "RANGE_BOUND",
    pos_mgmt_family: "WING_ROLL",
    status: "EXPLORING",
    trials_tested: 18,
    holdout_touches: 0,
    best_dsr_bps: 8_820,
  },
];

const DEFAULT_MEMO: MemoCacheStatsItem = {
  used_gib_hundredths: 420,
  cap_gib_hundredths: 1200,
  hit_rate_bps: 8_640,
  cached_entries: 612,
};

function GatePill({ label, value, passed }: { label: string; value: string; passed: boolean }) {
  return (
    <div className="flex items-center justify-between rounded-lg border p-3 text-sm">
      <div>
        <div className="text-xs text-muted-foreground">{label}</div>
        <div className="font-mono font-semibold">{value}</div>
      </div>
      {passed ? (
        <Badge variant="success" className="gap-1">
          <CheckCircle2 className="h-3.5 w-3.5" /> PASS
        </Badge>
      ) : (
        <Badge variant="destructive" className="gap-1">
          <XCircle className="h-3.5 w-3.5" /> FAIL
        </Badge>
      )}
    </div>
  );
}

export function StrategyLab({
  liveMode = false,
  colorblindPalette = false,
  initialIr = DEFAULT_IR,
  initialGauntlet = DEFAULT_GAUNTLET,
  initialAttribution = DEFAULT_ATTRIBUTION,
  initialCoverageCells,
  initialMemoStats,
  onLaunchCampaign,
  onNotify,
}: StrategyLabProps) {
  const effectiveCoverageCells = initialCoverageCells ?? (liveMode ? undefined : DEFAULT_CELLS);
  const effectiveMemoStats = initialMemoStats ?? (liveMode ? undefined : DEFAULT_MEMO);
  const [segment, setSegment] = useState("FNO");
  const [payoffTemplate, setPayoffTemplate] = useState("FUT_DIRECTIONAL");
  const [maxBatches, setMaxBatches] = useState(8);
  const [submitting, setSubmitting] = useState(false);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);

  const hashPrefix = initialIr.canonical_ast_hex.slice(0, 12);

  const handleCopyHash = () => {
    if (typeof navigator !== "undefined" && navigator.clipboard) {
      void navigator.clipboard.writeText(initialIr.canonical_ast_hex);
    }
    onNotify?.(`Copied rule fingerprint ${hashPrefix}`);
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setSubmitting(true);
    try {
      await onLaunchCampaign?.({
        segment,
        payoff_template: payoffTemplate,
        max_micro_batches: maxBatches,
      });
      setStatusMessage(
        `Queued offline discovery campaign (${segment} · ${payoffTemplate}, ${maxBatches} micro-batches).`,
      );
      onNotify?.("Discovery campaign queued in background research lane.");
    } finally {
      setSubmitting(false);
    }
  };

  if (liveMode) {
    return (
      <StrategyDiscoveryPage
        liveMode={true}
        colorblindPalette={colorblindPalette}
        initialCoverageCells={effectiveCoverageCells}
        initialMemoStats={effectiveMemoStats}
        onNotify={onNotify}
      />
    );
  }

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="flex items-center gap-2 text-xl font-semibold tracking-tight">
            <FlaskConical className="h-5 w-5" />
            Strategy Lab &amp; Stress-Test Scorecard
          </h2>
          <p className="text-sm text-muted-foreground">
            Inspect plain-English discovered trading rules, verify every anti-overfitting gate, and launch offline discovery campaigns.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <Button size="sm" variant="outline" onClick={handleCopyHash} className="font-mono">
            <Copy className="h-3.5 w-3.5" />
            Fingerprint: {hashPrefix}
          </Button>
          <Badge variant="secondary" className="font-mono">
            Global Trials Tested: {initialGauntlet.global_n.toLocaleString("en-IN")}
          </Badge>
          <Badge variant={initialGauntlet.overall_passed ? "success" : "destructive"}>
            {initialGauntlet.overall_passed ? "Ready for Paper Practice" : "Held Back"}
          </Badge>
        </div>
      </div>

      {statusMessage && (
        <Alert>
          <AlertTitle>Campaign Scheduled</AlertTitle>
          <AlertDescription>{statusMessage}</AlertDescription>
        </Alert>
      )}

      <div className="grid gap-6 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle>Human-Readable Strategy Rules</CardTitle>
            <CardDescription>
              Origin: {initialIr.origin} · Payoff: {initialIr.payoff_template} ·{" "}
              {initialIr.ast_node_count} rule nodes
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-3">
            <ul className="space-y-2 text-sm">
              {initialIr.human_rules.map((rule, idx) => (
                <li key={idx} className="rounded-md border bg-muted/30 px-3 py-2 font-mono text-xs">
                  {rule}
                </li>
              ))}
            </ul>
            <div className="rounded-lg border p-3">
              <div className="text-xs font-medium text-muted-foreground">
                Minimum Broker Capital Required (Margin + Drawdown Cushion)
              </div>
              <div className="mt-1 font-mono text-lg font-semibold">
                {formatPaiseInr(initialGauntlet.min_required_capital_paise)}
              </div>
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2">
              <ShieldCheck className="h-5 w-5" />
              6-Stage Anti-Overfitting Scorecard
            </CardTitle>
            <CardDescription>
              Every candidate must clear all statistical, stability, and double-cost stress checks before paper trading.
            </CardDescription>
          </CardHeader>
          <CardContent className="grid gap-2.5 sm:grid-cols-2">
            <GatePill
              label="Deflated Sharpe (target ≥ 0.95)"
              value={initialGauntlet.dsr.toFixed(3)}
              passed={initialGauntlet.dsr >= 0.95}
            />
            <GatePill
              label="Overfit Risk PBO (target ≤ 0.10)"
              value={initialGauntlet.pbo.toFixed(3)}
              passed={initialGauntlet.pbo <= 0.1}
            />
            <GatePill
              label="Cross-Validation Sharpe"
              value={initialGauntlet.cpcv_sharpe.toFixed(2)}
              passed={initialGauntlet.cpcv_sharpe >= 1.0}
            />
            <GatePill
              label="Walk-Forward OOS Sharpe"
              value={initialGauntlet.wfo_oos_sharpe.toFixed(2)}
              passed={initialGauntlet.wfo_oos_sharpe >= 1.0}
            />
            <GatePill
              label="Parameter Stability (target ≥ 70%)"
              value={`${Math.round(initialGauntlet.plateau_retention * 100)}%`}
              passed={initialGauntlet.plateau_retention >= 0.7}
            />
            <GatePill
              label="2x Slippage & Fee Stress (≥ 0.80)"
              value={initialGauntlet.stress_2x_sharpe.toFixed(2)}
              passed={initialGauntlet.stress_2x_sharpe >= 0.8}
            />
            <GatePill
              label="Real-Data Only Proof"
              value={initialGauntlet.real_only_passed ? "Verified" : "Failed"}
              passed={initialGauntlet.real_only_passed}
            />
            <GatePill
              label="Single-Shot Holdout Seal"
              value={initialGauntlet.holdout_passed ? "Cleared" : "Rejected"}
              passed={initialGauntlet.holdout_passed}
            />
          </CardContent>
        </Card>
      </div>

      <div className="grid gap-6 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle>Position Management P&amp;L Attribution</CardTitle>
            <CardDescription>
              Exact server-computed rupee impact of scaling, runners, rolls, and hedging.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-2">
            {initialAttribution.map((row) => (
              <div
                key={row.bucket}
                className="flex items-center justify-between rounded-md border px-3 py-2 text-sm"
              >
                <span>{row.bucket}</span>
                <span className="font-mono font-semibold">{formatPaiseInr(row.pnl_paise)}</span>
              </div>
            ))}
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>Launch Discovery Campaign</CardTitle>
            <CardDescription>
              Runs strictly in the isolated offline research worker; never touches live broker keys or orders.
            </CardDescription>
          </CardHeader>
          <CardContent>
            <form onSubmit={(e) => void handleSubmit(e)} className="grid gap-3 sm:grid-cols-3">
              <div className="space-y-1">
                <Label htmlFor="campaign-segment">Market Segment</Label>
                <select
                  id="campaign-segment"
                  className="w-full rounded-md border bg-background px-2 py-2 text-sm"
                  value={segment}
                  onChange={(e) => setSegment(e.target.value)}
                >
                  <option value="FNO">Index &amp; Stock F&amp;O</option>
                  <option value="EQ">Intraday Equities</option>
                  <option value="COM">MCX Commodities</option>
                </select>
              </div>
              <div className="space-y-1">
                <Label htmlFor="campaign-payoff">Payoff Style</Label>
                <select
                  id="campaign-payoff"
                  className="w-full rounded-md border bg-background px-2 py-2 text-sm"
                  value={payoffTemplate}
                  onChange={(e) => setPayoffTemplate(e.target.value)}
                >
                  <option value="FUT_DIRECTIONAL">Directional Futures</option>
                  <option value="IRON_CONDOR">Defined-Risk Iron Condor</option>
                  <option value="CREDIT_SPREAD">Vertical Credit Spread</option>
                </select>
              </div>
              <div className="space-y-1">
                <Label htmlFor="campaign-batches">Micro-Batches</Label>
                <Input
                  id="campaign-batches"
                  type="number"
                  min={1}
                  max={100}
                  value={maxBatches}
                  onChange={(e) => setMaxBatches(Number(e.target.value))}
                />
              </div>
              <div className="sm:col-span-3">
                <Button type="submit" disabled={submitting}>
                  <Play className="h-4 w-4" />
                  {submitting ? "Queueing Campaign..." : "Launch Discovery Campaign"}
                </Button>
              </div>
            </form>
          </CardContent>
        </Card>
      </div>

      <CoverageMatrixPanel
        cells={effectiveCoverageCells ?? DEFAULT_CELLS}
        cumulativeUniqueTrialsN={initialGauntlet.global_n}
        memoStats={effectiveMemoStats ?? DEFAULT_MEMO}
      />
    </div>
  );
}
