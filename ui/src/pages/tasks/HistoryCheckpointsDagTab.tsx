import { AlertOctagon, GitBranch, Play, ShieldAlert, Square } from "lucide-react";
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
import { ProgressRingSvg } from "./DailyTasksModals";
import type {
  DagRunGraphDto,
  DailyTasksDlqItemDto,
  JobRunHistoryResponseDto,
} from "@/lib/api";

function edgePolicyLabel(policy: string): string {
  return policy === "HARD_BLOCK" ? "Hard Block" : "Continue Degraded";
}

function nodeTone(status: string): "emerald" | "indigo" | "amber" | "crimson" | "muted" {
  const s = status.toUpperCase();
  if (s === "COMPLETED" || s === "DONE" || s === "SUCCEEDED") return "emerald";
  if (s === "RUNNING" || s === "ACTIVE") return "indigo";
  if (s === "PENDING" || s === "QUEUED") return "amber";
  if (s === "FAILED" || s === "CANCELLED") return "crimson";
  return "muted";
}

export interface HistoryCheckpointsDagTabProps {
  dag: DagRunGraphDto | null;
  history: JobRunHistoryResponseDto | null;
  dlq: DailyTasksDlqItemDto[];
  replayingId: string | null;
  cancellingDag?: boolean;
  onCancelDag: (dagRunId: string) => void;
  onInspectDlq: (item: DailyTasksDlqItemDto) => void;
  onReplayDlq: (dlqId: string) => void;
}

