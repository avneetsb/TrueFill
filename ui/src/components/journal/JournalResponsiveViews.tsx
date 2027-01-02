import { Badge } from "@/components/ui/badge";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { formatBpsPct, formatPaiseCompactInr } from "@/lib/api";
import { formatSignedPaise, humanBroker, pnlColor } from "./journalFormatters";

export interface JournalResponsiveViewsProps {
  netPnlPaise: number;
  winRateBps: number;
  tradeCount: number;
  feesPaise: number;
  decisions: Array<{
    decision_id: string;
    instrument_id: string;
    mode: string;
    taken: boolean;
    net_pnl_paise: number;
  }>;
  brokers: Array<{ broker: string; segment: string; trades: number }>;
}

/**
 * Covers Paper responsive screens 08.16 (Tablet 768px Summary), 08.17 (Phone 390px Summary),
 * 19.6 (Mobile Trade Card Feed), and 19.8 (Tablet Side-by-Side Split).
 */
export function JournalResponsiveViews({
  netPnlPaise,
  winRateBps,
  tradeCount,
  feesPaise,
  decisions,
  brokers,
}: JournalResponsiveViewsProps) {
  return (
    <div className="space-y-3 md:hidden" data-testid="journal-mobile-feed">
      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="text-sm">Today&apos;s Summary</CardTitle>
        </CardHeader>
        <CardContent className="grid grid-cols-2 gap-2 text-xs">
          <div>
            <div className="text-muted-foreground">Net Profit</div>
            <div
              className="font-mono text-sm font-semibold"
              style={{ color: pnlColor(netPnlPaise) }}
            >
              {formatSignedPaise(netPnlPaise, true)}
            </div>
          </div>
          <div>
            <div className="text-muted-foreground">Win Rate</div>
            <div className="font-mono text-sm font-semibold">{formatBpsPct(winRateBps)}</div>
          </div>
          <div>
            <div className="text-muted-foreground">Trades</div>
            <div className="font-mono text-sm font-semibold">{tradeCount}</div>
          </div>
          <div>
            <div className="text-muted-foreground">Fees</div>
            <div className="font-mono text-sm font-semibold">{formatPaiseCompactInr(feesPaise)}</div>
          </div>
        </CardContent>
      </Card>

      <div className="flex gap-2 overflow-x-auto pb-1">
        {brokers.map((b) => (
          <Badge key={b.broker} variant="outline" className="shrink-0 px-3 py-1 text-xs">
            {humanBroker(b.broker)} · {b.trades}
          </Badge>
        ))}
      </div>

      <div className="space-y-2">
        {decisions.map((d) => (
          <Card key={d.decision_id}>
            <CardContent className="flex min-h-[44px] items-center justify-between p-3 text-xs">
              <div>
                <div className="font-mono font-semibold">{d.instrument_id}</div>
                <div className="text-muted-foreground">
                  {d.mode} · {d.taken ? "Executed" : "Skipped"}
                </div>
              </div>
              <div className="font-mono font-semibold" style={{ color: pnlColor(d.net_pnl_paise) }}>
                {formatSignedPaise(d.net_pnl_paise, true)}
              </div>
            </CardContent>
          </Card>
        ))}
      </div>
    </div>
  );
}
