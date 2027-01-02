import { ArrowRightLeft, PauseOctagon, ShieldCheck } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import type { GovBrokerSlotSummaryDto, GovMatrixCellDto } from "@/lib/api";
import { cellKey, formatBpsPct, formatPaiseToInr, plainStageLabel } from "./types";

interface ActiveLiveBoardTabProps {
  cells: GovMatrixCellDto[];
  brokerSlots: GovBrokerSlotSummaryDto[];
  onSwitchBroker: (cell: GovMatrixCellDto) => void;
  onBrake: (cell: GovMatrixCellDto, targetStage: "DRAIN_ONLY" | "RETIRED") => void;
}

/**
 * Paper `10.5` — `GOVERNANCE ONLY` Active Live Board. Zero manual order-entry controls.
 */
export function ActiveLiveBoardTab({
  cells,
  brokerSlots,
  onSwitchBroker,
  onBrake,
}: ActiveLiveBoardTabProps) {
  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
        <Badge variant="outline" className="border-emerald-500/50 text-emerald-300">
          GOVERNANCE ONLY
        </Badge>
        <span>
          This board controls live strategy permissions, caps, and emergency brakes. Automated
          engines handle all entries and exits.
        </span>
      </div>

      <div className="grid grid-cols-1 gap-3 md:grid-cols-3">
        {brokerSlots.map((slot) => {
          const activeIdeas = slot.active_ideas_count ?? slot.active_ideas ?? 0;
          const maxIdeas = slot.max_ideas_cap ?? slot.max_ideas ?? 0;
          const cashPaise = slot.live_cash_paise ?? slot.available_cash_paise ?? 0;
          const bufferBps = slot.headroom_bps ?? slot.buffer_multiple_bps ?? 0;
          return (
            <Card
              key={slot.broker_account_id ?? `broker-${slot.broker_id}`}
              className="border-border/70 bg-card/80"
            >
              <CardHeader className="pb-2">
                <div className="flex items-center justify-between">
                  <CardTitle className="text-sm">{slot.broker_label}</CardTitle>
                  <Badge variant="secondary">
                    {activeIdeas}/{maxIdeas} ideas
                  </Badge>
                </div>
                <CardDescription>
                  {slot.segment_label ?? (slot.active_symbol ? `Active: ${slot.active_symbol}` : "Segment-locked")}
                </CardDescription>
              </CardHeader>
              <CardContent className="space-y-1 text-xs">
                <div className="flex justify-between">
                  <span className="text-muted-foreground">Available Cash</span>
                  <span className="font-semibold tabular-nums">
                    {formatPaiseToInr(cashPaise)}
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="text-muted-foreground">Cash Cushion</span>
                  <span className="font-semibold tabular-nums">
                    {formatBpsPct(bufferBps)}
                  </span>
                </div>
              </CardContent>
            </Card>
          );
        })}
      </div>

      {cells.length === 0 ? (
        <Card className="border-dashed border-border/70">
          <CardContent className="py-10 text-center text-sm text-muted-foreground">
            No strategies are currently trading live capital.
          </CardContent>
        </Card>
      ) : (
        <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
          {cells.map((cell) => (
            <Card key={cellKey(cell)} className="border-border/70 bg-card/85">
              <CardHeader className="pb-2">
                <div className="flex items-start justify-between gap-2">
                  <div>
                    <div className="flex items-center gap-2">
                      <CardTitle className="text-base">{cell.strategy_name}</CardTitle>
                      <Badge>{plainStageLabel(cell.stage)}</Badge>
                    </div>
                    <CardDescription>
                      {cell.broker_label} · {cell.symbol}
                    </CardDescription>
                  </div>
                  <ShieldCheck className="h-4 w-4 text-emerald-400" />
                </div>
              </CardHeader>
              <CardContent className="space-y-3 text-xs">
                <div className="grid grid-cols-3 gap-2 rounded-md border border-border/50 bg-background/50 p-2">
                  <div>
                    <div className="text-muted-foreground">Live Cap</div>
                    <div className="font-semibold tabular-nums">
                      {formatPaiseToInr(cell.capital_cap_paise)}
                    </div>
                  </div>
                  <div>
                    <div className="text-muted-foreground">30-Day P&L</div>
                    <div className="font-semibold tabular-nums">
                      {formatPaiseToInr(cell.pnl_30d_paise)}
                    </div>
                  </div>
                  <div>
                    <div className="text-muted-foreground">Cert Left</div>
                    <div className="font-semibold tabular-nums">
                      {cell.cert_expires_in_days ?? "—"} d
                    </div>
                  </div>
                </div>
                {cell.pending_resize_blocked && cell.pending_resize_summary ? (
                  <p className="rounded border border-amber-500/40 bg-amber-500/10 px-2 py-1 text-amber-200">
                    {cell.pending_resize_summary}
                  </p>
                ) : null}
                <div className="flex flex-wrap items-center gap-2">
                  <Button
                    variant="outline"
                    size="sm"
                    onClick={() => onSwitchBroker(cell)}
                  >
                    <ArrowRightLeft className="mr-1.5 h-3.5 w-3.5" />
                    Switch Broker
                  </Button>
                  <Button
                    variant="destructive"
                    size="sm"
                    onClick={() => onBrake(cell, "DRAIN_ONLY")}
                  >
                    <PauseOctagon className="mr-1.5 h-3.5 w-3.5" />
                    Wind Down
                  </Button>
                </div>
              </CardContent>
            </Card>
          ))}
        </div>
      )}
    </div>
  );
}