/** 10-node Pre-Market DAG, Checkpointed Job History, Safe Cutoff Banner & DLQ Queue (`06.6`, `06.2`). */
export function HistoryCheckpointsDagTab({
  dag,
  history,
  dlq,
  replayingId,
  cancellingDag = false,
  onCancelDag,
  onInspectDlq,
  onReplayDlq,
}: HistoryCheckpointsDagTabProps) {
  const nodes = dag?.nodes ?? [];
  const edges = dag?.edges ?? [];
  const cutoff = history?.overnight_cutoff_ist ?? "08:40 IST";
  const canCancel = dag !== null && dag.state.toUpperCase() === "RUNNING";

  return (
    <div className="space-y-4">
      {/* Safe Overnight Cutoff Banner */}
      <Alert className="border-indigo-500/30 bg-indigo-500/10">
        <ShieldAlert className="size-4 text-indigo-400" />
        <AlertTitle>Safe overnight cutoff at {cutoff}</AlertTitle>
        <AlertDescription className="text-xs text-muted-foreground">
          Heavy maintenance pauses automatically before market open so trading execution is never delayed.
          {history && (history.stuck_count > 0 || history.failed_count > 0)
            ? ` Currently ${history.stuck_count} stuck · ${history.failed_count} failed.`
            : " Zero stuck runs right now."}
        </AlertDescription>
      </Alert>

      {/* Pre-Market Readiness DAG Graph */}
      <Card>
        <CardHeader className="flex flex-row flex-wrap items-start justify-between gap-2 pb-3">
          <div>
            <CardTitle className="flex items-center gap-2 text-sm">
              <GitBranch className="size-4 text-indigo-400" />
              {dag?.dag_name ?? "Pre-Market Readiness Graph"}
            </CardTitle>
            <CardDescription className="text-xs">
              Triggered {dag?.trigger_ist ?? "07:30 IST"} · State: {dag?.state ?? "SUCCEEDED"} ·{" "}
              {nodes.length} steps
            </CardDescription>
          </div>
          {canCancel && dag ? (
            <Button
              size="sm"
              variant="destructive"
              disabled={cancellingDag}
              onClick={() => onCancelDag(dag.dag_run_id)}
            >
              <Square className="size-3" />
              {cancellingDag ? "Cancelling..." : "Cancel Active DAG"}
            </Button>
          ) : null}
        </CardHeader>
        <CardContent className="space-y-3">
          <div className="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-5">
            {nodes.map((node) => {
              const relatedEdge = edges.find((e) => e.child === node.node_key);
              const policy = relatedEdge?.failure_policy ?? "DEGRADED_CONTINUE";
              return (
                <div
                  key={node.node_key}
                  className="space-y-2 rounded-lg border border-border bg-background/50 p-3 text-xs"
                >
                  <div className="flex items-start justify-between gap-2">
                    <ProgressRingSvg pct={node.progress_pct} tone={nodeTone(node.status)} size={20} />
                    <Badge variant="outline" className="text-[10px]">
                      Lane {node.lane}
                    </Badge>
                  </div>
                  <div className="font-medium leading-snug text-foreground">{node.label}</div>
                  <div className="flex flex-wrap items-center gap-1">
                    <Badge
                      variant={policy === "HARD_BLOCK" ? "destructive" : "secondary"}
                      className="text-[10px]"
                    >
                      {edgePolicyLabel(policy)}
                    </Badge>
                  </div>
                  <div className="truncate text-[10px] text-muted-foreground">
                    {node.checkpoint_label}
                  </div>
                </div>
              );
            })}
          </div>
        </CardContent>
      </Card>

      {/* Dead-Letter Queue (DLQ) Replay Queue */}
      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="flex items-center gap-2 text-sm">
            <AlertOctagon className="size-4 text-amber-400" />
            Failed Task Replay Queue
          </CardTitle>
          <CardDescription className="text-xs">
            Safely resume interrupted downloads or maintenance tasks from their last saved checkpoint.
          </CardDescription>
        </CardHeader>
        <CardContent className="overflow-x-auto">
          {dlq.length === 0 ? (
            <p className="py-4 text-center text-xs text-muted-foreground">
              No failed tasks waiting for replay.
            </p>
          ) : (
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead className="text-xs">Task</TableHead>
                  <TableHead className="text-xs">Policy</TableHead>
                  <TableHead className="text-xs">Reason</TableHead>
                  <TableHead className="text-xs">Progress</TableHead>
                  <TableHead className="text-right text-xs">Action</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {dlq.map((item) => (
                  <TableRow key={item.dlq_id}>
                    <TableCell className="text-xs font-medium">{item.job_name}</TableCell>
                    <TableCell className="text-xs">
                      <Badge
                        variant={item.edge_policy === "HARD_BLOCK" ? "destructive" : "secondary"}
                        className="text-[10px]"
                      >
                        {edgePolicyLabel(item.edge_policy)}
                      </Badge>
                    </TableCell>
                    <TableCell className="max-w-xs truncate text-xs text-muted-foreground">
                      {item.error_summary}
                    </TableCell>
                    <TableCell className="font-mono text-xs tabular-nums">
                      {item.progress_pct}%
                    </TableCell>
                    <TableCell className="text-right">
                      <div className="flex justify-end gap-1.5">
                        <Button
                          size="sm"
                          variant="outline"
                          onClick={() => onInspectDlq(item)}
                        >
                          Inspect
                        </Button>
                        <Button
                          size="sm"
                          disabled={item.replayed || replayingId === item.dlq_id}
                          onClick={() => onReplayDlq(item.dlq_id)}
                        >
                          <Play className="size-3" />
                          {item.replayed ? "Queued" : "Replay Task"}
                        </Button>
                      </div>
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          )}
        </CardContent>
      </Card>

      {/* Checkpointed Job Run History */}
      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="text-sm">Checkpointed Job Run History</CardTitle>
          <CardDescription className="text-xs">
            Recent automated runs with resumable checkpoint markers.
          </CardDescription>
        </CardHeader>
        <CardContent className="overflow-x-auto">
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead className="text-xs">Time (IST)</TableHead>
                <TableHead className="text-xs">Job</TableHead>
                <TableHead className="text-xs">Duration</TableHead>
                <TableHead className="text-xs">Checkpoint</TableHead>
                <TableHead className="text-xs">Status</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {(history?.runs ?? []).map((run) => (
                <TableRow key={run.run_id}>
                  <TableCell className="font-mono text-xs tabular-nums text-muted-foreground">
                    {run.run_time_ist}
                  </TableCell>
                  <TableCell className="text-xs font-medium">{run.job_name}</TableCell>
                  <TableCell className="font-mono text-xs tabular-nums">
                    {run.duration_label}
                  </TableCell>
                  <TableCell className="text-xs text-muted-foreground">
                    {run.checkpoint_label}
                  </TableCell>
                  <TableCell className="text-xs">
                    <Badge
                      variant={run.status.toUpperCase() === "FAILED" ? "destructive" : "secondary"}
                      className="text-[10px]"
                    >
                      {run.status}
                    </Badge>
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
