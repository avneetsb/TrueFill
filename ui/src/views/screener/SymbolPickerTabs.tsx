import { AlertTriangle, Ban, CheckCircle2, History, Lock, ShieldCheck } from "lucide-react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import type {
  ScreenerExcludedRespDto,
  ScreenerFnoHistoryRespDto,
  ScreenerQueuedSwapDto,
  ScreenerReviewGuardDto,
  ScreenerTierBudgetsDto,
  ScreenerUniverseDto,
} from "@/lib/api";
import {
  StorageBudgetBarSvg,
  SwapTimelineHighlight,
  formatBpsScore,
  formatBytesCompact,
  formatCroreFromPaise,
} from "./SymbolPickerCharts";

export function ReviewWarningsTab({
  universe,
  onSwapDecision,
  onSqueeze,
}: {
  universe: ScreenerUniverseDto;
  onSwapDecision: (swap: ScreenerQueuedSwapDto, decision: "APPROVE_FOR_SATURDAY" | "KEEP_INCUMBENT") => void;
  onSqueeze: () => void;
}) {
  const guards: ScreenerReviewGuardDto[] = universe.review_guards ?? [];
  const swaps: ScreenerQueuedSwapDto[] = universe.queued_swaps ?? [];

  return (
    <div className="space-y-4" data-testid="tab-review-warnings">
      <div className="grid gap-4 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2 text-base">
              <ShieldCheck className="h-4 w-4 text-emerald-400" /> Active Review Guards
            </CardTitle>
            <CardDescription>
              Automatic dwell, swap-margin, cash-cushion, and empty-feed safety checks.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-2">
            {guards.map((g) => (
              <div
                key={g.guard_id}
                className="flex items-start justify-between gap-2 rounded-lg border border-border bg-muted/30 p-3 text-xs"
              >
                <div>
                  <div className="font-semibold text-foreground">{g.guard_name}</div>
                  <p className="mt-0.5 text-muted-foreground">{g.protection_summary}</p>
                </div>
                <Badge variant={g.severity === "ok" ? "secondary" : "destructive"}>
                  {g.status_label}
                </Badge>
              </div>
            ))}
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="flex flex-row items-start justify-between gap-2">
            <div>
              <CardTitle className="flex items-center gap-2 text-base">
                <AlertTriangle className="h-4 w-4 text-amber-400" /> Queued Weekly Swaps
              </CardTitle>
              <CardDescription>Next scheduled swap: {universe.next_review_ist ?? "Saturday 09:00 IST"}.</CardDescription>
            </div>
            <Button variant="outline" size="sm" onClick={onSqueeze}>
              Free Disk Space
            </Button>
          </CardHeader>
          <CardContent className="space-y-3">
            <SwapTimelineHighlight />
            {swaps.length === 0 ? (
              <p className="text-xs text-muted-foreground">
                No weekly swaps queued right now. Current Tier-A leaders exceed all backups.
              </p>
            ) : (
              swaps.map((s) => (
                <div key={s.swap_id} className="space-y-2 rounded-lg border border-border bg-muted/30 p-3 text-xs">
                  <div className="flex items-center justify-between gap-2">
                    <span className="font-mono font-semibold text-foreground">
                      {s.out_symbol_short} ({formatBpsScore(s.out_score_bps)}) &rarr; {s.in_symbol_short} ({formatBpsScore(s.in_score_bps)})
                    </span>
                    <Badge variant="outline">{s.decision_status}</Badge>
                  </div>
                  <p className="text-muted-foreground">{s.in_reason}</p>
                  <div className="flex justify-end gap-2">
                    <Button size="sm" variant="outline" onClick={() => onSwapDecision(s, "KEEP_INCUMBENT")}>
                      Keep Current
                    </Button>
                    <Button size="sm" onClick={() => onSwapDecision(s, "APPROVE_FOR_SATURDAY")}>
                      Approve Swap
                    </Button>
                  </div>
                </div>
              ))
            )}
          </CardContent>
        </Card>
      </div>
    </div>
  );
}

