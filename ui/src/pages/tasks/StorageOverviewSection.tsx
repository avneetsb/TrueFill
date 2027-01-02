import { useState } from "react";
import {
  BatteryCharging,
  CheckCircle2,
  HardDrive,
  Lock,
  Pin,
  Plus,
  RefreshCw,
  ShieldAlert,
  Sparkles,
  Trash2,
  Usb,
  WifiOff,
} from "lucide-react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import {
  formatBpsPct,
  formatStorageBytes,
  type DailyChecklistResponseDto,
  type DailyHostStorageStatusDto,
  type DailyStorageTieringDto,
  type SnapshotPinDto,
} from "@/lib/api";

export type DiskTone = "healthy" | "amber" | "crimson";

export function classifyDiskTone(freePctBps: number): DiskTone {
  if (freePctBps < 1_500) return "crimson";
  if (freePctBps < 2_000) return "amber";
  return "healthy";
}

function DiskPressureGauge({
  freePctBps,
  tone,
}: {
  freePctBps: number;
  tone: DiskTone;
}) {
  const usedPct = Math.max(0, Math.min(100, 100 - Math.round(freePctBps / 100)));
  const r = 56;
  const halfCirc = Math.PI * r;
  const dash = halfCirc - (usedPct / 100) * halfCirc;
  const strokeColor =
    tone === "crimson" ? "#ef4444" : tone === "amber" ? "#f59e0b" : "#10b981";

  return (
    <svg viewBox="0 0 140 84" className="mx-auto h-24 w-40" role="img" aria-label={`Disk used ${usedPct}%`}>
      <path
        d="M 14 72 A 56 56 0 0 1 126 72"
        fill="none"
        stroke="currentColor"
        strokeOpacity={0.15}
        strokeWidth={12}
        strokeLinecap="round"
      />
      <path
        d="M 14 72 A 56 56 0 0 1 126 72"
        fill="none"
        stroke={strokeColor}
        strokeWidth={12}
        strokeLinecap="round"
        strokeDasharray={halfCirc}
        strokeDashoffset={dash}
      />
      <text
        x={70}
        y={60}
        textAnchor="middle"
        className="fill-foreground text-[18px] font-semibold tabular-nums"
      >
        {formatBpsPct(freePctBps)}
      </text>
      <text x={70} y={76} textAnchor="middle" className="fill-muted-foreground text-[10px]">
        Free Space
      </text>
    </svg>
  );
}

function StorageDonutSvg({ tiering }: { tiering: DailyStorageTieringDto | null }) {
  const buckets = tiering?.buckets ?? [];
  const total = buckets.reduce((acc, b) => acc + Math.max(0, b.bytes_used), 0);
  const colors = ["#10b981", "#6366f1", "#38bdf8", "#f59e0b", "#a855f7", "#64748b"];
  const r = 46;
  const circ = 2 * Math.PI * r;
  let offset = 0;

  return (
    <div className="flex flex-col items-center gap-4 sm:flex-row">
      <svg viewBox="0 0 120 120" className="size-32 shrink-0" role="img" aria-label="Storage breakdown by tier">
        {total === 0 ? (
          <circle cx={60} cy={60} r={r} fill="none" stroke="currentColor" strokeOpacity={0.15} strokeWidth={14} />
        ) : (
          buckets.map((bucket, idx) => {
            const frac = bucket.bytes_used / total;
            const len = Math.max(2, frac * circ);
            const curOffset = offset;
            offset += len;
            return (
              <circle
                key={bucket.tier_name}
                cx={60}
                cy={60}
                r={r}
                fill="none"
                stroke={colors[idx % colors.length]}
                strokeWidth={14}
                strokeDasharray={`${len} ${circ - len}`}
                strokeDashoffset={-curOffset}
                className="-rotate-90 origin-center"
              />
            );
          })
        )}
        <text
          x={60}
          y={57}
          textAnchor="middle"
          className="fill-foreground text-[13px] font-semibold tabular-nums"
        >
          {formatStorageBytes(tiering?.total_annual_projected_bytes ?? 0)}
        </text>
        <text x={60} y={71} textAnchor="middle" className="fill-muted-foreground text-[9px]">
          per year
        </text>
      </svg>

      <div className="w-full space-y-2 text-xs">
        {buckets.map((bucket, idx) => (
          <div key={bucket.tier_name} className="flex items-center justify-between gap-2">
            <div className="flex min-w-0 items-center gap-2">
              <span
                className="size-2.5 shrink-0 rounded-full"
                style={{ backgroundColor: colors[idx % colors.length] }}
              />
              <span className="truncate font-medium text-foreground">{bucket.tier_name}</span>
              {bucket.tax_protected ? (
                <Lock className="size-3 shrink-0 text-emerald-400" aria-label="Protected" />
              ) : null}
            </div>
            <span className="shrink-0 font-mono tabular-nums text-muted-foreground">
              {formatStorageBytes(bucket.bytes_used)}
            </span>
          </div>
        ))}
      </div>
    </div>
  );
}

