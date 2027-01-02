import { Badge } from "@/components/ui/badge";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import type { AdvanceTaxQuarterDto } from "@/lib/api";
import { formatPaiseInr } from "@/lib/api";

interface TaxChartsProps {
  totalIcaiTurnoverPaise: number;
  sec44abThresholdPaise: number;
  sec44abAlert: string;
  stcgPreBudgetPaise: number;
  stcgPostBudgetPaise: number;
  ltcgPreBudgetPaise: number;
  ltcgPostBudgetPaise: number;
  quarters: AdvanceTaxQuarterDto[];
}

const DEFAULT_QUARTERS: AdvanceTaxQuarterDto[] = [
  { quarter: 1, required_pct_bps: 1500, cumulative_required_paise: 0, cumulative_paid_paise: 0, shortfall_paise: 0, sec_234c_interest_paise: 0 },
  { quarter: 2, required_pct_bps: 4500, cumulative_required_paise: 0, cumulative_paid_paise: 0, shortfall_paise: 0, sec_234c_interest_paise: 0 },
  { quarter: 3, required_pct_bps: 7500, cumulative_required_paise: 0, cumulative_paid_paise: 0, shortfall_paise: 0, sec_234c_interest_paise: 0 },
  { quarter: 4, required_pct_bps: 10000, cumulative_required_paise: 0, cumulative_paid_paise: 0, shortfall_paise: 0, sec_234c_interest_paise: 0 },
];

export function TaxCharts({
  totalIcaiTurnoverPaise,
  sec44abThresholdPaise,
  sec44abAlert,
  stcgPreBudgetPaise,
  stcgPostBudgetPaise,
  ltcgPreBudgetPaise,
  ltcgPostBudgetPaise,
  quarters,
}: TaxChartsProps) {
  const safeThreshold = sec44abThresholdPaise > 0 ? sec44abThresholdPaise : 100_000_000_000;
  const pct = Math.min(100, Math.max(0, Math.round((totalIcaiTurnoverPaise * 100) / safeThreshold)));
  const gaugeColor =
    sec44abAlert === "MANDATORY_AUDIT_100_PCT"
      ? "bg-rose-500"
      : sec44abAlert === "WARN_95_PCT"
        ? "bg-amber-500"
        : sec44abAlert === "WARN_80_PCT"
          ? "bg-yellow-500"
          : "bg-emerald-500";

  const rows = quarters.length > 0 ? quarters : DEFAULT_QUARTERS;
  const maxReq = Math.max(
    1,
    ...rows.map((q) => Math.max(q.cumulative_required_paise, q.cumulative_paid_paise)),
  );

  return (
    <div className="grid gap-4 lg:grid-cols-3" data-testid="tax-charts-grid">
      <Card>
        <CardHeader className="pb-2">
          <div className="flex items-center justify-between gap-2">
            <CardTitle className="text-sm font-medium">Audit Turnover Gauge (Sec 44AB)</CardTitle>
            <Badge variant={sec44abAlert === "CLEAR" ? "success" : "destructive"}>
              {sec44abAlert === "CLEAR" ? "Clear" : sec44abAlert.replaceAll("_", " ")}
            </Badge>
          </div>
          <CardDescription>
            {pct}% of {formatPaiseInr(safeThreshold)} digital limit
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-2">
          <div className="h-3 w-full overflow-hidden rounded-full bg-muted">
            <div
              className={`h-full transition-all ${gaugeColor}`}
              style={{ width: `${pct}%` }}
              role="progressbar"
              aria-valuenow={pct}
              aria-valuemin={0}
              aria-valuemax={100}
            />
          </div>
          <div className="flex justify-between text-[11px] text-muted-foreground font-mono">
            <span>{formatPaiseInr(totalIcaiTurnoverPaise)}</span>
            <span>80% · 95% · 100%</span>
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="text-sm font-medium">Mid-Year Budget 2024 Split</CardTitle>
          <CardDescription>Before vs on/after 23 July 2024</CardDescription>
        </CardHeader>
        <CardContent className="space-y-1.5 text-xs">
          <div className="flex items-center justify-between">
            <span className="text-muted-foreground">STCG pre-23 Jul (15%)</span>
            <span className="font-mono font-medium">{formatPaiseInr(stcgPreBudgetPaise)}</span>
          </div>
          <div className="flex items-center justify-between">
            <span className="text-muted-foreground">STCG post-23 Jul (20%)</span>
            <span className="font-mono font-medium">{formatPaiseInr(stcgPostBudgetPaise)}</span>
          </div>
          <div className="flex items-center justify-between border-t pt-1.5">
            <span className="text-muted-foreground">LTCG pre-23 Jul (10%)</span>
            <span className="font-mono font-medium">{formatPaiseInr(ltcgPreBudgetPaise)}</span>
          </div>
          <div className="flex items-center justify-between">
            <span className="text-muted-foreground">LTCG post-23 Jul (12.5%)</span>
            <span className="font-mono font-medium">{formatPaiseInr(ltcgPostBudgetPaise)}</span>
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="text-sm font-medium">Advance Tax Installments</CardTitle>
          <CardDescription>Q1 15% · Q2 45% · Q3 75% · Q4 100%</CardDescription>
        </CardHeader>
        <CardContent>
          <div className="grid grid-cols-4 gap-2 pt-1">
            {rows.map((q) => {
              const reqH = Math.round((q.cumulative_required_paise * 100) / maxReq);
              const paidH = Math.round((q.cumulative_paid_paise * 100) / maxReq);
              return (
                <div key={q.quarter} className="flex flex-col items-center gap-1 text-[11px]">
                  <div className="flex h-16 w-full items-end justify-center gap-1 rounded bg-muted/40 p-1">
                    <div
                      className="w-2.5 rounded-t bg-slate-400"
                      style={{ height: `${Math.max(reqH, 4)}%` }}
                      title={`Required: ${formatPaiseInr(q.cumulative_required_paise)}`}
                    />
                    <div
                      className={`w-2.5 rounded-t ${q.shortfall_paise > 0 ? "bg-rose-500" : "bg-emerald-500"}`}
                      style={{ height: `${Math.max(paidH, 4)}%` }}
                      title={`Paid: ${formatPaiseInr(q.cumulative_paid_paise)}`}
                    />
                  </div>
                  <span className="font-medium">Q{q.quarter}</span>
                  <span className="font-mono text-[10px] text-muted-foreground">
                    {Math.round(q.required_pct_bps / 100)}%
                  </span>
                </div>
              );
            })}
          </div>
        </CardContent>
      </Card>
    </div>
  );
}
