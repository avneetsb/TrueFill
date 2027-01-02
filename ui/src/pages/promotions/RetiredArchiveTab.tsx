import { Archive, Lock } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import type { GovRetiredStrategyDto } from "@/lib/api";
import { formatPaiseToInr } from "./types";

interface RetiredArchiveTabProps {
  items: GovRetiredStrategyDto[];
}

/**
 * Paper `10.6` — Immutable Retired Strategies Archive.
 */
export function RetiredArchiveTab({ items }: RetiredArchiveTabProps) {
  if (items.length === 0) {
    return (
      <Card className="border-dashed border-border/70">
        <CardContent className="flex flex-col items-center justify-center py-10 text-center">
          <Archive className="h-8 w-8 text-muted-foreground/70" />
          <p className="mt-2 text-sm font-medium">No retired strategies archived yet</p>
          <p className="mt-1 text-xs text-muted-foreground">
            Completed strategy lifecycles are sealed permanently here with a cooldown timer.
          </p>
        </CardContent>
      </Card>
    );
  }

  return (
    <div className="space-y-3">
      <div className="flex items-center gap-2 text-xs text-muted-foreground">
        <Lock className="h-3.5 w-3.5 text-amber-400" />
        <Badge variant="outline" className="text-[10px] tracking-wide">
          IMMUTABLE RECORD
        </Badge>
        <span>Permanent read-only archive kept for lessons learned and cooldown tracking.</span>
      </div>
      <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
        {items.map((item) => {
          const pct = Math.min(
            100,
            Math.round((item.days_elapsed / Math.max(item.cooldown_days, 1)) * 100),
          );
          return (
            <Card key={item.postmortem_id} className="border-border/70 bg-card/80">
              <CardHeader className="pb-2">
                <div className="flex items-start justify-between gap-2">
                  <div>
                    <CardTitle className="text-base">{item.strategy_name}</CardTitle>
                    <CardDescription>{item.broker_label}</CardDescription>
                  </div>
                  <Badge variant="secondary">{item.badge_label}</Badge>
                </div>
              </CardHeader>
              <CardContent className="space-y-3 text-xs">
                <p className="text-foreground/90">{item.plain_reason}</p>
                <div className="grid grid-cols-3 gap-2 rounded-md border border-border/50 bg-background/50 p-2">
                  <div>
                    <div className="text-muted-foreground">Lifetime P&L</div>
                    <div className="font-semibold tabular-nums">
                      {formatPaiseToInr(item.lifetime_pnl_paise)}
                    </div>
                  </div>
                  <div>
                    <div className="text-muted-foreground">Trades</div>
                    <div className="font-semibold tabular-nums">{item.lifetime_trades}</div>
                  </div>
                  <div>
                    <div className="text-muted-foreground">Rule Era</div>
                    <div className="font-semibold">{item.rule_epoch_tag}</div>
                  </div>
                </div>
                <div className="space-y-1">
                  <div className="flex items-center justify-between text-muted-foreground">
                    <span>Cooldown until {item.cooldown_until_date}</span>
                    <span className="tabular-nums">
                      {item.days_elapsed}/{item.cooldown_days} days
                    </span>
                  </div>
                  <div className="h-1.5 w-full overflow-hidden rounded-full bg-muted">
                    <div
                      className={`h-full rounded-full ${
                        item.can_restart_practice ? "bg-emerald-500" : "bg-amber-500"
                      }`}
                      style={{ width: `${pct}%` }}
                    />
                  </div>
                </div>
                {item.notes ? (
                  <p className="text-muted-foreground">Note: {item.notes}</p>
                ) : null}
              </CardContent>
            </Card>
          );
        })}
      </div>
    </div>
  );
}