export function ExcludedBansTab({
  data,
  onClearManual,
}: {
  data: ScreenerExcludedRespDto | null;
  onClearManual: (item: ScreenerExcludedRespDto["items"][number]) => void;
}) {
  if (!data) {
    return <p className="text-sm text-muted-foreground">Loading excluded symbols and exchange bans...</p>;
  }
  return (
    <div className="space-y-4" data-testid="tab-excluded-bans">
      <Alert>
        <Ban className="h-4 w-4" />
        <AlertTitle>Hard Blocks Cannot Be Overridden</AlertTitle>
        <AlertDescription>{data.shortable_eq_callout}</AlertDescription>
      </Alert>

      <div className="grid gap-3 sm:grid-cols-4">
        {[
          ["Total Blocked", data.total],
          ["Hard Exchange Blocks", data.hard_blocks],
          ["Temp F&O Bans", data.temp_bans],
          ["Manual Excludes", data.manual_excludes],
        ].map(([label, val]) => (
          <Card key={label as string}>
            <CardHeader className="pb-2">
              <CardDescription>{label as string}</CardDescription>
              <CardTitle className="font-mono text-2xl tabular-nums">{val as number}</CardTitle>
            </CardHeader>
          </Card>
        ))}
      </div>

      <Card>
        <CardContent className="pt-4">
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Symbol</TableHead>
                <TableHead>Category</TableHead>
                <TableHead>Segment</TableHead>
                <TableHead>Reason</TableHead>
                <TableHead>Effective</TableHead>
                <TableHead className="text-right">Action</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {data.items.map((item) => (
                <TableRow key={`${item.symbol}-${item.reason_code}`}>
                  <TableCell className="font-mono text-xs font-semibold">{item.symbol}</TableCell>
                  <TableCell>
                    <Badge variant={item.operator_removable ? "secondary" : "destructive"}>
                      {item.category}
                    </Badge>
                  </TableCell>
                  <TableCell className="text-xs">{item.segment}</TableCell>
                  <TableCell className="text-xs text-muted-foreground">{item.plain_english_reason}</TableCell>
                  <TableCell className="font-mono text-xs">{item.effective_at_ist}</TableCell>
                  <TableCell className="text-right">
                    {item.operator_removable ? (
                      <Button size="sm" variant="outline" onClick={() => onClearManual(item)}>
                        Restore
                      </Button>
                    ) : (
                      <span className="inline-flex items-center gap-1 text-xs text-muted-foreground">
                        <Lock className="h-3 w-3" /> Locked
                      </span>
                    )}
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </CardContent>
      </Card>
    </div>
  );
}

export function FnoHistoryTab({ data }: { data: ScreenerFnoHistoryRespDto | null }) {
  if (!data) {
    return <p className="text-sm text-muted-foreground">Loading 5-year F&amp;O eligibility and lot-size history...</p>;
  }
  return (
    <div className="space-y-4" data-testid="tab-fno-history">
      <div className="grid gap-4 md:grid-cols-2">
        {[data.pre_aug_2024, data.post_aug_2024].map((era) => (
          <Card key={era.era_label}>
            <CardHeader className="pb-2">
              <CardDescription>SEBI Eligibility Era</CardDescription>
              <CardTitle className="flex items-center gap-2 text-base">
                <History className="h-4 w-4" /> {era.era_label}
              </CardTitle>
            </CardHeader>
            <CardContent className="grid grid-cols-2 gap-2 text-xs font-mono">
              <div>MQSOS: {formatCroreFromPaise(era.mqsos_paise)}</div>
              <div>MWPL: {formatCroreFromPaise(era.mwpl_paise)}</div>
              <div>ADDV: {formatCroreFromPaise(era.addv_paise)}</div>
              <div>Review Day: {era.psf_review_day}</div>
            </CardContent>
          </Card>
        ))}
      </div>

      <Alert>
        <CheckCircle2 className="h-4 w-4" />
        <AlertTitle>Point-in-Time Lot Sizing</AlertTitle>
        <AlertDescription>{data.multi_lot_callout}</AlertDescription>
      </Alert>

      <Card>
        <CardHeader>
          <CardTitle className="text-base">Historical Lot-Size Transitions (2021–2026)</CardTitle>
        </CardHeader>
        <CardContent>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Contract</TableHead>
                <TableHead>Exchange</TableHead>
                <TableHead>Era 1</TableHead>
                <TableHead>Era 2</TableHead>
                <TableHead>Era 3</TableHead>
                <TableHead>Cadence</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {data.lot_transitions.map((row) => (
                <TableRow key={row.label}>
                  <TableCell className="font-mono text-xs font-semibold">{row.label}</TableCell>
                  <TableCell className="text-xs">{row.exchange}</TableCell>
                  <TableCell className="font-mono text-xs">{row.era_1}</TableCell>
                  <TableCell className="font-mono text-xs">{row.era_2}</TableCell>
                  <TableCell className="font-mono text-xs">{row.era_3}</TableCell>
                  <TableCell className="text-xs">{row.expiry_cadence}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </CardContent>
      </Card>
    </div>
  );
}

export function DiskBudgetTab({
  budgets,
  onOpenExclude,
}: {
  budgets: ScreenerTierBudgetsDto | null;
  onOpenExclude: (canonicalId: string) => void;
}) {
  if (!budgets) {
    return <p className="text-sm text-muted-foreground">Loading per-symbol storage footprint...</p>;
  }
  return (
    <div className="space-y-4" data-testid="tab-disk-budget">
      <StorageBudgetBarSvg budget={budgets.storage_budget} />
      <Card>
        <CardHeader>
          <CardTitle className="text-base">Per-Symbol 5-Year Storage Footprint &amp; Pin Status</CardTitle>
          <CardDescription>
            Transparent disk impact per tracked underlying. Open positions hold an automatic safety lock.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Symbol</TableHead>
                <TableHead>Broker Feed</TableHead>
                <TableHead className="text-right">Daily</TableHead>
                <TableHead className="text-right">5-Yr Est</TableHead>
                <TableHead>Pin Status</TableHead>
                <TableHead className="text-right">Exclude Guard</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {budgets.per_symbol_disk.map((row) => (
                <TableRow key={row.canonical_id}>
                  <TableCell className="font-mono text-xs font-semibold">{row.symbol_short}</TableCell>
                  <TableCell className="text-xs">{row.broker_segment}</TableCell>
                  <TableCell className="font-mono text-right text-xs">{formatBytesCompact(row.est_daily_bytes)}</TableCell>
                  <TableCell className="font-mono text-right text-xs">{formatBytesCompact(row.est_five_yr_bytes)}</TableCell>
                  <TableCell>
                    <Badge variant={row.system_protected ? "secondary" : "outline"}>
                      {row.system_protected ? "Pinned · Locked" : row.pin_reason === "OPERATOR_PIN" ? "Pinned by You" : "Auto-Ranked"}
                    </Badge>
                  </TableCell>
                  <TableCell className="text-right">
                    <Button size="sm" variant="outline" onClick={() => onOpenExclude(row.canonical_id)}>
                      {row.system_protected ? "Check Lock" : "Exclude"}
                    </Button>
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </CardContent>
      </Card>
    </div>
  );
}
