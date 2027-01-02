import { useState } from "react";
import { Calculator, RotateCcw, ShieldCheck, TriangleAlert, X } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  api,
  formatBpsPct,
  formatPaiseInr,
  type WhatIfMarginDto,
} from "@/lib/api";

export interface WhatIfMarginModalProps {
  open: boolean;
  onClose: () => void;
}

const INITIAL_FORM = {
  broker_account_id: "dhan",
  symbol: "NIFTY",
  instrument_label: "NIFTY Short Strangle Preview",
  exchange: "NSE",
  segment: "OPT",
  side: "SELL",
  lots: 2,
  is_expiry_day: false,
};

/**
 * Paper `05.7`: Strictly read-only What-If Margin Preview modal.
 * Never creates, queues, or submits any order. Only offers Reset and Run Stress Recalculation.
 */
export function WhatIfMarginModal({ open, onClose }: WhatIfMarginModalProps) {
  const [form, setForm] = useState(INITIAL_FORM);
  const [result, setResult] = useState<WhatIfMarginDto | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  if (!open) return null;

  const handleRun = async () => {
    setLoading(true);
    setError(null);
    try {
      const resp = await api.rmsWhatIfMargin({
        broker_account_id: form.broker_account_id,
        symbol: form.symbol.trim().toUpperCase(),
        instrument_label: form.instrument_label.trim() || undefined,
        exchange: form.exchange,
        segment: form.segment,
        side: form.side,
        lots: Math.max(1, Math.min(10_000, Math.round(form.lots))),
        is_expiry_day: form.is_expiry_day,
      });
      setResult(resp);
    } catch (e) {
      setError(e instanceof Error ? e.message : "Could not calculate preview margin.");
    } finally {
      setLoading(false);
    }
  };

  const handleReset = () => {
    setForm(INITIAL_FORM);
    setResult(null);
    setError(null);
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4 backdrop-blur-sm"
      role="dialog"
      aria-modal="true"
      aria-label="What-If Margin Preview"
      data-testid="what-if-margin-modal"
    >
      <div className="max-h-[90vh] w-full max-w-2xl overflow-y-auto rounded-2xl border border-[#232730] bg-[#0E1014] p-5 shadow-2xl">
        <div className="flex items-start justify-between gap-3">
          <div>
            <div className="flex flex-wrap items-center gap-2">
              <Calculator className="h-4 w-4 text-sky-400" />
              <h2 className="text-base font-semibold text-[#F3F5F8]">
                What-If Margin Preview
              </h2>
              <Badge variant="secondary" className="font-mono text-[10px] tracking-wide">
                PREVIEW ONLY · ZERO ORDER SENT
              </Badge>
            </div>
            <p className="mt-1 text-xs text-[#8B93A7]">
              Simulate margin, expiry-day add-ons, and Budget 2026 taxes without placing any trade.
            </p>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label="Close preview"
            className="rounded-md p-1 text-[#8B93A7] hover:bg-[#1C2029] hover:text-[#F3F5F8]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="mt-4 grid gap-3 sm:grid-cols-2">
          <label className="space-y-1 text-xs">
            <span className="text-[#8B93A7]">Broker</span>
            <select
              value={form.broker_account_id}
              onChange={(e) => setForm((f) => ({ ...f, broker_account_id: e.target.value }))}
              className="h-9 w-full rounded-md border border-[#323846] bg-[#14171E] px-2.5 text-xs text-[#F3F5F8]"
            >
              <option value="dhan">Dhan · F&amp;O</option>
              <option value="zerodha">Zerodha · Stocks</option>
              <option value="fyers">Fyers · Commodities</option>
            </select>
          </label>

          <label className="space-y-1 text-xs">
            <span className="text-[#8B93A7]">Symbol</span>
            <Input
              value={form.symbol}
              onChange={(e) => setForm((f) => ({ ...f, symbol: e.target.value.toUpperCase() }))}
              className="h-9 font-mono text-xs"
              placeholder="NIFTY"
            />
          </label>

          <label className="space-y-1 text-xs">
            <span className="text-[#8B93A7]">Segment</span>
            <select
              value={form.segment}
              onChange={(e) => setForm((f) => ({ ...f, segment: e.target.value }))}
              className="h-9 w-full rounded-md border border-[#323846] bg-[#14171E] px-2.5 text-xs text-[#F3F5F8]"
            >
              <option value="OPT">Options (OPT)</option>
              <option value="FUT">Futures (FUT)</option>
              <option value="EQ">Cash Equity (EQ)</option>
              <option value="COM">Commodity (MCX)</option>
            </select>
          </label>

          <label className="space-y-1 text-xs">
            <span className="text-[#8B93A7]">Direction &amp; Lots</span>
            <div className="flex gap-2">
              <select
                value={form.side}
                onChange={(e) => setForm((f) => ({ ...f, side: e.target.value }))}
                className="h-9 w-24 rounded-md border border-[#323846] bg-[#14171E] px-2 text-xs text-[#F3F5F8]"
              >
                <option value="SELL">SELL</option>
                <option value="BUY">BUY</option>
              </select>
              <Input
                type="number"
                min={1}
                max={10000}
                value={form.lots}
                onChange={(e) =>
                  setForm((f) => ({ ...f, lots: Number(e.target.value) || 1 }))
                }
                className="h-9 flex-1 font-mono text-xs"
              />
            </div>
          </label>

          <label className="flex items-center gap-2 text-xs text-[#D1D5DB] sm:col-span-2">
            <input
              type="checkbox"
              checked={form.is_expiry_day}
              onChange={(e) => setForm((f) => ({ ...f, is_expiry_day: e.target.checked }))}
              className="h-4 w-4 rounded border-[#323846]"
            />
            Simulate expiry-day rules (+2% extra short option margin, zero calendar relief)
          </label>
        </div>

        {error && (
          <div className="mt-3 rounded-lg border border-rose-500/40 bg-rose-950/30 px-3 py-2 text-xs text-rose-200">
            {error}
          </div>
        )}

        {result && (
          <div className="mt-4 space-y-3 rounded-xl border border-[#1C2029] bg-[#14171E] p-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="text-xs font-semibold text-[#F3F5F8]">
                {result.broker_display_name} · {result.symbol} ({result.total_qty} qty)
              </div>
              <Badge
                variant={result.cash_ratio_status === "PASS" ? "success" : "destructive"}
                className="gap-1 text-[10px]"
              >
                <ShieldCheck className="h-3 w-3" />
                {result.sebi_checks_passed}/{result.sebi_checks_total} Checks Passed
              </Badge>
            </div>

            <div className="grid grid-cols-2 gap-2.5 text-xs sm:grid-cols-3">
              <div className="rounded-lg border border-[#232730] bg-[#0E1014] p-2.5">
                <div className="text-[10px] text-[#8B93A7]">Additional Margin</div>
                <div className="mt-0.5 font-mono font-bold tabular-nums text-[#F3F5F8]">
                  {formatPaiseInr(result.additional_margin_paise)}
                </div>
              </div>
              <div className="rounded-lg border border-[#232730] bg-[#0E1014] p-2.5">
                <div className="text-[10px] text-[#8B93A7]">Free Margin After</div>
                <div className="mt-0.5 font-mono font-bold tabular-nums text-emerald-400">
                  {formatPaiseInr(result.free_margin_after_paise)}
                </div>
              </div>
              <div className="rounded-lg border border-[#232730] bg-[#0E1014] p-2.5">
                <div className="text-[10px] text-[#8B93A7]">Cash Ratio After</div>
                <div className="mt-0.5 font-mono font-bold tabular-nums text-[#F3F5F8]">
                  {formatBpsPct(result.cash_ratio_after_bps)}
                </div>
              </div>
              <div className="rounded-lg border border-[#232730] bg-[#0E1014] p-2.5">
                <div className="text-[10px] text-[#8B93A7]">Est. Charges / STT</div>
                <div className="mt-0.5 font-mono font-semibold tabular-nums text-[#D1D5DB]">
                  {formatPaiseInr(result.estimated_charges_paise)}
                </div>
                <div className="text-[10px] text-[#8B93A7]">
                  STT/CTT: {formatPaiseInr(result.estimated_stt_ctt_paise)}
                </div>
              </div>
              <div className="rounded-lg border border-[#232730] bg-[#0E1014] p-2.5">
                <div className="text-[10px] text-[#8B93A7]">+2% Expiry Add-On</div>
                <div className="mt-0.5 font-mono font-semibold tabular-nums text-amber-300">
                  {formatPaiseInr(result.extra_expiry_elm_paise)}
                </div>
              </div>
              <div className="rounded-lg border border-[#232730] bg-[#0E1014] p-2.5">
                <div className="text-[10px] text-[#8B93A7]">-5% Gap Stress</div>
                <div className="mt-0.5 font-mono font-semibold tabular-nums text-rose-300">
                  {formatPaiseInr(result.stress_5pct_gap_pnl_paise)}
                </div>
              </div>
            </div>

            {result.warnings.length > 0 && (
              <div className="space-y-1 rounded-lg border border-amber-500/40 bg-amber-950/30 p-2.5 text-[11px] text-amber-100">
                {result.warnings.map((w) => (
                  <div key={w} className="flex items-start gap-1.5">
                    <TriangleAlert className="mt-0.5 h-3.5 w-3.5 shrink-0 text-amber-400" />
                    <span>{w}</span>
                  </div>
                ))}
              </div>
            )}
          </div>
        )}

        <div className="mt-5 flex flex-wrap items-center justify-end gap-2 border-t border-[#1C2029] pt-4">
          <Button variant="outline" size="sm" onClick={handleReset} className="gap-1.5 text-xs">
            <RotateCcw className="h-3.5 w-3.5" /> Reset
          </Button>
          <Button size="sm" onClick={() => void handleRun()} disabled={loading} className="text-xs">
            {loading ? "Calculating..." : "Run Stress Recalculation"}
          </Button>
        </div>
      </div>
    </div>
  );
}
