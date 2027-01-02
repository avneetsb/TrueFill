import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Badge } from "@/components/ui/badge";
import { formatPaiseInr } from "@/lib/api";

interface TaxSpeculativeSplitTabProps {
  speculativeNetPaise: number;
  speculativeTurnoverPaise: number;
  nonSpeculativeNetPaise: number;
  nonSpeculativeTurnoverPaise: number;
  sttDeductedPaise: number;
}

export function TaxSpeculativeSplitTab({
  speculativeNetPaise,
  speculativeTurnoverPaise,
  nonSpeculativeNetPaise,
  nonSpeculativeTurnoverPaise,
  sttDeductedPaise,
}: TaxSpeculativeSplitTabProps) {
  return (
    <div className="space-y-4" data-testid="tax-speculative-segregation">
      <div className="grid gap-4 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <div className="flex items-center justify-between gap-2">
              <CardTitle className="text-base">Speculative (Intraday Equity)</CardTitle>
              <Badge variant="secondary">4-Yr Carry Forward</Badge>
            </div>
            <CardDescription>
              Isolated 4-year carry-forward head — losses offset speculative profits only.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-2 text-sm">
            <div className="flex items-center justify-between">
              <span className="text-muted-foreground">Net Profit (STT Deducted)</span>
              <span
                className={`font-mono font-bold ${
                  speculativeNetPaise < 0 ? "text-rose-600" : "text-emerald-600"
                }`}
              >
                {formatPaiseInr(speculativeNetPaise)}
              </span>
            </div>
            <div className="flex items-center justify-between text-xs">
              <span className="text-muted-foreground">ICAI Turnover</span>
              <span className="font-mono">{formatPaiseInr(speculativeTurnoverPaise)}</span>
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <div className="flex items-center justify-between gap-2">
              <CardTitle className="text-base">Non-Speculative (F&amp;O &amp; MCX)</CardTitle>
              <Badge variant="secondary">8-Yr Carry Forward</Badge>
            </div>
            <CardDescription>
              8-year carry-forward head — Section 36(1)(xv) STT/CTT fully deducted.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-2 text-sm">
            <div className="flex items-center justify-between">
              <span className="text-muted-foreground">
                Net Profit (ICAI Turnover {formatPaiseInr(nonSpeculativeTurnoverPaise)})
              </span>
              <span
                className={`font-mono font-bold ${
                  nonSpeculativeNetPaise < 0 ? "text-rose-600" : "text-emerald-600"
                }`}
              >
                {formatPaiseInr(nonSpeculativeNetPaise)}
              </span>
            </div>
            <div className="flex items-center justify-between text-xs">
              <span className="text-muted-foreground">Sec 36(1)(xv) STT / CTT Deducted</span>
              <span className="font-mono">{formatPaiseInr(sttDeductedPaise)}</span>
            </div>
          </CardContent>
        </Card>
      </div>
    </div>
  );
}
