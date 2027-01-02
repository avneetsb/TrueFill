import { Badge } from "@/components/ui/badge";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { formatPaiseInr } from "@/lib/api";
import { LOSS_COLOR, PROFIT_COLOR } from "./journalFormatters";

export interface AttributionWaterfallData {
  base_signal_paise: number;
  regime_routing_paise: number;
  ml_entry_exit_paise: number;
  position_mgmt_paise: number;
  l5_slippage_paise: number;
  statutory_charges_paise: number;
  net_pnl_paise: number;
  discrepancy_paise: number;
}

export interface WaterfallChartProps {
  waterfall: AttributionWaterfallData;
}

export function WaterfallChart({ waterfall }: WaterfallChartProps) {
  const rows = [
    { label: "Base Signal", value: waterfall.base_signal_paise, negativeCost: false },
    { label: "Market Mood Routing", value: waterfall.regime_routing_paise, negativeCost: false },
    { label: "AI Entry & Exit Overlay", value: waterfall.ml_entry_exit_paise, negativeCost: false },
    { label: "Position Management", value: waterfall.position_mgmt_paise, negativeCost: false },
    { label: "Order Book Slippage", value: -waterfall.l5_slippage_paise, negativeCost: true },
    { label: "Statutory Taxes & Fees", value: -waterfall.statutory_charges_paise, negativeCost: true },
    { label: "Exact Net P&L", value: waterfall.net_pnl_paise, negativeCost: false },
  ];

  const maxAbs = rows.reduce((m, r) => Math.max(m, Math.abs(r.value)), 1);

  return (
    <Card>
      <CardHeader>
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <CardTitle>Exact Rupee P&amp;L Breakdown</CardTitle>
            <CardDescription>
              Step-by-step integer rupee breakdown from raw signal to settled profit after fees.
            </CardDescription>
          </div>
          <Badge variant={waterfall.discrepancy_paise === 0 ? "success" : "destructive"}>
            Exact Balance: {formatPaiseInr(waterfall.discrepancy_paise)} difference
          </Badge>
        </div>
      </CardHeader>
      <CardContent className="space-y-2.5">
        {rows.map((row) => {
          const widthPct = Math.min(100, Math.max(4, Math.round((Math.abs(row.value) * 100) / maxAbs)));
          const positive = row.value >= 0;
          return (
            <div key={row.label} className="space-y-1">
              <div className="flex items-center justify-between text-xs">
                <span className="font-medium">{row.label}</span>
                <span className="font-mono font-semibold">{formatPaiseInr(row.value)}</span>
              </div>
              <div className="h-2.5 w-full overflow-hidden rounded-full bg-muted">
                <div
                  className="h-full rounded-full"
                  style={{
                    width: `${widthPct}%`,
                    backgroundColor: positive ? PROFIT_COLOR : LOSS_COLOR,
                  }}
                />
              </div>
            </div>
          );
        })}
      </CardContent>
    </Card>
  );
}
