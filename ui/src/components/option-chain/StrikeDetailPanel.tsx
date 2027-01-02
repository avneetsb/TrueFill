import { useState } from "react";
import { AlertTriangle, RefreshCw, X } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { WidgetErrorBoundary } from "@/shell/ErrorBoundaries";
import {
  formatBpsPct,
  formatIndianLakhsCr,
  formatPaiseInr,
  formatPrice1e4,
  type OptionChainRowDto,
  type OptionLegDto,
} from "@/lib/api";

export interface StrikeDetailPanelProps {
  row: OptionChainRowDto;
  mobileSheet?: boolean;
  initialDepthError?: boolean;
  colorblind?: boolean;
  onClose?: () => void;
  onSimulateLeg?: (optionType: "CE" | "PE", side: "BUY" | "SELL", strike1e4: number) => void;
}

function DepthSideTable({
  label,
  leg,
  colorblind,
}: {
  label: string;
  leg: OptionLegDto;
  colorblind: boolean;
}) {
  const bidColor = colorblind ? "text-sky-300" : "text-emerald-400";
  const askColor = colorblind ? "text-orange-300" : "text-rose-400";
  return (
    <div className="space-y-1.5 rounded border border-slate-800 bg-slate-900/50 p-2.5">
      <div className="flex items-center justify-between text-xs font-medium text-slate-200">
        <span>{label}</span>
        <span className="font-mono text-[11px] tabular-nums text-slate-400">
          OI {formatIndianLakhsCr(leg.oi)} · IV {formatBpsPct(leg.iv_bps)}
        </span>
      </div>
      {leg.crossed_book && (
        <div className="flex items-center gap-1 rounded border border-rose-500/40 bg-rose-950/40 px-2 py-1 text-[11px] text-rose-200">
          <AlertTriangle className="h-3.5 w-3.5 shrink-0" />
          Crossed quotes detected — inspect before simulation.
        </div>
      )}
      <div className="grid grid-cols-2 gap-2 text-[11px]">
        <div>
          <div className="mb-1 text-[10px] uppercase tracking-wider text-slate-400">Bid Depth</div>
          {leg.bids.map((lvl, idx) => (
            <div key={`b-${idx}`} className="flex justify-between font-mono tabular-nums">
              <span className={bidColor}>₹{formatPrice1e4(lvl.price_1e4)}</span>
              <span className="text-slate-300">{lvl.qty}</span>
            </div>
          ))}
        </div>
        <div>
          <div className="mb-1 text-[10px] uppercase tracking-wider text-slate-400">Ask Depth</div>
          {leg.asks.map((lvl, idx) => (
            <div key={`a-${idx}`} className="flex justify-between font-mono tabular-nums">
              <span className={askColor}>₹{formatPrice1e4(lvl.price_1e4)}</span>
              <span className="text-slate-300">{lvl.qty}</span>
            </div>
          ))}
        </div>
      </div>
      <div className="flex flex-wrap items-center justify-between gap-1 border-t border-slate-800 pt-1.5 font-mono text-[10px] text-slate-400">
        <span>GEX {formatPaiseInr(leg.gex_paise)}</span>
        <span>
          Est. Fill Confidence:{" "}
          {formatBpsPct((leg as { estimated_fill_confidence_bps?: number }).estimated_fill_confidence_bps ?? 9_000)}
        </span>
      </div>
    </div>
  );
}

function DepthContent({
  row,
  depthError,
  onRetry,
  colorblind,
}: {
  row: OptionChainRowDto;
  depthError: boolean;
  onRetry: () => void;
  colorblind: boolean;
}) {
  if (depthError) {
    return (
      <div
        role="alert"
        data-testid="depth-error-fallback"
        className="flex flex-wrap items-center justify-between gap-2 rounded border border-amber-500/40 bg-amber-950/30 p-3 text-xs text-amber-100"
      >
        <span>5-level order book depth could not load for this strike. Other rows remain live.</span>
        <Button type="button" size="sm" variant="outline" onClick={onRetry} className="min-h-[36px]">
          <RefreshCw className="mr-1.5 h-3.5 w-3.5" />
          Retry Depth
        </Button>
      </div>
    );
  }
  return (
    <div className="grid gap-3 md:grid-cols-2">
      <DepthSideTable label="Call (CE) 5-Level Book" leg={row.call} colorblind={colorblind} />
      <DepthSideTable label="Put (PE) 5-Level Book" leg={row.put} colorblind={colorblind} />
    </div>
  );
}

export function StrikeDetailPanel({
  row,
  mobileSheet = false,
  initialDepthError = false,
  colorblind = false,
  onClose,
  onSimulateLeg,
}: StrikeDetailPanelProps) {
  const [depthError, setDepthError] = useState(initialDepthError);

  const body = (
    <Card
      className={
        mobileSheet
          ? "fixed inset-x-0 bottom-0 z-50 rounded-b-none border-t border-slate-700 bg-slate-950 shadow-2xl"
          : "border-slate-800 bg-slate-950/90"
      }
      data-testid={mobileSheet ? "mobile-depth-sheet" : "strike-detail-panel"}
    >
      <CardHeader className="flex flex-row items-center justify-between space-y-0 p-3 pb-2">
        <div className="flex flex-wrap items-center gap-2">
          <CardTitle className="font-mono text-sm text-slate-100">
            Strike ₹{formatPrice1e4(row.strike_1e4)}
          </CardTitle>
          {row.is_atm && <Badge className="bg-indigo-600 text-[10px] text-white">ATM</Badge>}
        </div>
        <div className="flex flex-wrap items-center gap-1.5">
          {onSimulateLeg && (
            <>
              <Button
                type="button"
                size="sm"
                variant="outline"
                className="h-8 text-[11px]"
                onClick={() => onSimulateLeg("CE", "BUY", row.strike_1e4)}
              >
                Simulate CE
              </Button>
              <Button
                type="button"
                size="sm"
                variant="outline"
                className="h-8 text-[11px]"
                onClick={() => onSimulateLeg("PE", "BUY", row.strike_1e4)}
              >
                Simulate PE
              </Button>
            </>
          )}
          {onClose && (
            <Button
              type="button"
              size="sm"
              variant="ghost"
              aria-label="Close strike details"
              onClick={onClose}
              className="h-8 w-8 p-0"
            >
              <X className="h-4 w-4" />
            </Button>
          )}
        </div>
      </CardHeader>
      <CardContent className="p-3 pt-0">
        <WidgetErrorBoundary label="5-Level Depth">
          <DepthContent
            row={row}
            depthError={depthError}
            onRetry={() => setDepthError(false)}
            colorblind={colorblind}
          />
        </WidgetErrorBoundary>
      </CardContent>
    </Card>
  );

  if (mobileSheet) {
    return (
      <div className="fixed inset-0 z-40 bg-black/60" data-testid="mobile-depth-backdrop">
        {body}
      </div>
    );
  }
  return body;
}
