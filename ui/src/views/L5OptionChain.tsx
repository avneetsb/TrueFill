import { useCallback, useEffect, useState } from "react";
import { ChevronDown, ChevronRight, Layers, RefreshCw } from "lucide-react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import {
  api,
  formatBpsPct,
  formatPaiseInr,
  formatPrice1e4,
  type OptionChainResponseDto,
  type OptionChainRowDto,
} from "@/lib/api";

export interface VirtualWindow {
  startIndex: number;
  endIndex: number;
  topSpacerPx: number;
  bottomSpacerPx: number;
}

/** Pure-React windowed row range calculation so 200+ strike ladders avoid DOM thrash. */
export function computeVirtualWindow(
  totalCount: number,
  rowHeightPx: number,
  viewportHeightPx: number,
  scrollTopPx: number,
  overscan = 6,
): VirtualWindow {
  if (totalCount <= 0) {
    return { startIndex: 0, endIndex: 0, topSpacerPx: 0, bottomSpacerPx: 0 };
  }
  const visibleRows = Math.max(1, Math.ceil(viewportHeightPx / rowHeightPx));
  const rawStart = Math.floor(scrollTopPx / rowHeightPx);
  const startIndex = Math.max(0, rawStart - overscan);
  const endIndex = Math.min(totalCount, rawStart + visibleRows + overscan);
  return {
    startIndex,
    endIndex,
    topSpacerPx: startIndex * rowHeightPx,
    bottomSpacerPx: Math.max(0, (totalCount - endIndex) * rowHeightPx),
  };
}

export interface L5OptionChainProps {
  initialChain?: OptionChainResponseDto;
  onError?: (msg: string) => void;
}

function provenanceLabel(code: string): string {
  switch (code) {
    case "LIVE_REAL":
      return "Live Feed";
    case "HIST_REAL":
      return "Historical";
    case "BACKFILL_SYNTH":
      return "Synthetic Fill";
    default:
      return code;
  }
}

function formatGreek1e4(raw: number): string {
  const val = BigInt(Math.trunc(raw));
  const neg = val < 0n;
  const abs = neg ? -val : val;
  const whole = abs / 10_000n;
  const frac = (abs % 10_000n).toString().padStart(4, "0");
  return `${neg ? "−" : ""}${whole.toString()}.${frac}`;
}

const ROW_HEIGHT_PX = 44;
const VIEWPORT_HEIGHT_PX = 520;

