import { useCallback, useEffect, useState } from "react";
import { CalendarClock, HardDrive, Play, RefreshCw, ShieldAlert } from "lucide-react";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Progress } from "@/components/ui/progress";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import {
  api,
  formatBpsPct,
  formatStorageBytes,
  type CircularImpactReportDto,
  type HostStorageStatusDto,
  type JobDlqItemDto,
} from "@/lib/api";

export interface PreMarketTaskNode {
  id: string;
  label: string;
  lane: 1 | 2 | 3;
  policy: "HARD_BLOCK" | "DEGRADED_CONTINUE";
  progressPct: number;
  status: "COMPLETED" | "RUNNING" | "PENDING";
}

export const PRE_MARKET_READINESS_NODES: PreMarketTaskNode[] = [
  {
    id: "rules_sync",
    label: "Exchange Calendar & Rule Sync (07:30 IST)",
    lane: 1,
    policy: "HARD_BLOCK",
    progressPct: 100,
    status: "COMPLETED",
  },
  {
    id: "data_readiness",
    label: "Data Coverage & Readiness Check (08:40 IST)",
    lane: 2,
    policy: "HARD_BLOCK",
    progressPct: 100,
    status: "COMPLETED",
  },
  {
    id: "risk_derive",
    label: "Pre-Market Margin & Cash Check (08:45 IST)",
    lane: 1,
    policy: "HARD_BLOCK",
    progressPct: 100,
    status: "COMPLETED",
  },
  {
    id: "cold_compaction",
    label: "Nightly Storage Compaction & Backup",
    lane: 3,
    policy: "DEGRADED_CONTINUE",
    progressPct: 85,
    status: "RUNNING",
  },
];

export interface JobsPipelineProps {
  initialCirculars?: CircularImpactReportDto[];
  initialDlq?: JobDlqItemDto[];
  initialStorage?: HostStorageStatusDto;
  onError?: (msg: string) => void;
  onNotify?: (msg: string) => void;
}

export function classifyDiskTone(freePctBps: number): "healthy" | "amber" | "crimson" {
  if (freePctBps < 1_500) return "crimson";
  if (freePctBps < 2_000) return "amber";
  return "healthy";
}

