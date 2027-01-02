import { useState } from "react";
import { CheckCircle2, ChevronDown, ChevronUp, FileSearch, Play, ShieldCheck, XCircle } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { formatBpsPct, formatPaiseInr } from "@/lib/api";
import type { DiscoveryWinnerCard } from "@/pages/strategy/types";

export interface PaperReadyStrategySectionProps {
  winners: DiscoveryWinnerCard[];
  colorblindPalette?: boolean;
  onSendToPaper: (winner: DiscoveryWinnerCard) => void;
  onInspectRules: (winner: DiscoveryWinnerCard) => void;
}

function buildSparklinePoints(values: number[]): string {
  if (values.length === 0) return "";
  const min = Math.min(...values);
  const max = Math.max(...values);
  const range = Math.max(1, max - min);
  return values
    .map((v, idx) => {
      const x = (idx / Math.max(1, values.length - 1)) * 120;
      const y = 34 - ((v - min) / range) * 28;
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(" ");
}

export function PaperReadyStrategySection({
  winners,
  colorblindPalette = false,
  onSendToPaper,
  onInspectRules,
}: PaperReadyStrategySectionProps) {
  const [expandedId, setExpandedId] = useState<string | null>(winners[0]?.strategy_id ?? null);

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-baseline justify-between gap-2">
        <div>
          <h3 className="text-base font-semibold">Paper-Ready Winners (1 per Broker Segment)</h3>
          <p className="text-xs text-muted-foreground">
            Each strategy is locked to its assigned broker segment and always trades intraday only.
          </p>
        </div>
        <Badge variant="outline" className="text-xs">
          Zero overnight carry
        </Badge>
      </div>

      <div className="grid grid-cols-1 gap-4 xl:grid-cols-3">
        {winners.map((w) => {
          const isExpanded = expandedId === w.strategy_id;
          const sparkColor = colorblindPalette ? "#0072B2" : "#10b981";
          const passCount = w.six_stage_scorecard.filter((s) => s.passed).length;

          return (
            <Card key={w.strategy_id} className="flex flex-col border-border/80">
              <CardHeader className="pb-2">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <Badge variant="secondary" className="text-[11px]">
                    {w.broker_label} · {w.segment}
                  </Badge>
                  <Badge
                    variant="outline"
                    className={
                      w.in_paper_shadow
                        ? "border-sky-500/50 text-sky-400 text-[10px]"
                        : colorblindPalette
                          ? "border-sky-500/50 text-sky-300 text-[10px]"
                          : "border-emerald-500/50 text-emerald-400 text-[10px]"
                    }
                  >
                    {w.in_paper_shadow ? "In Paper Trading" : "Paper-Ready"}
                  </Badge>
                </div>
                <CardTitle className="text-base pt-1">{w.title}</CardTitle>
                <CardDescription className="flex flex-wrap items-center gap-2 text-xs">
                  <span>{w.product_rule}</span>
                  <span>·</span>
                  <span className="font-mono text-[11px]">ID {w.fingerprint_12}</span>
                </CardDescription>
              </CardHeader>

              <CardContent className="flex-1 space-y-3">
                <div className="flex items-center justify-between gap-3 rounded-md border border-border/60 bg-muted/20 p-2.5">
                  <div className="grid grid-cols-2 gap-x-4 gap-y-1 text-xs">
                    <span className="text-muted-foreground">Risk-adjusted</span>
                    <span className="font-semibold tabular-nums">
                      {(w.after_cost_sharpe_bps / 10_000).toFixed(2)}
                    </span>
                    <span className="text-muted-foreground">Win rate</span>
                    <span className="font-medium tabular-nums">{formatBpsPct(w.win_rate_bps)}</span>
                    <span className="text-muted-foreground">Worst dip</span>
                    <span className="font-medium tabular-nums">{formatBpsPct(w.max_dd_bps)}</span>
                    <span className="text-muted-foreground">Sample</span>
                    <span className="font-medium tabular-nums">{w.oos_trades} trades</span>
                  </div>
                  <svg viewBox="0 0 120 40" className="h-10 w-28 shrink-0" aria-hidden="true">
                    <polyline
                      fill="none"
                      stroke={sparkColor}
                      strokeWidth="2"
                      points={buildSparklinePoints(w.sparkline_bps)}
                    />
                  </svg>
                </div>

                <div className="flex flex-wrap items-center justify-between gap-2 text-xs rounded-md bg-muted/30 px-2.5 py-2">
                  <span className="text-muted-foreground">Minimum cash needed</span>
                  <span className="font-semibold tabular-nums">
                    {formatPaiseInr(w.capital_spec.min_required_broker_capital_paise)}
                  </span>
                </div>

                {w.cash_shortfall_paise > 0 ? (
                  <div className="rounded-md border border-amber-500/40 bg-amber-500/10 px-2.5 py-1.5 text-xs text-amber-300">
                    Shortfall vs available {w.broker_label} cash: {formatPaiseInr(w.cash_shortfall_paise)}
                  </div>
                ) : null}

                <div className="flex items-center justify-between text-xs">
                  <span className="inline-flex items-center gap-1 text-emerald-400">
                    <ShieldCheck className="h-3.5 w-3.5" />
                    {passCount}/6 safety checks passed
                  </span>
                  <button
                    type="button"
                    className="inline-flex items-center gap-1 text-primary hover:underline"
                    onClick={() => setExpandedId(isExpanded ? null : w.strategy_id)}
                  >
                    {isExpanded ? (
                      <>
                        Hide details <ChevronUp className="h-3.5 w-3.5" />
                      </>
                    ) : (
                      <>
                        Show breakdown <ChevronDown className="h-3.5 w-3.5" />
                      </>
                    )}
                  </button>
                </div>

                {isExpanded ? (
                  <div className="space-y-3 border-t border-border/60 pt-3 text-xs">
                    <div>
                      <div className="font-medium mb-1.5">Plain-English Rule Flow</div>
                      <div className="space-y-1.5">
                        {w.rule_flow_steps.map((step) => (
                          <div key={step.title} className="rounded border border-border/50 bg-muted/20 p-2">
                            <div className="font-medium">
                              <span className="text-[10px] uppercase tracking-wide text-muted-foreground mr-1.5">
                                {step.kind.replace("_", " ")}
                              </span>
                              {step.title}
                            </div>
                            <p className="text-[11px] text-muted-foreground mt-0.5">{step.detail}</p>
                          </div>
                        ))}
                      </div>
                    </div>

                    <div>
                      <div className="font-medium mb-1.5">Fee &amp; Tax Realism (Exact INR)</div>
                      <div className="rounded border border-border/50 divide-y divide-border/40 text-[11px]">
                        <div className="flex justify-between px-2 py-1">
                          <span className="text-muted-foreground">Gross profit</span>
                          <span className="tabular-nums">{formatPaiseInr(w.fee_realism.gross_profit_paise)}</span>
                        </div>
                        <div className="flex justify-between px-2 py-1">
                          <span className="text-muted-foreground">Brokerage</span>
                          <span className="tabular-nums text-rose-400">
                            -{formatPaiseInr(w.fee_realism.brokerage_paise)}
                          </span>
                        </div>
                        <div className="flex justify-between px-2 py-1">
                          <span className="text-muted-foreground">Transaction tax (STT/CTT)</span>
                          <span className="tabular-nums text-rose-400">
                            -{formatPaiseInr(w.fee_realism.stt_paise)}
                          </span>
                        </div>
                        <div className="flex justify-between px-2 py-1">
                          <span className="text-muted-foreground">Exchange, stamp &amp; GST</span>
                          <span className="tabular-nums text-rose-400">
                            -{formatPaiseInr(w.fee_realism.exchange_stamp_gst_paise)}
                          </span>
                        </div>
                        <div className="flex justify-between px-2 py-1">
                          <span className="text-muted-foreground">Estimated slippage</span>
                          <span className="tabular-nums text-rose-400">
                            -{formatPaiseInr(w.fee_realism.slippage_paise)}
                          </span>
                        </div>
                        <div className="flex justify-between px-2 py-1.5 font-semibold bg-muted/30">
                          <span>Net profit after costs</span>
                          <span className="tabular-nums text-emerald-400">
                            {formatPaiseInr(w.fee_realism.net_profit_paise)}
                          </span>
                        </div>
                      </div>
                      <p className="text-[10px] text-muted-foreground mt-1">{w.fee_realism.tax_note}</p>
                    </div>

                    <div>
                      <div className="font-medium mb-1.5">Unseen Monthly Results</div>
                      <div className="grid grid-cols-6 gap-1.5 items-end h-16">
                        {w.unseen_months.map((m) => {
                          const absMax = Math.max(100, ...w.unseen_months.map((x) => Math.abs(x.return_bps)));
                          const heightPct = Math.max(12, Math.round((Math.abs(m.return_bps) / absMax) * 100));
                          const pos = m.return_bps >= 0;
                          return (
                            <div key={m.month} className="flex flex-col items-center gap-0.5">
                              <div className="h-10 w-full flex items-end justify-center">
                                <div
                                  className={`w-full rounded-t ${
                                    pos
                                      ? colorblindPalette
                                        ? "bg-sky-500/80"
                                        : "bg-emerald-500/80"
                                      : colorblindPalette
                                        ? "bg-orange-500/80"
                                        : "bg-rose-500/80"
                                  }`}
                                  style={{ height: `${heightPct}%` }}
                                  title={`${m.month}: ${formatBpsPct(m.return_bps)}`}
                                />
                              </div>
                              <span className="text-[9px] text-muted-foreground">{m.month.split(" ")[0]}</span>
                            </div>
                          );
                        })}
                      </div>
                    </div>

                    <div>
                      <div className="font-medium mb-1.5">6-Stage Validation Scorecard</div>
                      <div className="space-y-1">
                        {w.six_stage_scorecard.map((s) => (
                          <div key={s.stage} className="flex items-center justify-between gap-2 text-[11px]">
                            <span className="inline-flex items-center gap-1.5 min-w-0">
                              {s.passed ? (
                                <CheckCircle2 className="h-3.5 w-3.5 text-emerald-400 shrink-0" />
                              ) : (
                                <XCircle className="h-3.5 w-3.5 text-rose-400 shrink-0" />
                              )}
                              <span className="truncate">{s.name}</span>
                            </span>
                            <span className="tabular-nums text-muted-foreground shrink-0">
                              {s.observed} ({s.threshold})
                            </span>
                          </div>
                        ))}
                      </div>
                    </div>
                  </div>
                ) : null}

                <div className="flex flex-wrap gap-2 pt-2 mt-auto">
                  <Button
                    size="sm"
                    disabled={w.in_paper_shadow}
                    onClick={() => onSendToPaper(w)}
                    className="flex-1 min-w-[140px]"
                  >
                    <Play className="h-3.5 w-3.5 mr-1" />
                    {w.in_paper_shadow ? "Running in Paper" : "Send to Paper Trading"}
                  </Button>
                  <Button size="sm" variant="outline" onClick={() => onInspectRules(w)}>
                    <FileSearch className="h-3.5 w-3.5 mr-1" />
                    Inspect Rules
                  </Button>
                </div>
              </CardContent>
            </Card>
          );
        })}
      </div>
    </div>
  );
}
