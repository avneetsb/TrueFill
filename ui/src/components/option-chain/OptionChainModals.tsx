import { useState } from "react";
import { CheckCircle2, Database, Layers, ShieldCheck, SlidersHorizontal, X } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { PayoffCurveSvg } from "@/components/option-chain/PayoffCurveSvg";
import {
  api,
  formatBpsPct,
  formatPaiseInr,
  formatPrice1e4,
  type ChainCatalogResponseDto,
  type PayoffLegInputDto,
  type PayoffPreviewResponseDto,
  type SnapshotVerifyDto,
} from "@/lib/api";

export interface WhatIfPayoffDrawerProps {
  open: boolean;
  exchange: string;
  underlying: string;
  expiry: string;
  spot1e4: number;
  initialLegs: PayoffLegInputDto[];
  colorblind?: boolean;
  onClose: () => void;
  onOpenApprovals?: () => void;
}

export function WhatIfPayoffDrawer({
  open,
  exchange,
  underlying,
  expiry,
  spot1e4,
  initialLegs,
  colorblind = false,
  onClose,
  onOpenApprovals,
}: WhatIfPayoffDrawerProps) {
  const [legs, setLegs] = useState<PayoffLegInputDto[]>(initialLegs);
  const [preview, setPreview] = useState<PayoffPreviewResponseDto | null>(null);
  const [loading, setLoading] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  if (!open) return null;

  const runPreview = async () => {
    setLoading(true);
    setErr(null);
    try {
      const res = await api.optionChainPayoffPreview({
        exchange,
        underlying,
        expiry,
        legs,
      });
      setPreview(res);
    } catch (e) {
      setErr(e instanceof Error ? e.message : "Could not calculate payoff preview.");
    } finally {
      setLoading(false);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex justify-end bg-black/60"
      data-testid="what-if-payoff-drawer"
    >
      <div className="flex h-full w-full max-w-lg flex-col overflow-y-auto border-l border-slate-800 bg-slate-950 p-4">
        <div className="flex items-center justify-between border-b border-slate-800 pb-3">
          <div>
            <h2 className="text-base font-semibold text-slate-100">
              Read-Only Payoff Scenario Simulator
            </h2>
            <p className="text-xs text-slate-400">
              {underlying} · {expiry} — simulation only; never places an order.
            </p>
          </div>
          <Button type="button" size="sm" variant="ghost" onClick={onClose} aria-label="Close drawer">
            <X className="h-4 w-4" />
          </Button>
        </div>

        <div className="mt-4 space-y-2">
          {legs.map((leg, idx) => (
            <div
              key={`${idx}-${leg.strike_1e4}`}
              className="flex flex-wrap items-center justify-between gap-2 rounded border border-slate-800 bg-slate-900/50 p-2 text-xs"
            >
              <div className="flex items-center gap-2 font-mono">
                <Badge variant="outline">{leg.side === "BUY" ? "Long" : "Short"}</Badge>
                <span>{leg.option_type}</span>
                <span>₹{formatPrice1e4(leg.strike_1e4)}</span>
                <span className="text-slate-400">{leg.lots} lot{leg.lots === 1 ? "" : "s"}</span>
              </div>
              <Button
                type="button"
                size="sm"
                variant="ghost"
                className="h-7 text-[11px] text-slate-400"
                onClick={() => setLegs((prev) => prev.filter((_, i) => i !== idx))}
              >
                Remove
              </Button>
            </div>
          ))}
          <div className="flex gap-2 pt-1">
            <Button
              type="button"
              size="sm"
              onClick={() => void runPreview()}
              disabled={loading || legs.length === 0}
            >
              {loading ? "Calculating…" : "Run Read-Only Preview"}
            </Button>
            {onOpenApprovals && (
              <Button type="button" size="sm" variant="outline" onClick={onOpenApprovals}>
                Open Action Center
              </Button>
            )}
          </div>
          {err && <p className="text-xs text-rose-400">{err}</p>}
        </div>

        {preview && (
          <div className="mt-4 space-y-3">
            <PayoffCurveSvg
              title="Simulated Expiry & Today Payoff"
              subtitle={preview.plain_english_summary}
              points={preview.points}
              spot1e4={preview.spot_1e4 || spot1e4}
              maxProfitPaise={preview.max_profit_paise}
              maxLossPaise={preview.max_loss_paise}
              maxProfitUnlimited={preview.max_profit_unlimited}
              maxLossUnlimited={preview.max_loss_unlimited}
              breakevens1e4={preview.breakevens_1e4}
              colorblind={colorblind}
            />
            <Card className="border-slate-800 bg-slate-900/40">
              <CardHeader className="p-3 pb-1">
                <CardTitle className="text-xs uppercase tracking-wider text-slate-400">
                  Server-Computed Charges & Margin
                </CardTitle>
                <CardDescription className="text-[11px] text-slate-400">
                  {preview.charges.fee_regime_label}
                </CardDescription>
              </CardHeader>
              <CardContent className="space-y-1 p-3 pt-1 font-mono text-xs tabular-nums">
                <div className="flex justify-between">
                  <span className="text-slate-400">Brokerage</span>
                  <span>{formatPaiseInr(preview.charges.brokerage_paise)}</span>
                </div>
                <div className="flex justify-between">
                  <span className="text-slate-400">{preview.charges.stt_or_ctt_label}</span>
                  <span>{formatPaiseInr(preview.charges.stt_or_ctt_paise)}</span>
                </div>
                <div className="flex justify-between">
                  <span className="text-slate-400">Exchange & SEBI Fees</span>
                  <span>
                    {formatPaiseInr(
                      preview.charges.exchange_txn_paise +
                        preview.charges.sebi_fee_paise +
                        preview.charges.ipft_paise,
                    )}
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="text-slate-400">Stamp Duty + GST</span>
                  <span>
                    {formatPaiseInr(preview.charges.stamp_duty_paise + preview.charges.gst_paise)}
                  </span>
                </div>
                <div className="flex justify-between border-t border-slate-800 pt-1 font-semibold">
                  <span>Estimated Total Friction</span>
                  <span>{formatPaiseInr(preview.charges.total_friction_paise)}</span>
                </div>
                <div className="flex justify-between pt-1">
                  <span className="text-slate-400">Required Margin</span>
                  <span>{formatPaiseInr(preview.required_margin_paise)}</span>
                </div>
                <div className="flex justify-between">
                  <span className="text-slate-400">Calendar-Spread Benefit</span>
                  <span>{formatPaiseInr(preview.calendar_spread_benefit_paise)}</span>
                </div>
              </CardContent>
            </Card>
          </div>
        )}
      </div>
    </div>
  );
}

export interface UnderlyingSwitcherModalProps {
  open: boolean;
  catalog: ChainCatalogResponseDto | null;
  activeUnderlying: string;
  onSelect: (exchange: string, underlying: string, expiry: string) => void;
  onClose: () => void;
}

export function UnderlyingSwitcherModal({
  open,
  catalog,
  activeUnderlying,
  onSelect,
  onClose,
}: UnderlyingSwitcherModalProps) {
  const [query, setQuery] = useState("");
  if (!open) return null;

  const q = query.trim().toUpperCase();
  const items = (catalog?.items ?? []).filter(
    (item) =>
      !q ||
      item.underlying.includes(q) ||
      item.display_name.toUpperCase().includes(q) ||
      item.exchange.includes(q),
  );

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4"
      data-testid="underlying-switcher-modal"
    >
      <Card className="w-full max-w-2xl border-slate-800 bg-slate-950">
        <CardHeader className="flex flex-row items-center justify-between p-4 pb-2">
          <div>
            <CardTitle className="flex items-center gap-2 text-base">
              <Layers className="h-4 w-4 text-indigo-400" />
              Switch Underlying & Expiry
            </CardTitle>
            <CardDescription className="text-xs">
              Active NSE, BSE, and MCX Mini contracts. Excluded agriculture contracts stay blocked.
            </CardDescription>
          </div>
          <Button type="button" size="sm" variant="ghost" onClick={onClose} aria-label="Close switcher">
            <X className="h-4 w-4" />
          </Button>
        </CardHeader>
        <CardContent className="space-y-3 p-4 pt-2">
          <input
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Filter by symbol or exchange (NIFTY, SENSEX, CRUDEOILM)…"
            className="w-full rounded border border-slate-700 bg-slate-900 px-3 py-2 text-sm text-slate-100 placeholder:text-slate-500"
          />
          <div className="max-h-72 space-y-1.5 overflow-y-auto">
            {items.map((item) => (
              <button
                key={`${item.exchange}-${item.underlying}`}
                type="button"
                onClick={() => {
                  onSelect(item.exchange, item.underlying, item.available_expiries[0] ?? "2026-12-31");
                  onClose();
                }}
                className={`flex w-full items-center justify-between rounded border px-3 py-2 text-left text-xs transition-colors ${
                  item.underlying === activeUnderlying
                    ? "border-indigo-500 bg-indigo-950/40"
                    : "border-slate-800 bg-slate-900/40 hover:border-slate-600"
                }`}
              >
                <div>
                  <div className="font-semibold text-slate-100">
                    {item.underlying}{" "}
                    <span className="font-normal text-slate-400">· {item.display_name}</span>
                  </div>
                  <div className="text-[11px] text-slate-400">
                    {item.exchange} · {item.broker_name} · Lot {item.lot_size} · {item.expiry_weekday_label}
                  </div>
                </div>
                <div className="text-right font-mono tabular-nums">
                  <div className="text-slate-200">₹{formatPrice1e4(item.spot_1e4)}</div>
                  <div className="text-[11px] text-emerald-400">
                    {formatBpsPct(item.coverage_bps)} complete
                  </div>
                </div>
              </button>
            ))}
          </div>
          {catalog && catalog.blocked_agri_contracts.length > 0 && (
            <div className="rounded border border-rose-500/30 bg-rose-950/20 px-3 py-2 text-[11px] text-rose-200">
              Blocked agriculture contracts: {catalog.blocked_agri_contracts.join(", ")}
            </div>
          )}
        </CardContent>
      </Card>
    </div>
  );
}