export function JobsPipeline({
  initialCirculars,
  initialDlq,
  initialStorage,
  onError,
  onNotify,
}: JobsPipelineProps) {
  const [circulars, setCirculars] = useState<CircularImpactReportDto[]>(initialCirculars ?? []);
  const [dlq, setDlq] = useState<JobDlqItemDto[]>(initialDlq ?? []);
  const [storage, setStorage] = useState<HostStorageStatusDto | null>(initialStorage ?? null);
  const [loading, setLoading] = useState(false);
  const [localError, setLocalError] = useState<string | null>(null);
  const [replayingId, setReplayingId] = useState<string | null>(null);

  const loadData = useCallback(async () => {
    setLoading(true);
    setLocalError(null);
    try {
      const [cRes, dRes, sRes] = await Promise.all([
        api.rulesUpcoming(30),
        api.listJobsDlq(),
        api.hostStorage(),
      ]);
      setCirculars(cRes);
      setDlq(dRes);
      setStorage(sRes);
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Could not load daily tasks and storage";
      setLocalError(msg);
      onError?.(msg);
    } finally {
      setLoading(false);
    }
  }, [onError]);

  useEffect(() => {
    if (initialCirculars === undefined) {
      void loadData();
    }
  }, [initialCirculars, loadData]);

  const handleReplay = async (dlqId: string) => {
    setReplayingId(dlqId);
    setLocalError(null);
    try {
      const ack = await api.replayJobDlq(dlqId);
      onNotify?.(`Task replay queued (run ${ack.new_run_id}).`);
      await loadData();
    } catch (err) {
      const msg = err instanceof Error ? err.message : "Failed to replay dead-letter task";
      setLocalError(msg);
      onError?.(msg);
    } finally {
      setReplayingId(null);
    }
  };

  const diskTone = storage ? classifyDiskTone(storage.nvme_free_pct_bps) : "healthy";
  const freePctInteger = storage ? Math.floor(storage.nvme_free_pct_bps / 100) : 0;

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-lg font-semibold tracking-tight">Daily Tasks &amp; Storage</h2>
          <p className="text-sm text-muted-foreground">
            Upcoming exchange circular radar (next 30 days), pre-market readiness pipeline,
            failed-task replay queue, and local NVMe headroom.
          </p>
        </div>
        <Button variant="outline" size="sm" onClick={() => void loadData()} disabled={loading}>
          <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
          Refresh
        </Button>
      </div>

      {localError && (
        <Alert variant="destructive">
          <AlertTitle>Task Pipeline Notice</AlertTitle>
          <AlertDescription>{localError}</AlertDescription>
        </Alert>
      )}

      {storage && (
        <Card
          data-disk-tone={diskTone}
          className={
            diskTone === "crimson"
              ? "border-[var(--color-loss-border)]"
              : diskTone === "amber"
                ? "border-[var(--color-warn-border)]"
                : ""
          }
        >
          <CardHeader className="pb-2">
            <div className="flex items-center justify-between">
              <CardTitle className="flex items-center gap-2 text-base">
                <HardDrive className="h-4 w-4" />
                Local NVMe Disk Headroom — {storage.host_profile}
              </CardTitle>
              <Badge
                variant={
                  diskTone === "crimson"
                    ? "destructive"
                    : diskTone === "amber"
                      ? "warning"
                      : "success"
                }
              >
                {formatBpsPct(storage.nvme_free_pct_bps)} Free
              </Badge>
            </div>
            <CardDescription>
              {formatStorageBytes(storage.nvme_free_bytes)} available of{" "}
              {formatStorageBytes(storage.nvme_total_bytes)} · Amber warning below 20% · Background
              tasks pause below 15%.
            </CardDescription>
          </CardHeader>
          <CardContent>
            <Progress value={freePctInteger} aria-label="NVMe free percentage" />
          </CardContent>
        </Card>
      )}

      <div className="grid gap-6 lg:grid-cols-2">
        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2 text-base">
              <CalendarClock className="h-4 w-4" />
              Upcoming Regulatory Circular Radar (T-7d / T-3d / T-1d)
            </CardTitle>
            <CardDescription>
              Exchange lot-size, expiry, tax, and holiday notices taking effect within 30 days.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-3">
            {circulars.map((c, idx) => (
              <div
                key={`${c.source_ref}-${idx}`}
                data-requires-regate={c.requires_c18_regate ? "true" : "false"}
                className={`rounded-md border p-3 text-sm ${
                  c.requires_c18_regate
                    ? "border-[var(--color-warn-border)] bg-[var(--color-warn-tint)]"
                    : ""
                }`}
              >
                <div className="flex items-center justify-between gap-2">
                  <span className="font-medium">
                    {c.exchange} · {c.underlying} ({c.segment})
                  </span>
                  <div className="flex items-center gap-1.5">
                    <Badge variant="secondary">{c.milestone}</Badge>
                    {c.requires_c18_regate && (
                      <Badge variant="warning">Requires Strategy Re-Check</Badge>
                    )}
                  </div>
                </div>
                <p className="mt-1 text-xs text-muted-foreground tabular-nums">
                  Lot size {c.old_lot_size ?? "—"} → {c.new_lot_size} (change{" "}
                  {formatBpsPct(c.lot_delta_bps)})
                </p>
                <p className="mt-1 font-mono text-[11px] text-muted-foreground">{c.source_ref}</p>
              </div>
            ))}
            {circulars.length === 0 && (
              <p className="text-sm text-muted-foreground">
                No breaking exchange circulars scheduled in the next 30 days.
              </p>
            )}
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle className="text-base">Pre-Market Readiness Task Graph</CardTitle>
            <CardDescription>
              Ordered morning readiness tasks showing priority lane and failure policy.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-3">
            {PRE_MARKET_READINESS_NODES.map((node) => (
              <div key={node.id} className="space-y-1.5 rounded-md border p-3">
                <div className="flex flex-wrap items-center justify-between gap-2 text-sm">
                  <span className="font-medium">{node.label}</span>
                  <div className="flex items-center gap-1.5">
                    <Badge variant="secondary">Lane {node.lane}</Badge>
                    <Badge variant={node.policy === "HARD_BLOCK" ? "destructive" : "warning"}>
                      {node.policy === "HARD_BLOCK" ? "Hard Block" : "Continue Degraded"}
                    </Badge>
                  </div>
                </div>
                <div className="flex items-center gap-2">
                  <Progress value={node.progressPct} aria-label={`${node.label} progress`} />
                  <span className="tabular-nums text-xs text-muted-foreground">
                    {node.progressPct}%
                  </span>
                </div>
              </div>
            ))}
          </CardContent>
        </Card>
      </div>

      <Card>
        <CardHeader>
          <CardTitle className="flex items-center gap-2 text-base">
            <ShieldAlert className="h-4 w-4" />
            Failed Task Replay Queue
          </CardTitle>
          <CardDescription>
            Inspect background tasks that exhausted automatic retries and replay them safely.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Task</TableHead>
                <TableHead>Lane</TableHead>
                <TableHead>Failure Policy</TableHead>
                <TableHead>Progress</TableHead>
                <TableHead>Reason</TableHead>
                <TableHead className="text-right">Action</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {dlq.map((item) => (
                <TableRow key={item.dlq_id}>
                  <TableCell className="font-medium">{item.job_name}</TableCell>
                  <TableCell>
                    <Badge variant="secondary">Lane {item.lane}</Badge>
                  </TableCell>
                  <TableCell className="text-xs">
                    {item.edge_policy === "HARD_BLOCK" ? "Hard Block" : "Continue Degraded"}
                  </TableCell>
                  <TableCell className="tabular-nums text-xs">{item.progress_pct}%</TableCell>
                  <TableCell className="text-xs text-muted-foreground">
                    {item.error_summary}
                  </TableCell>
                  <TableCell className="text-right">
                    <Button
                      size="sm"
                      variant="outline"
                      disabled={item.replayed || replayingId === item.dlq_id}
                      onClick={() => void handleReplay(item.dlq_id)}
                    >
                      <Play className="h-3.5 w-3.5" />
                      {item.replayed ? "Replayed" : "Replay Task"}
                    </Button>
                  </TableCell>
                </TableRow>
              ))}
              {dlq.length === 0 && (
                <TableRow>
                  <TableCell colSpan={6} className="text-center text-sm text-muted-foreground">
                    No failed tasks waiting in the replay queue.
                  </TableCell>
                </TableRow>
              )}
            </TableBody>
          </Table>
        </CardContent>
      </Card>
    </div>
  );
}
