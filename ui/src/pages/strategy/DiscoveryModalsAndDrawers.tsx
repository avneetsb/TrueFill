import { useEffect, useState } from "react";
import { CheckCircle2, FileCode2, Loader2, ShieldCheck, X } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { StepUpReAuthModal } from "@/shell/StepUpReAuthModal";
import {
  approveOmsCalibration,
  createDiscoveryCampaign,
  fetchOmsCalibration,
  fetchStrategyGauntlet,
  fetchStrategyIr,
  formatPaiseInr,
  rejectOmsCalibration,
  sendStrategyToPaper,
} from "@/lib/api";
import type {
  CalibrationReviewResponse,
  DiscoveryWinnerCard,
  StrategyGauntletResponse,
  StrategyIrDetailResponse,
} from "@/pages/strategy/types";

const PAYOFF_OPTIONS = [
  "IRON_CONDOR",
  "EQ_DIRECTIONAL",
  "FUT_DIRECTIONAL",
  "VERTICAL_CREDIT_SPREAD",
  "VERTICAL_DEBIT_SPREAD",
  "SHORT_STRANGLE_HEDGED",
  "SINGLE_OPT_LONG",
  "CALENDAR_DIAGONAL_SPREAD",
];

export interface StartRunModalProps {
  open: boolean;
  onClose: () => void;
  onSubmitted: (msg: string) => void;
}