export interface BackfillModalProps {
  open: boolean;
  underlying: string;
  onClose: () => void;
}

export function BackfillMissingStrikesModal({ open, underlying, onClose }: BackfillModalProps) {
  const [status, setStatus] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);

  if (!open) return null;

  const triggerBackfill = async () => {
    setLoading(true);
    setStatus(null);
    try {
      const gapId =
        underlying === "RELIANCE"
          ? "01960000-0000-7000-8000-000000000004"
          : "01960000-0000-7000-8000-000000000003";
      const ack = await api.triggerGapBackfill(gapId);
      setStatus(`Historical fill queued (${ack.status}). Background progress updates automatically.`);
    } catch (e) {
      setStatus(e instanceof Error ? e.message : "Could not queue historical fill.");
    } finally {
      setLoading(false);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4"
      data-testid="backfill-modal"
    >
      <Card className="w-full max-w-md border-slate-800 bg-slate-950">
        <CardHeader className="flex flex-row items-center justify-between p-4 pb-2">
          <CardTitle className="flex items-center gap-2 text-base">
            <Database className="h-4 w-4 text-amber-400" />
            Fill Missing Historical Strikes
          </CardTitle>
          <Button type="button" size="sm" variant="ghost" onClick={onClose} aria-label="Close modal">
            <X className="h-4 w-4" />
          </Button>
        </CardHeader>
        <CardContent className="space-y-3 p-4 pt-2 text-xs text-slate-300">
          <p>
            Queue a background data recovery job for missing {underlying} option bars. Synthetic
            fill rows are always clearly labeled separately from live exchange quotes.
          </p>
          {status && (
            <div className="rounded border border-emerald-500/40 bg-emerald-950/30 p-2 text-emerald-200">
              {status}
            </div>
          )}
          <div className="flex justify-end gap-2">
            <Button type="button" size="sm" variant="outline" onClick={onClose}>
              Close
            </Button>
            <Button type="button" size="sm" onClick={() => void triggerBackfill()} disabled={loading}>
              {loading ? "Queueing…" : "Queue Historical Fill"}
            </Button>
          </div>
        </CardContent>
      </Card>
    </div>
  );
}