export function L5OptionChain({ initialChain, onError }: L5OptionChainProps) {
  const [exchange, setExchange] = useState(initialChain?.exchange ?? "NSE");
  const [underlying, setUnderlying] = useState(initialChain?.underlying ?? "NIFTY");
  const [expiry, setExpiry] = useState(initialChain?.expiry ?? "2026-12-31");
  const [chain, setChain] = useState<OptionChainResponseDto | null>(initialChain ?? null);
  const [loading, setLoading] = useState(false);
  const [localError, setLocalError] = useState<string | null>(null);
  const [scrollTop, setScrollTop] = useState(0);
  const [expandedStrike, setExpandedStrike] = useState<number | null>(null);

  const loadChain = useCallback(async () => {
    setLoading(true);
    setLocalError(null);
    try {
      const res = await api.optionChain({
        exchange,
        underlying,
        expiry,
        strikesAroundAtm: 10,
      });
      setChain(res);
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Could not load option chain";
      setLocalError(msg);
      onError?.(msg);
    } finally {
      setLoading(false);
    }
  }, [exchange, expiry, onError, underlying]);

  useEffect(() => {
    if (initialChain === undefined) {
      void loadChain();
    }
  }, [initialChain, loadChain]);

  const rows: OptionChainRowDto[] = chain?.rows ?? [];
  const win = computeVirtualWindow(rows.length, ROW_HEIGHT_PX, VIEWPORT_HEIGHT_PX, scrollTop, 6);
  const visibleRows = rows.slice(win.startIndex, win.endIndex);

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="flex items-center gap-2 text-lg font-semibold tracking-tight">
            <Layers className="h-5 w-5" />
            Option Chain &amp; 5-Level Market Depth
          </h2>
          <p className="text-sm text-muted-foreground">
            Server-computed implied volatility, option Greeks, gamma exposure, and expandable
            5-level bid/ask depth.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <select
            aria-label="Exchange"
            className="rounded-md border bg-background px-2.5 py-1.5 text-sm"
            value={exchange}
            onChange={(e) => setExchange(e.target.value)}
          >
            <option value="NSE">NSE</option>
            <option value="BSE">BSE</option>
            <option value="MCX">MCX</option>
          </select>
          <select
            aria-label="Underlying symbol"
            className="rounded-md border bg-background px-2.5 py-1.5 text-sm"
            value={underlying}
            onChange={(e) => setUnderlying(e.target.value)}
          >
            <option value="NIFTY">NIFTY</option>
            <option value="BANKNIFTY">BANKNIFTY</option>
            <option value="FINNIFTY">FINNIFTY</option>
            <option value="CRUDEOIL">CRUDEOIL</option>
          </select>
          <select
            aria-label="Expiry date"
            className="rounded-md border bg-background px-2.5 py-1.5 text-sm"
            value={expiry}
            onChange={(e) => setExpiry(e.target.value)}
          >
            <option value="2026-12-31">2026-12-31</option>
            <option value="2027-01-28">2027-01-28</option>
          </select>
          <Button variant="outline" size="sm" onClick={() => void loadChain()} disabled={loading}>
            <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
            Refresh
          </Button>
        </div>
      </div>

      {localError && (
        <Alert variant="destructive">
          <AlertTitle>Option Chain Unavailable</AlertTitle>
          <AlertDescription>{localError}</AlertDescription>
        </Alert>
      )}

      <Card>
        <CardHeader className="pb-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <CardTitle className="text-base">
                {chain?.underlying ?? underlying} ({chain?.exchange ?? exchange}) · Expiry{" "}
                {chain?.expiry ?? expiry}
              </CardTitle>
              <CardDescription>
                {chain
                  ? `Spot ${formatPrice1e4(chain.spot_1e4)} · ATM Strike ${formatPrice1e4(chain.atm_strike_1e4)} · ${rows.length} strikes loaded`
                  : "Loading strike ladder..."}
              </CardDescription>
            </div>
            <div className="flex flex-wrap items-center gap-2 text-xs">
              <Badge variant="success">Live Feed</Badge>
              <Badge variant="secondary">Historical</Badge>
              <Badge variant="warning">Synthetic Fill</Badge>
            </div>
          </div>
        </CardHeader>
        <CardContent>
          <div
            className="overflow-auto rounded-md border"
            style={{ maxHeight: `${VIEWPORT_HEIGHT_PX}px` }}
            onScroll={(e) => setScrollTop(e.currentTarget.scrollTop)}
          >
            <table className="w-full border-collapse text-xs">
              <thead className="sticky top-0 z-10 bg-card border-b">
                <tr>
                  <th className="px-2 py-2 text-left">Source</th>
                  <th className="px-2 py-2 text-right">CE Delta</th>
                  <th className="px-2 py-2 text-right">CE IV</th>
                  <th className="px-2 py-2 text-right">CE LTP</th>
                  <th className="px-3 py-2 text-center font-semibold">Strike</th>
                  <th className="px-2 py-2 text-right">PE LTP</th>
                  <th className="px-2 py-2 text-right">PE IV</th>
                  <th className="px-2 py-2 text-right">PE Delta</th>
                  <th className="px-2 py-2 text-right">Gamma Exposure</th>
                </tr>
              </thead>
              <tbody>
                {win.topSpacerPx > 0 && (
                  <tr aria-hidden="true" style={{ height: `${win.topSpacerPx}px` }}>
                    <td colSpan={9} />
                  </tr>
                )}
                {visibleRows.map((row) => {
                  const isExpanded = expandedStrike === row.strike_1e4;
                  const isSynth = row.call.provenance === "BACKFILL_SYNTH";
                  const isCrossed = row.call.crossed_book || row.put.crossed_book;
                  const rowTone = isCrossed
                    ? "bg-[var(--color-loss-tint)] border-l-2 border-[var(--color-loss)]"
                    : isSynth
                      ? "bg-[var(--color-warn-tint)]"
                      : row.is_atm
                        ? "bg-[var(--color-info-tint)] font-medium"
                        : "";
                  return (
                    <tr
                      key={row.strike_1e4}
                      data-strike={row.strike_1e4}
                      data-provenance={row.call.provenance}
                      data-crossed={isCrossed ? "true" : "false"}
                      className={`border-b hover:bg-muted/40 ${rowTone}`}
                    >
                      <td className="px-2 py-2">
                        <div className="flex items-center gap-1">
                          <button
                            type="button"
                            aria-label={`Toggle 5-level depth for strike ${formatPrice1e4(row.strike_1e4)}`}
                            onClick={() =>
                              setExpandedStrike(isExpanded ? null : row.strike_1e4)
                            }
                            className="rounded p-0.5 hover:bg-muted"
                          >
                            {isExpanded ? (
                              <ChevronDown className="h-3.5 w-3.5" />
                            ) : (
                              <ChevronRight className="h-3.5 w-3.5" />
                            )}
                          </button>
                          <Badge
                            variant={
                              isCrossed
                                ? "destructive"
                                : isSynth
                                  ? "warning"
                                  : row.call.provenance === "LIVE_REAL"
                                    ? "success"
                                    : "secondary"
                            }
                          >
                            {isCrossed ? "Crossed Book" : provenanceLabel(row.call.provenance)}
                          </Badge>
                        </div>
                      </td>
                      <td className="tabular-nums px-2 py-2 text-right">
                        {formatGreek1e4(row.call.delta_1e4)}
                      </td>
                      <td className="tabular-nums px-2 py-2 text-right">
                        {formatBpsPct(row.call.iv_bps)}
                      </td>
                      <td className="tabular-nums px-2 py-2 text-right">
                        {formatPrice1e4(row.call.ltp_1e4)}
                      </td>
                      <td className="tabular-nums px-3 py-2 text-center font-semibold">
                        {formatPrice1e4(row.strike_1e4)}
                        {row.is_atm && (
                          <span className="ml-1 rounded bg-primary/20 px-1 text-[10px]">ATM</span>
                        )}
                      </td>
                      <td className="tabular-nums px-2 py-2 text-right">
                        {formatPrice1e4(row.put.ltp_1e4)}
                      </td>
                      <td className="tabular-nums px-2 py-2 text-right">
                        {formatBpsPct(row.put.iv_bps)}
                      </td>
                      <td className="tabular-nums px-2 py-2 text-right">
                        {formatGreek1e4(row.put.delta_1e4)}
                      </td>
                      <td className="tabular-nums px-2 py-2 text-right">
                        {formatPaiseInr(row.call.gex_paise)}
                      </td>
                    </tr>
                  );
                })}
                {win.bottomSpacerPx > 0 && (
                  <tr aria-hidden="true" style={{ height: `${win.bottomSpacerPx}px` }}>
                    <td colSpan={9} />
                  </tr>
                )}
              </tbody>
            </table>
          </div>

          {expandedStrike !== null && (
            <div className="mt-4 rounded-md border p-3">
              {rows
                .filter((r) => r.strike_1e4 === expandedStrike)
                .map((r) => (
                  <div key={r.strike_1e4} className="grid gap-4 md:grid-cols-2">
                    <div>
                      <h3 className="mb-2 text-xs font-semibold">
                        Call 5-Level Depth — Strike {formatPrice1e4(r.strike_1e4)}
                      </h3>
                      <div className="grid grid-cols-4 gap-1 text-xs font-mono">
                        <span className="text-muted-foreground">Bid Qty</span>
                        <span className="text-muted-foreground">Bid</span>
                        <span className="text-muted-foreground">Ask</span>
                        <span className="text-muted-foreground">Ask Qty</span>
                        {r.call.bids.slice(0, 5).map((b, i) => {
                          const a = r.call.asks[i];
                          return (
                            <div key={i} className="contents">
                              <span>{b.qty}</span>
                              <span className="text-[var(--color-profit-text)]">
                                {formatPrice1e4(b.price_1e4)}
                              </span>
                              <span className="text-[var(--color-loss-text)]">
                                {a ? formatPrice1e4(a.price_1e4) : "—"}
                              </span>
                              <span>{a ? a.qty : 0}</span>
                            </div>
                          );
                        })}
                      </div>
                    </div>
                    <div>
                      <h3 className="mb-2 text-xs font-semibold">
                        Put 5-Level Depth — Strike {formatPrice1e4(r.strike_1e4)}
                      </h3>
                      <div className="grid grid-cols-4 gap-1 text-xs font-mono">
                        <span className="text-muted-foreground">Bid Qty</span>
                        <span className="text-muted-foreground">Bid</span>
                        <span className="text-muted-foreground">Ask</span>
                        <span className="text-muted-foreground">Ask Qty</span>
                        {r.put.bids.slice(0, 5).map((b, i) => {
                          const a = r.put.asks[i];
                          return (
                            <div key={i} className="contents">
                              <span>{b.qty}</span>
                              <span className="text-[var(--color-profit-text)]">
                                {formatPrice1e4(b.price_1e4)}
                              </span>
                              <span className="text-[var(--color-loss-text)]">
                                {a ? formatPrice1e4(a.price_1e4) : "—"}
                              </span>
                              <span>{a ? a.qty : 0}</span>
                            </div>
                          );
                        })}
                      </div>
                    </div>
                  </div>
                ))}
            </div>
          )}
        </CardContent>
      </Card>
    </div>
  );
}
