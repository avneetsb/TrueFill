import { Cpu, FileText, Gauge, Radio, RefreshCw } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import type {
  ComputeSelfTestRunDto,
  DailyTaskItemDto,
  JobLogsTailDto,
  WsLanesStatusDto,
} from "@/lib/api";

export interface LiveLogSpeedLanesTabProps {
  tasks: DailyTaskItemDto[];
  selectedLogJobId: string;
  logs: JobLogsTailDto | null;
  levelFilter: string;
  loadingLogs?: boolean;
  speedTest: ComputeSelfTestRunDto | null;
  runningSpeedTest?: boolean;
  wsLanes: WsLanesStatusDto | null;
  onSelectLogJob: (jobId: string) => void;
  onLevelFilterChange: (level: string) => void;
  onRefreshLogs: () => void;
  onRunSpeedTest: () => void;
  onRebalanceFyers?: (tier: "STANDARD" | "PRIME") => void;
}

/** Scrubbed live task log tail, Hardware Speed Self-Test & 4-Lane WS Monitor (`06.7`, `06.4`). */
export function LiveLogSpeedLanesTab({
  tasks,
  selectedLogJobId,
  logs,
  levelFilter,
  loadingLogs = false,
  speedTest,
  runningSpeedTest = false,
  wsLanes,
  onSelectLogJob,
  onLevelFilterChange,
  onRefreshLogs,
  onRunSpeedTest,
  onRebalanceFyers,
}: LiveLogSpeedLanesTabProps) {
  const levels = ["ALL", "INFO", "WARN", "ERROR"];

  return (
    <div className="space-y-4">
      {/* Hardware Speed Self-Test Panel */}
      <Card>
        <CardHeader className="flex flex-row flex-wrap items-start justify-between gap-2 pb-3">
          <div>
            <CardTitle className="flex items-center gap-2 text-sm">
              <Cpu className="size-4 text-emerald-400" />
              Hardware Speed &amp; Math Parity Self-Test
            </CardTitle>
            <CardDescription className="text-xs">
              Runs bounded local math, pricing, storage write, and memory checks with zero impact on live orders.
            </CardDescription>
          </div>
          <Button size="sm" disabled={runningSpeedTest} onClick={onRunSpeedTest}>
            <Gauge className={`size-3.5 ${runningSpeedTest ? "animate-spin" : ""}`} />
            {runningSpeedTest ? "Running Test..." : "Run Speed Self-Test"}
          </Button>
        </CardHeader>
        <CardContent>
          {speedTest ? (
            <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
              <div className="rounded-lg border border-border bg-background/50 p-3 text-xs">
                <div className="text-muted-foreground">Math parity check</div>
                <div className="mt-1 flex items-center gap-2 font-semibold">
                  <Badge variant={speedTest.passed ? "secondary" : "destructive"}>
                    {speedTest.passed ? "PASSED" : "CHECK"}
                  </Badge>
                  <span className="font-mono text-[11px] text-muted-foreground">
                    {speedTest.backend_active}
                  </span>
                </div>
              </div>
              <div className="rounded-lg border border-border bg-background/50 p-3 text-xs">
                <div className="text-muted-foreground">Option pricing speed</div>
                <div className="mt-1 font-mono text-base font-semibold tabular-nums">
                  {speedTest.black76_opts_per_sec.toLocaleString()} /s
                </div>
              </div>
              <div className="rounded-lg border border-border bg-background/50 p-3 text-xs">
                <div className="text-muted-foreground">SSD write speed</div>
                <div className="mt-1 font-mono text-base font-semibold tabular-nums">
                  {speedTest.ssd_write_mb_per_sec} MB/s
                </div>
              </div>
              <div className="rounded-lg border border-border bg-background/50 p-3 text-xs">
                <div className="text-muted-foreground">Kernel tick p99</div>
                <div className="mt-1 font-mono text-base font-semibold tabular-nums">
                  {speedTest.kernel_tick_p99_us} µs
                </div>
              </div>
              <div className="rounded-lg border border-border bg-background/50 p-3 text-xs">
                <div className="text-muted-foreground">Data scan latency</div>
                <div className="mt-1 font-mono text-sm font-semibold tabular-nums">
                  {speedTest.parquet_scan_ms} ms
                </div>
              </div>
              <div className="rounded-lg border border-border bg-background/50 p-3 text-xs">
                <div className="text-muted-foreground">Free memory</div>
                <div className="mt-1 font-mono text-sm font-semibold tabular-nums">
                  {speedTest.memory_free_gb} / {speedTest.total_memory_gb} GB
                </div>
              </div>
              <div className="rounded-lg border border-border bg-background/50 p-3 text-xs">
                <div className="text-muted-foreground">Compression pack speed</div>
                <div className="mt-1 font-mono text-sm font-semibold tabular-nums">
                  {speedTest.pack_speed_ticks_per_sec.toLocaleString()} /s
                </div>
              </div>
              <div className="rounded-lg border border-border bg-background/50 p-3 text-xs">
                <div className="text-muted-foreground">Backup drive</div>
                <div className="mt-1 font-medium text-foreground">
                  {speedTest.backup_drive_status} ({speedTest.backup_last_verified_days_ago}d ago)
                </div>
              </div>
            </div>
          ) : (
            <div className="rounded-lg border border-dashed border-border py-6 text-center text-xs text-muted-foreground">
              Click <strong>Run Speed Self-Test</strong> to measure pricing speed, disk write speed, and math parity.
            </div>
          )}
        </CardContent>
      </Card>

      {/* Scrubbed Live Task Log Tail */}
      <Card>
        <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-2 pb-2">
          <div>
            <CardTitle className="flex items-center gap-2 text-sm">
              <FileText className="size-4 text-indigo-400" />
              Live Scrubbed Task Logs
            </CardTitle>
            <CardDescription className="text-xs">
              API keys, tokens, and passwords are automatically redacted before display.
            </CardDescription>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <select
              aria-label="Select task log stream"
              value={selectedLogJobId}
              onChange={(e) => onSelectLogJob(e.target.value)}
              className="h-7 rounded-md border border-border bg-background px-2 text-xs text-foreground"
            >
              {tasks.map((t) => (
                <option key={t.task_id} value={t.task_id}>
                  #{t.task_number} {t.name}
                </option>
              ))}
            </select>
            <Button size="icon" variant="outline" onClick={onRefreshLogs} aria-label="Refresh task logs">
              <RefreshCw className={`size-3.5 ${loadingLogs ? "animate-spin" : ""}`} />
            </Button>
          </div>
        </CardHeader>
        <CardContent className="space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-1">
              {levels.map((lvl) => (
                <Button
                  key={lvl}
                  size="sm"
                  variant={levelFilter === lvl ? "default" : "ghost"}
                  onClick={() => onLevelFilterChange(lvl)}
                >
                  {lvl}
                </Button>
              ))}
            </div>
            <span className="text-[11px] text-muted-foreground">
              {logs?.egress_note ?? "Outbound network allowlist enforced"}
            </span>
          </div>
          <div className="max-h-72 overflow-y-auto rounded-lg border border-border bg-[#070a10] p-3 font-mono text-xs leading-relaxed">
            {(logs?.lines ?? []).length === 0 ? (
              <div className="py-8 text-center text-muted-foreground">
                No log entries loaded for this task.
              </div>
            ) : (
              <ul className="space-y-1.5">
                {(logs?.lines ?? []).map((line, idx) => (
                  <li key={`${line.ts_ist}-${idx}`} className="flex gap-2.5">
                    <span className="shrink-0 text-slate-500 tabular-nums">{line.ts_ist}</span>
                    <span
                      className={
                        line.level === "ERROR"
                          ? "shrink-0 font-semibold text-red-400"
                          : line.level === "WARN"
                            ? "shrink-0 font-semibold text-amber-400"
                            : "shrink-0 font-semibold text-emerald-400"
                      }
                    >
                      {line.level}
                    </span>
                    <span className="min-w-0 break-words text-slate-200">{line.message}</span>
                  </li>
                ))}
              </ul>
            )}
          </div>
        </CardContent>
      </Card>

      {/* 4-Lane Broker Stream Monitor */}
      <Card>
        <CardHeader className="flex flex-row items-center justify-between gap-2 pb-2">
          <div>
            <CardTitle className="flex items-center gap-2 text-sm">
              <Radio className="size-4 text-emerald-400" />
              4-Lane Market Data Stream Monitor
            </CardTitle>
            <CardDescription className="text-xs">
              Automatic stream rebalancing across broker WebSocket shards.
            </CardDescription>
          </div>
          {onRebalanceFyers ? (
            <div className="flex items-center gap-1.5">
              <Button size="sm" variant="outline" onClick={() => onRebalanceFyers("STANDARD")}>
                Standard Plan
              </Button>
              <Button size="sm" variant="outline" onClick={() => onRebalanceFyers("PRIME")}>
                Prime Plan
              </Button>
            </div>
          ) : null}
        </CardHeader>
        <CardContent className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
          {(wsLanes?.shards ?? []).slice(0, 4).map((shard, idx) => (
            <div
              key={`${shard.broker_name ?? idx}-${idx}`}
              className="rounded-lg border border-border bg-background/50 p-3 text-xs"
            >
              <div className="flex items-center justify-between gap-2">
                <span className="font-medium text-foreground">
                  {shard.broker_name ?? `Lane ${idx + 1}`}
                </span>
                <Badge variant="outline" className="text-[10px]">
                  {shard.plan_tier || "ACTIVE"}
                </Badge>
              </div>
              <div className="mt-2 font-mono text-base font-semibold tabular-nums">
                {shard.assigned_symbols}
              </div>
              <div className="text-[11px] text-muted-foreground">
                of {shard.max_symbols_per_socket} symbols
              </div>
            </div>
          ))}
        </CardContent>
      </Card>
    </div>
  );
}