export interface SnapshotVerifyPopupProps {
  open: boolean;
  snapshotHash: string;
  onClose: () => void;
}

export function SnapshotVerifyPopup({ open, snapshotHash, onClose }: SnapshotVerifyPopupProps) {
  const [result, setResult] = useState<SnapshotVerifyDto | null>(null);
  const [loading, setLoading] = useState(false);

  if (!open) return null;

  const verify = async () => {
    setLoading(true);
    try {
      const res = await api.verifyLakehouseSnapshot(snapshotHash);
      setResult(res);
    } finally {
      setLoading(false);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4"
      data-testid="snapshot-verify-popup"
    >
      <Card className="w-full max-w-md border-slate-800 bg-slate-950">
        <CardHeader className="flex flex-row items-center justify-between p-4 pb-2">
          <CardTitle className="flex items-center gap-2 text-base">
            <ShieldCheck className="h-4 w-4 text-emerald-400" />
            Verify Data Snapshot
          </CardTitle>
          <Button type="button" size="sm" variant="ghost" onClick={onClose} aria-label="Close verify popup">
            <X className="h-4 w-4" />
          </Button>
        </CardHeader>
        <CardContent className="space-y-3 p-4 pt-2 text-xs text-slate-300">
          <div className="break-all rounded border border-slate-800 bg-slate-900/60 p-2 font-mono text-[11px] text-slate-400">
            {snapshotHash}
          </div>
          {result && (
            <div className="flex items-center gap-2 rounded border border-emerald-500/40 bg-emerald-950/30 p-2.5 text-emerald-200">
              <CheckCircle2 className="h-4 w-4 shrink-0" />
              <div>
                <div className="font-semibold">{result.tamper_check_label}</div>
                <div className="text-[11px] text-emerald-300/80">{result.dataset_label}</div>
              </div>
            </div>
          )}
          <div className="flex justify-end gap-2">
            <Button type="button" size="sm" variant="outline" onClick={onClose}>
              Close
            </Button>
            <Button type="button" size="sm" onClick={() => void verify()} disabled={loading}>
              {loading ? "Checking…" : "Run Tamper Check"}
            </Button>
          </div>
        </CardContent>
      </Card>
    </div>
  );
}

export interface GreeksSettingsPanelProps {
  open: boolean;
  wideMode: boolean;
  showGexBars: boolean;
  colorblind: boolean;
  onToggleWideMode: () => void;
  onToggleGexBars: () => void;
  onToggleColorblind?: () => void;
  onClose: () => void;
}

export function GreeksSettingsPanel({
  open,
  wideMode,
  showGexBars,
  colorblind,
  onToggleWideMode,
  onToggleGexBars,
  onToggleColorblind,
  onClose,
}: GreeksSettingsPanelProps) {
  if (!open) return null;
  return (
    <Card className="border-slate-700 bg-slate-950/95" data-testid="greeks-settings-panel">
      <CardHeader className="flex flex-row items-center justify-between p-3 pb-2">
        <CardTitle className="flex items-center gap-2 text-sm">
          <SlidersHorizontal className="h-4 w-4 text-indigo-400" />
          Greeks & Display Settings
        </CardTitle>
        <Button type="button" size="sm" variant="ghost" onClick={onClose} className="h-7 w-7 p-0">
          <X className="h-4 w-4" />
        </Button>
      </CardHeader>
      <CardContent className="flex flex-wrap gap-2 p-3 pt-0 text-xs">
        <Button type="button" size="sm" variant={wideMode ? "default" : "outline"} onClick={onToggleWideMode}>
          Wide Greeks (+OI Δ, θ, γ, ν)
        </Button>
        <Button type="button" size="sm" variant={showGexBars ? "default" : "outline"} onClick={onToggleGexBars}>
          Hedging Pressure Bars
        </Button>
        {onToggleColorblind && (
          <Button type="button" size="sm" variant={colorblind ? "default" : "outline"} onClick={onToggleColorblind}>
            High-Contrast Palette
          </Button>
        )}
      </CardContent>
    </Card>
  );
}
