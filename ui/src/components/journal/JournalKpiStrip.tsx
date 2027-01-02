import { Badge } from "@/components/ui/badge";
import { Card, CardContent } from "@/components/ui/card";
import { formatBpsPct, formatPaiseCompactInr } from "@/lib/api";
import { formatPfFromBps, formatSignedPaise, pnlColor } from "./journalFormatters";

export interface JournalKpiStripProps {
  netPnlPaise: number;
  winRateBps: number;
  profitFactorBps: number;
  maxDrawdownPaise: number;
  tradeCount: number;
  winCount: number;
  lossCount: number;
  avgEntryEffBps: number;
  avgExitEffBps: number;
  totalFeesPaise: number;
  casCompliant: boolean;
}

export function JournalKpiStrip({
  netPnlPaise,
  winRateBps,
  profitFactorBps,
  maxDrawdownPaise,
  tradeCount,
  winCount,
  lossCount,
  avgEntryEffBps,
  avgExitEffBps,
  totalFeesPaise,
  casCompliant,
}: JournalKpiStripProps) {
  const tiles = [
    {
      label: "Net Profit (After Fees)",
      value: formatSignedPaise(netPnlPaise, true),
      sub: `${tradeCount} trades · ${winCount}W / ${lossCount}L`,
      color: pnlColor(netPnlPaise),
    },
    {
      label: "Win Rate & Profit Factor",
      value: formatBpsPct(winRateBps),
      sub: `Profit factor ${formatPfFromBps(profitFactorBps)}×`,
      color: "var(--color-text-primary, inherit)",
    },
    {
      label: "Largest Drawdown",
      value: formatPaiseCompactInr(maxDrawdownPaise),
      sub: "Peak-to-trough intraday dip",
      color: maxDrawdownPaise > 0 ? "var(--color-loss)" : "var(--color-profit)",
    },
    {
      label: "Entry / Exit Timing",
      value: `${Math.round(avgEntryEffBps / 100)}% / ${Math.round(avgExitEffBps / 100)}%`,
      sub: "Captured vs best available price",
      color: "var(--color-profit)",
    },
    {
      label: "Fees & Taxes Paid",
      value: formatPaiseCompactInr(totalFeesPaise),
      sub: "Brokerage, STT, stamp & GST",
      color: "var(--color-text-primary, inherit)",
    },
  ];

  return (
    <div className="space-y-2" data-testid="journal-kpi-strip">
      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-5">
        {tiles.map((t) => (
          <Card key={t.label} className="border-border/70 bg-card/80">
            <CardContent className="p-3.5">
              <div className="text-[11px] font-medium text-muted-foreground">{t.label}</div>
              <div
                className="mt-1 font-mono text-lg font-semibold tabular-nums"
                style={{ color: t.color }}
              >
                {t.value}
              </div>
              <div className="mt-0.5 text-[11px] text-muted-foreground">{t.sub}</div>
            </CardContent>
          </Card>
        ))}
      </div>
      <div className="flex flex-wrap items-center gap-2 text-[11px]">
        <Badge variant="outline">100% Same-Day Trades (No Overnight Carry)</Badge>
        <Badge variant={casCompliant ? "success" : "destructive"}>
          {casCompliant ? "No Auction Window Trades" : "Auction Window Violation"}
        </Badge>
      </div>
    </div>
  );
}