export interface StorageOverviewSectionProps {
  loading: boolean;
  checklist: DailyChecklistResponseDto | null;
  storage: DailyHostStorageStatusDto | null;
  tiering: DailyStorageTieringDto | null;
  pins: SnapshotPinDto[];
  busyAction: string | null;
  onOpenCleanup: () => void;
  onChangeRetention: (days: 7 | 14 | 30) => void;
  onCreatePin: (label: string, scope: string) => void;
  onDeletePin: (pinId: string) => void;
  onReconnectRunner: () => void;
}

/** KPI strip, Storage Donut, Compression, Retention Toggle, Pins & Healthy/Alert states (`06.1`–`06.3`). */
export function StorageOverviewSection({
  loading,
  checklist,
  storage,
  tiering,
  pins,
  busyAction,
  onOpenCleanup,
  onChangeRetention,
  onCreatePin,
  onDeletePin,
  onReconnectRunner,
}: StorageOverviewSectionProps) {
  const [pinLabel, setPinLabel] = useState("");
  const [pinScope, setPinScope] = useState("NIFTY · Weekly Expiry");

  if (loading && !storage && !tiering) {
    return (
      <div className="grid gap-3 md:grid-cols-4" data-testid="storage-skeleton">
        {[1, 2, 3, 4].map((i) => (
          <Card key={i} className="h-24 animate-pulse border-border/60 bg-card/60" />
        ))}
      </div>
    );
  }

  const freePctBps = storage?.nvme_free_pct_bps ?? 0;
  const tone = classifyDiskTone(freePctBps);
  const doneCount = checklist?.done_count ?? 0;
  const totalCount = checklist?.total_count ?? 0;
  const allDone = totalCount > 0 && doneCount >= totalCount && (checklist?.failed_count ?? 0) === 0;
  const retentionDays = (tiering?.bronze_retention_days ?? storage?.bronze_retention_days ?? 14) as
    | 7
    | 14
    | 30;
  const isFirstTime = (storage?.used_lakehouse_bytes ?? 0) === 0 && (checklist?.total_count ?? 0) === 0;
  const runnerOffline = checklist !== null && !checklist.runner.connected;

  return (
    <div className="space-y-4">
      {/* Runner Disconnected Banner (06.3) */}
      {runnerOffline ? (
        <Alert variant="destructive" className="border-red-500/40 bg-red-500/10">
          <WifiOff className="size-4" />
          <AlertTitle>Background task runner is disconnected</AlertTitle>
          <AlertDescription className="flex flex-wrap items-center justify-between gap-2 text-xs">
            <span>
              Last heartbeat was {checklist?.runner.last_heartbeat_age_secs ?? 0}s ago. Automatic daily tasks are paused until reconnected.
            </span>
            <Button
              size="sm"
              variant="outline"
              disabled={busyAction === "reconnect"}
              onClick={onReconnectRunner}
            >
              <RefreshCw className={`size-3 ${busyAction === "reconnect" ? "animate-spin" : ""}`} />
              Reconnect Runner
            </Button>
          </AlertDescription>
        </Alert>
      ) : null}

      {/* Low Disk Alert Banner (<20% / <15%, 06.2) */}
      {storage && tone !== "healthy" ? (
        <Alert
          className={
            tone === "crimson"
              ? "border-red-500/50 bg-red-500/10 text-red-200"
              : "border-amber-500/50 bg-amber-500/10 text-amber-200"
          }
          data-disk-tone={tone}
        >
          <ShieldAlert className="size-4" />
          <AlertTitle>
            {tone === "crimson"
              ? "Critical disk headroom — new downloads paused"
              : "Disk headroom warning — free space below 20%"}
          </AlertTitle>
          <AlertDescription className="flex flex-wrap items-center justify-between gap-2 text-xs">
            <span>
              {formatStorageBytes(storage.nvme_free_bytes)} free ({formatBpsPct(freePctBps)}).
              Tax records and pinned snapshots remain locked during cleanup.
            </span>
            <Button size="sm" onClick={onOpenCleanup}>
              Preview Safe Cleanup
            </Button>
          </AlertDescription>
        </Alert>
      ) : null}

      {/* All Done + 7-Day Streak Banner (06.3) */}
      {allDone ? (
        <div className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-emerald-500/30 bg-emerald-500/10 px-4 py-3 text-xs">
          <div className="flex items-center gap-2.5 text-emerald-200">
            <CheckCircle2 className="size-4 text-emerald-400" />
            <div>
              <div className="font-semibold">All {doneCount} daily tasks finished cleanly</div>
              <p className="text-emerald-200/80">Your trading data, rules, and tax summaries are ready.</p>
            </div>
          </div>
          <div className="flex items-center gap-1.5">
            {(checklist?.streak_7d ?? []).map((d) => (
              <div
                key={d.day_label}
                className="flex flex-col items-center rounded-md border border-emerald-500/30 bg-background/40 px-2 py-1"
              >
                <span className="text-[10px] text-muted-foreground">{d.day_label}</span>
                <span className="font-mono text-[10px] font-semibold text-emerald-300 tabular-nums">
                  {d.done_count}/{d.total_count}
                </span>
              </div>
            ))}
          </div>
        </div>
      ) : null}

      {/* First-Time Setup / USB Unplugged Reminder (06.3) */}
      {isFirstTime ? (
        <Card className="border-indigo-500/30 bg-indigo-500/5">
          <CardContent className="flex items-center gap-3 py-4 text-xs">
            <Sparkles className="size-5 shrink-0 text-indigo-400" />
            <div>
              <div className="font-semibold text-foreground">First-time setup is queued</div>
              <p className="text-muted-foreground">
                Your first pre-market download and rule check will appear here once the daily schedule runs.
              </p>
            </div>
          </CardContent>
        </Card>
      ) : null}

      {storage && !storage.usb_backup_connected ? (
        <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-amber-500/30 bg-amber-500/10 px-4 py-2.5 text-xs text-amber-200">
          <div className="flex items-center gap-2">
            <Usb className="size-4 text-amber-400" />
            <span>
              External USB backup drive is unplugged (last verified copy {storage.usb_backup_last_copy_days_ago} days ago).
            </span>
          </div>
          <Badge variant="outline" className="border-amber-500/40 text-amber-300">
            Plug in to verify backup
          </Badge>
        </div>
      ) : null}

      {/* 4 Top KPI Tiles (06.1) */}
      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
        <Card>
          <CardHeader className="pb-2">
            <CardDescription className="text-xs">Tasks Done Today</CardDescription>
            <CardTitle className="font-mono text-2xl tabular-nums">
              {doneCount}/{totalCount || 16}
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">
            {checklist?.scheduled_count ?? 0} scheduled · {checklist?.failed_count ?? 0} failed
          </CardContent>
        </Card>

        <Card data-disk-tone={tone}>
          <CardHeader className="pb-2">
            <CardDescription className="text-xs">SSD Free Space</CardDescription>
            <CardTitle className="font-mono text-2xl tabular-nums">
              {storage ? formatBpsPct(freePctBps) : "—"} Free
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">
            {storage
              ? `${formatStorageBytes(storage.nvme_free_bytes)} of ${formatStorageBytes(storage.nvme_total_bytes)}`
              : "Loading disk telemetry"}
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-2">
            <CardDescription className="text-xs">Annual Storage Pace</CardDescription>
            <CardTitle className="font-mono text-2xl tabular-nums">
              {tiering ? formatStorageBytes(tiering.total_annual_projected_bytes) : "—"}
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">
            Target &le; {tiering ? formatStorageBytes(tiering.target_annual_bytes) : "15 GB"} / yr ·{" "}
            {tiering?.compression_ratio_x ?? 18}x smaller
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-2">
            <CardDescription className="text-xs">Tax &amp; Snapshot Protection</CardDescription>
            <CardTitle className="font-mono text-2xl tabular-nums">
              {pins.length} Pinned
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-emerald-400">
            Tax ledger {tiering ? formatStorageBytes(tiering.tax_records_bytes) : "—"} locked
          </CardContent>
        </Card>
      </div>

      {/* Main Storage Grid: Donut + Gauge + Compression & Retention */}
      <div className="grid gap-4 lg:grid-cols-3">
        <Card className="lg:col-span-2">
          <CardHeader className="flex flex-row items-start justify-between gap-2 pb-3">
            <div>
              <CardTitle className="flex items-center gap-2 text-sm">
                <HardDrive className="size-4 text-emerald-400" />
                Storage Breakdown &amp; Compression
              </CardTitle>
              <CardDescription className="text-xs">
                5-year bootstrap {tiering ? formatStorageBytes(tiering.five_year_bootstrap_bytes) : "—"} vs cap{" "}
                {tiering ? formatStorageBytes(tiering.active_cap_bytes) : "—"}
              </CardDescription>
            </div>
            <Button size="sm" variant="outline" onClick={onOpenCleanup}>
              Cleanup Preview
            </Button>
          </CardHeader>
          <CardContent className="space-y-4">
            <StorageDonutSvg tiering={tiering} />

            <div className="space-y-2 border-t border-border pt-3 text-xs">
              <div className="flex items-center justify-between">
                <span className="text-muted-foreground">Raw uncompressed annual data</span>
                <span className="font-mono tabular-nums text-muted-foreground">
                  {formatStorageBytes(tiering?.uncompressed_raw_annual_bytes ?? 0)}
                </span>
              </div>
              <div className="h-2.5 w-full overflow-hidden rounded-full bg-muted">
                <div className="h-full w-full rounded-full bg-slate-500/60" />
              </div>
              <div className="flex items-center justify-between">
                <span className="font-medium text-emerald-400">
                  After nightly compression ({tiering?.compression_ratio_x ?? 18}x reduction)
                </span>
                <span className="font-mono font-semibold tabular-nums text-emerald-400">
                  {formatStorageBytes(tiering?.total_annual_projected_bytes ?? 0)}
                </span>
              </div>
              <div className="h-2.5 w-full overflow-hidden rounded-full bg-muted">
                <div className="h-full w-[8%] rounded-full bg-emerald-500" />
              </div>
            </div>

            <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border pt-3 text-xs">
              <div>
                <div className="font-medium text-foreground">Raw buffer retention</div>
                <div className="text-muted-foreground">
                  Automatically trims verified raw captures after this window
                </div>
              </div>
              <div className="flex items-center gap-1 rounded-lg border border-border bg-background/60 p-1">
                {([7, 14, 30] as const).map((days) => (
                  <Button
                    key={days}
                    size="sm"
                    variant={retentionDays === days ? "default" : "ghost"}
                    disabled={busyAction === "retention"}
                    onClick={() => onChangeRetention(days)}
                  >
                    {days}d
                  </Button>
                ))}
              </div>
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-2">
            <CardTitle className="text-sm">Disk Pressure &amp; Power</CardTitle>
            <CardDescription className="text-xs">
              {storage?.host_profile ?? "Local Host"} · {storage?.ram_gb ?? 0} GB RAM
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-3 text-xs">
            <DiskPressureGauge freePctBps={freePctBps} tone={tone} />

            <div className="grid grid-cols-2 gap-2">
              <div className="rounded-md border border-border bg-muted/30 px-2.5 py-2">
                <div className="text-[10px] text-muted-foreground">256 GB SSD runway</div>
                <div className="font-mono font-semibold tabular-nums">
                  {tiering?.ssd_256gb_years ?? 10}+ yrs
                </div>
              </div>
              <div className="rounded-md border border-border bg-muted/30 px-2.5 py-2">
                <div className="text-[10px] text-muted-foreground">512 GB SSD runway</div>
                <div className="font-mono font-semibold tabular-nums">
                  {tiering?.ssd_512gb_years ?? 20}+ yrs
                </div>
              </div>
            </div>

            {storage?.on_battery || storage?.lane3_paused_on_battery ? (
              <div className="flex items-start gap-2 rounded-lg border border-amber-500/30 bg-amber-500/10 p-2.5 text-amber-200">
                <BatteryCharging className="mt-0.5 size-4 shrink-0 text-amber-400" />
                <span>Running on battery — heavy nightly compaction is paused until plugged in.</span>
              </div>
            ) : (
              <div className="flex items-center justify-between rounded-lg border border-border bg-background/50 px-3 py-2">
                <span className="text-muted-foreground">Monitoring logs cap</span>
                <span className="font-mono tabular-nums text-foreground">
                  {formatStorageBytes(storage?.monitoring_used_bytes ?? 0)} /{" "}
                  {formatStorageBytes(storage?.monitoring_cap_bytes ?? 0)}
                </span>
              </div>
            )}
          </CardContent>
        </Card>
      </div>

      {/* Snapshot Pins + Per-Symbol Annual Storage Table */}
      <div className="grid gap-4 lg:grid-cols-5">
        <Card className="lg:col-span-2">
          <CardHeader className="pb-2">
            <CardTitle className="flex items-center gap-2 text-sm">
              <Pin className="size-4 text-indigo-400" />
              Pinned Historical Snapshots
            </CardTitle>
            <CardDescription className="text-xs">
              Pinned ranges are skipped during automatic cleanup and archiving.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-3">
            <div className="flex gap-2">
              <Input
                value={pinLabel}
                onChange={(e) => setPinLabel(e.target.value)}
                placeholder="Snapshot label (e.g. Budget Week)"
                className="h-8 text-xs"
              />
              <Button
                size="sm"
                variant="outline"
                disabled={busyAction === "pin" || pinLabel.trim().length < 2}
                onClick={() => {
                  onCreatePin(pinLabel.trim(), pinScope);
                  setPinLabel("");
                }}
              >
                <Plus className="size-3.5" />
                Pin
              </Button>
            </div>
            <Input
              value={pinScope}
              onChange={(e) => setPinScope(e.target.value)}
              placeholder="Scope (e.g. NIFTY · Weekly Expiry)"
              className="h-8 text-xs"
            />
            <div className="space-y-2">
              {pins.length === 0 ? (
                <p className="py-3 text-center text-xs text-muted-foreground">
                  No snapshots pinned yet.
                </p>
              ) : (
                pins.map((pin) => (
                  <div
                    key={pin.pin_id}
                    className="flex items-center justify-between gap-2 rounded-lg border border-border bg-background/50 px-3 py-2 text-xs"
                  >
                    <div className="min-w-0">
                      <div className="truncate font-medium text-foreground">{pin.label}</div>
                      <div className="truncate text-[11px] text-muted-foreground">
                        {pin.scope} · {formatStorageBytes(pin.protected_bytes)}
                      </div>
                    </div>
                    <Button
                      size="icon"
                      variant="ghost"
                      aria-label={`Remove pin ${pin.label}`}
                      onClick={() => onDeletePin(pin.pin_id)}
                    >
                      <Trash2 className="size-3.5 text-muted-foreground" />
                    </Button>
                  </div>
                ))
              )}
            </div>
          </CardContent>
        </Card>

        <Card className="lg:col-span-3">
          <CardHeader className="pb-2">
            <CardTitle className="text-sm">Per-Symbol Annual Storage Budget</CardTitle>
            <CardDescription className="text-xs">
              Projected yearly footprint by market group and automatic aging policy.
            </CardDescription>
          </CardHeader>
          <CardContent className="overflow-x-auto">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead className="text-xs">Group</TableHead>
                  <TableHead className="text-xs">Broker</TableHead>
                  <TableHead className="text-right text-xs">Price History</TableHead>
                  <TableHead className="text-right text-xs">Yearly Total</TableHead>
                  <TableHead className="text-xs">Aging Policy</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {(tiering?.per_symbol_groups ?? []).map((row) => (
                  <TableRow key={row.symbol_group}>
                    <TableCell className="font-medium text-xs">{row.symbol_group}</TableCell>
                    <TableCell className="text-xs text-muted-foreground">{row.broker_label}</TableCell>
                    <TableCell className="text-right font-mono text-xs tabular-nums">
                      {formatStorageBytes(row.price_history_bytes)}
                    </TableCell>
                    <TableCell className="text-right font-mono text-xs font-semibold tabular-nums">
                      {formatStorageBytes(row.annual_total_bytes)}
                    </TableCell>
                    <TableCell className="text-xs text-muted-foreground">{row.aging_policy}</TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </CardContent>
        </Card>
      </div>
    </div>
  );
}