export function StartRunModal({ open, onClose, onSubmitted }: StartRunModalProps) {
  const [segment, setSegment] = useState("FNO");
  const [payoff, setPayoff] = useState("IRON_CONDOR");
  const [budget, setBudget] = useState("256");
  const [cutoffIst, setCutoffIst] = useState("08:45");
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  if (!open) return null;

  const handleSubmit = async () => {
    setError(null);
    setSubmitting(true);
    try {
      const ack = await createDiscoveryCampaign({
        segment,
        payoff_template: payoff,
        max_micro_batches: Math.max(1, Math.min(100, Math.round(Number(budget) / 32) || 8)),
        max_trials_budget: Number(budget) || 256,
        stop_time_cutoff_ist: cutoffIst.trim() || "08:45",
      });
      onSubmitted(`Queued discovery run ${ack.campaign_id.slice(0, 8)} (${ack.segment} · ${ack.payoff_template}).`);
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not queue discovery run.");
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4" role="dialog" aria-modal="true" aria-label="Start discovery run">
      <div className="w-full max-w-md rounded-xl border border-border bg-background p-5 shadow-2xl space-y-4">
        <div className="flex items-center justify-between">
          <h3 className="text-base font-semibold">Start Discovery Run</h3>
          <button type="button" onClick={onClose} aria-label="Close modal" className="text-muted-foreground hover:text-foreground">
            <X className="h-4 w-4" />
          </button>
        </div>
        <p className="text-xs text-muted-foreground">
          Runs strictly in the background with paper simulations only. Zero real orders are sent.
        </p>

        <div className="space-y-3 text-xs">
          <div className="space-y-1">
            <Label htmlFor="sd-segment">Broker Segment</Label>
            <select
              id="sd-segment"
              value={segment}
              onChange={(e) => setSegment(e.target.value)}
              className="w-full rounded-md border border-input bg-background px-3 py-2 text-xs"
            >
              <option value="FNO">Index &amp; Stock F&amp;O (Dhan)</option>
              <option value="EQ">Cash Equities (Zerodha)</option>
              <option value="COM">MCX Commodities (Fyers)</option>
            </select>
          </div>
          <div className="space-y-1">
            <Label htmlFor="sd-payoff">Strategy Style</Label>
            <select
              id="sd-payoff"
              value={payoff}
              onChange={(e) => setPayoff(e.target.value)}
              className="w-full rounded-md border border-input bg-background px-3 py-2 text-xs"
            >
              {PAYOFF_OPTIONS.map((opt) => (
                <option key={opt} value={opt}>
                  {opt.replaceAll("_", " ")}
                </option>
              ))}
            </select>
          </div>
          <div className="grid grid-cols-2 gap-3">
            <div className="space-y-1">
              <Label htmlFor="sd-budget">Trial Budget</Label>
              <Input
                id="sd-budget"
                type="number"
                min={32}
                max={100000}
                value={budget}
                onChange={(e) => setBudget(e.target.value)}
              />
            </div>
            <div className="space-y-1">
              <Label htmlFor="sd-cutoff">Stop Time (IST)</Label>
              <Input
                id="sd-cutoff"
                value={cutoffIst}
                onChange={(e) => setCutoffIst(e.target.value)}
                placeholder="08:45"
              />
            </div>
          </div>
        </div>

        {error ? <div className="rounded border border-rose-500/40 bg-rose-500/10 p-2 text-xs text-rose-300">{error}</div> : null}

        <div className="flex justify-end gap-2 pt-2">
          <Button variant="outline" size="sm" onClick={onClose}>
            Cancel
          </Button>
          <Button size="sm" disabled={submitting} onClick={() => void handleSubmit()}>
            {submitting ? <Loader2 className="h-3.5 w-3.5 mr-1 animate-spin" /> : null}
            Queue Overnight Run
          </Button>
        </div>
      </div>
    </div>
  );
}

export interface SendToPaperModalProps {
  winner: DiscoveryWinnerCard | null;
  onClose: () => void;
  onConfirmed: (msg: string) => void;
}

export function SendToPaperModal({ winner, onClose, onConfirmed }: SendToPaperModalProps) {
  const [note, setNote] = useState("");
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  if (!winner) return null;

  const handleConfirm = async () => {
    setError(null);
    setSubmitting(true);
    try {
      const ack = await sendStrategyToPaper(winner.strategy_id, note.trim() || undefined);
      onConfirmed(`${winner.title} moved to Paper Trading slot #${ack.slot_number} (${ack.broker}).`);
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not enroll in paper trading.");
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4" role="dialog" aria-modal="true" aria-label="Send to paper trading">
      <div className="w-full max-w-md rounded-xl border border-border bg-background p-5 shadow-2xl space-y-4">
        <div className="flex items-center justify-between">
          <h3 className="text-base font-semibold">Send to Paper Trading</h3>
          <button type="button" onClick={onClose} aria-label="Close modal" className="text-muted-foreground hover:text-foreground">
            <X className="h-4 w-4" />
          </button>
        </div>
        <div className="rounded-lg border border-border/70 bg-muted/20 p-3 text-xs space-y-1">
          <div className="font-semibold text-sm">{winner.title}</div>
          <div className="text-muted-foreground">
            {winner.broker_label} · {winner.segment} · {winner.product_rule}
          </div>
          <div className="pt-1 text-emerald-400 inline-flex items-center gap-1">
            <ShieldCheck className="h-3.5 w-3.5" />
            Paper simulation only — zero real capital used
          </div>
        </div>

        <div className="space-y-1 text-xs">
          <Label htmlFor="sp-note">Optional note</Label>
          <Input
            id="sp-note"
            value={note}
            onChange={(e) => setNote(e.target.value)}
            placeholder="e.g. Track slippage for 20 sessions"
          />
        </div>

        {error ? <div className="rounded border border-rose-500/40 bg-rose-500/10 p-2 text-xs text-rose-300">{error}</div> : null}

        <div className="flex justify-end gap-2 pt-1">
          <Button variant="outline" size="sm" onClick={onClose}>
            Cancel
          </Button>
          <Button size="sm" disabled={submitting} onClick={() => void handleConfirm()}>
            {submitting ? <Loader2 className="h-3.5 w-3.5 mr-1 animate-spin" /> : null}
            Confirm Paper Slot
          </Button>
        </div>
      </div>
    </div>
  );
}

export interface FillCalibrationModalProps {
  open: boolean;
  onClose: () => void;
  onUpdated: (msg: string) => void;
}

export function FillCalibrationModal({ open, onClose, onUpdated }: FillCalibrationModalProps) {
  const [data, setData] = useState<CalibrationReviewResponse | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [totpOpen, setTotpOpen] = useState(false);

  useEffect(() => {
    if (!open) return;
    setLoading(true);
    setError(null);
    fetchOmsCalibration()
      .then((res) => setData(res))
      .catch((err) => setError(err instanceof Error ? err.message : "Failed to load calibration."))
      .finally(() => setLoading(false));
  }, [open]);

  if (!open) return null;

  const targetVersion = String(data?.pending_version ?? data?.active_version ?? 1);

  const handleApprove = async (code: string) => {
    setTotpOpen(false);
    setError(null);
    try {
      await approveOmsCalibration(targetVersion, code);
      onUpdated(`Approved fill calibration v${targetVersion}.`);
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Approval failed. Check your 6-digit phone code.");
    }
  };

  const handleReject = async () => {
    setError(null);
    try {
      await rejectOmsCalibration(targetVersion, "Operator kept previous conservative slippage assumptions.");
      onUpdated(`Rejected fill calibration v${targetVersion}.`);
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Could not reject calibration.");
    }
  };

  return (
    <>
      <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4" role="dialog" aria-modal="true" aria-label="Review fill calibration">
        <div className="w-full max-w-lg rounded-xl border border-border bg-background p-5 shadow-2xl space-y-4">
          <div className="flex items-center justify-between">
            <h3 className="text-base font-semibold">Fill Realism Calibration Review</h3>
            <button type="button" onClick={onClose} aria-label="Close modal" className="text-muted-foreground hover:text-foreground">
              <X className="h-4 w-4" />
            </button>
          </div>

          {loading ? (
            <div className="py-8 text-center text-xs text-muted-foreground">
              <Loader2 className="h-5 w-5 mx-auto mb-2 animate-spin" />
              Loading live vs simulated fill comparison…
            </div>
          ) : data ? (
            <div className="space-y-3 text-xs">
              <div className="rounded-lg border border-border/70 bg-muted/20 p-3 space-y-1">
                <div className="flex items-center justify-between">
                  <span className="font-semibold">
                    Active v{data.active_version}
                    {data.pending_version ? ` → Proposed v${data.pending_version}` : ""}
                  </span>
                  <Badge variant="outline">{data.status.replaceAll("_", " ")}</Badge>
                </div>
                <p className="text-muted-foreground">{data.proposed_summary}</p>
                <div className="pt-1 flex flex-wrap gap-4 tabular-nums">
                  <span>Matched live fills: {data.live_fill_count}</span>
                  <span>Simulated: {(data.simulated_slippage_bps_x10 / 10).toFixed(1)} bps</span>
                  <span>Realized: {(data.realized_live_slippage_bps_x10 / 10).toFixed(1)} bps</span>
                </div>
              </div>

              <div className="divide-y divide-border/50 rounded-lg border border-border/60">
                {data.brokers.map((b) => (
                  <div key={b.broker} className="flex items-center justify-between px-3 py-2">
                    <span className="font-medium">{b.broker}</span>
                    <span className="tabular-nums text-muted-foreground">
                      {(b.simulated_slippage_bps_x10 / 10).toFixed(1)} →{" "}
                      {(b.realized_live_slippage_bps_x10 / 10).toFixed(1)} bps ({b.live_fill_count} fills)
                    </span>
                  </div>
                ))}
              </div>
            </div>
          ) : null}

          {error ? <div className="rounded border border-rose-500/40 bg-rose-500/10 p-2 text-xs text-rose-300">{error}</div> : null}

          <div className="flex justify-end gap-2 pt-1">
            <Button variant="outline" size="sm" onClick={() => void handleReject()}>
              Keep Current
            </Button>
            <Button size="sm" onClick={() => setTotpOpen(true)}>
              Approve with Phone Code
            </Button>
          </div>
        </div>
      </div>

      <StepUpReAuthModal
        open={totpOpen}
        actionLabel={`Approve fill calibration v${targetVersion}`}
        onCancel={() => setTotpOpen(false)}
        onConfirm={(code) => void handleApprove(code)}
      />
    </>
  );
}

export interface RuleTreeDrawerProps {
  winner: DiscoveryWinnerCard | null;
  onClose: () => void;
}

export function RuleTreeDrawer({ winner, onClose }: RuleTreeDrawerProps) {
  const [ir, setIr] = useState<StrategyIrDetailResponse | null>(null);
  const [gauntlet, setGauntlet] = useState<StrategyGauntletResponse | null>(null);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    if (!winner) return;
    setLoading(true);
    Promise.allSettled([
      fetchStrategyIr(winner.strategy_id),
      fetchStrategyGauntlet(winner.strategy_id),
    ])
      .then(([irRes, gRes]) => {
        if (irRes.status === "fulfilled") setIr(irRes.value);
        if (gRes.status === "fulfilled") setGauntlet(gRes.value);
      })
      .finally(() => setLoading(false));
  }, [winner]);

  if (!winner) return null;

  return (
    <div className="fixed inset-0 z-50 flex justify-end bg-black/60" role="dialog" aria-modal="true" aria-label="Rule tree and parameter bounds">
      <div className="h-full w-full max-w-lg overflow-y-auto border-l border-border bg-background p-5 shadow-2xl space-y-4">
        <div className="flex items-start justify-between gap-2">
          <div>
            <Badge variant="outline" className="text-[10px] mb-1">
              Read-Only Inspector
            </Badge>
            <h3 className="text-base font-semibold">{winner.title}</h3>
            <p className="text-xs text-muted-foreground">
              {winner.broker_label} · {winner.segment} · Fingerprint {winner.fingerprint_12}
            </p>
          </div>
          <button type="button" onClick={onClose} aria-label="Close drawer" className="text-muted-foreground hover:text-foreground">
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="space-y-2 text-xs">
          <div className="font-semibold">Parameter Safety Bounds</div>
          <div className="divide-y divide-border/50 rounded-lg border border-border/60">
            {winner.parameter_bounds.map((pb) => (
              <div key={pb.name} className="p-2.5 space-y-0.5">
                <div className="flex justify-between font-medium">
                  <span>{pb.name}</span>
                  <span className="tabular-nums">{pb.current_value}</span>
                </div>
                <div className="text-[11px] text-muted-foreground">
                  Allowed band: {pb.min_bound} to {pb.max_bound} · {pb.note}
                </div>
              </div>
            ))}
          </div>
        </div>

        <div className="space-y-2 text-xs">
          <div className="font-semibold inline-flex items-center gap-1.5">
            <CheckCircle2 className="h-3.5 w-3.5 text-emerald-400" />
            Minimum Capital Sizing
          </div>
          <div className="rounded-lg border border-border/60 bg-muted/20 p-3 space-y-1 tabular-nums">
            <div className="flex justify-between">
              <span className="text-muted-foreground">1-lot margin</span>
              <span>{formatPaiseInr(winner.capital_spec.min_lot_margin_paise)}</span>
            </div>
            <div className="flex justify-between">
              <span className="text-muted-foreground">Cash floor (50%)</span>
              <span>{formatPaiseInr(winner.capital_spec.min_cash_component_paise)}</span>
            </div>
            <div className="flex justify-between">
              <span className="text-muted-foreground">Drawdown buffer</span>
              <span>{formatPaiseInr(winner.capital_spec.recommended_drawdown_buffer_paise)}</span>
            </div>
            <div className="flex justify-between font-semibold border-t border-border/50 pt-1">
              <span>Total required</span>
              <span>{formatPaiseInr(winner.capital_spec.min_required_broker_capital_paise)}</span>
            </div>
          </div>
        </div>

        {loading ? (
          <div className="py-4 text-center text-xs text-muted-foreground">Loading full rule tree…</div>
        ) : ir ? (
          <div className="space-y-2 text-xs">
            <div className="font-semibold inline-flex items-center gap-1.5">
              <FileCode2 className="h-3.5 w-3.5" />
              Canonical Rule Tree ({ir.ast_node_count} nodes)
            </div>
            <pre className="max-h-60 overflow-auto rounded-lg border border-border/60 bg-muted/30 p-3 font-mono text-[10px] leading-relaxed">
              {JSON.stringify(ir.ir_json, null, 2)}
            </pre>
            {gauntlet ? (
              <div className="text-[11px] text-muted-foreground">
                Verified across {gauntlet.oos_trade_count} out-of-sample trades · Overfitting safety score{" "}
                {(gauntlet.dsr * 100).toFixed(1)}%.
              </div>
            ) : null}
          </div>
        ) : null}
      </div>
    </div>
  );
}
