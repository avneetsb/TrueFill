import { useState } from "react";
import {
  ChevronDown,
  ChevronRight,
  Clock,
  FileText,
  Pause,
  Play,
  Radio,
  RotateCw,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { ProgressRingSvg } from "./DailyTasksModals";
import type {
  DailyTaskItemDto,
  GanttBandDto,
  WsLanesStatusDto,
} from "@/lib/api";

const GANTT_START_MIN = 8 * 60 + 30;
const GANTT_END_MIN = 23 * 60 + 45;
const GANTT_SPAN = GANTT_END_MIN - GANTT_START_MIN;

function statusTone(status: string): "emerald" | "indigo" | "amber" | "crimson" | "muted" {
  const s = status.toUpperCase();
  if (s === "COMPLETED" || s === "DONE" || s === "OK") return "emerald";
  if (s === "RUNNING" || s === "ACTIVE") return "indigo";
  if (s === "PAUSED" || s === "WAITING") return "amber";
  if (s === "FAILED" || s === "ERROR" || s === "STUCK") return "crimson";
  return "muted";
}

function bandColor(status: string): string {
  const tone = statusTone(status);
  if (tone === "emerald") return "#10b981";
  if (tone === "indigo") return "#6366f1";
  if (tone === "amber") return "#f59e0b";
  if (tone === "crimson") return "#ef4444";
  return "#64748b";
}

export interface DailyChecklistAndGanttProps {
  bands: GanttBandDto[];
  tasks: DailyTaskItemDto[];
  wsLanes: WsLanesStatusDto | null;
  busyTaskId: string | null;
  onPauseTask: (taskId: string) => void;
  onResumeTask: (taskId: string) => void;
  onTriggerTask: (taskId: string) => void;
  onOpenLogs: (taskId: string) => void;
  onRebalanceFyers?: (tier: "STANDARD" | "PRIME") => void;
}

/** 5-band SVG Gantt timeline + 16-task expandable checklist + 4-lane feed strip (`06.1`, `06.4`). */
export function DailyChecklistAndGantt({
  bands,
  tasks,
  wsLanes,
  busyTaskId,
  onPauseTask,
  onResumeTask,
  onTriggerTask,
  onOpenLogs,
  onRebalanceFyers,
}: DailyChecklistAndGanttProps) {
  const [expandedId, setExpandedId] = useState<string | null>(null);
  const ticks = [
    { label: "08:30", min: 8 * 60 + 30 },
    { label: "12:00", min: 12 * 60 },
    { label: "15:30", min: 15 * 60 + 30 },
    { label: "19:30", min: 19 * 60 + 30 },
    { label: "23:45", min: 23 * 60 + 45 },
  ];

  return (
    <div className="space-y-4">
      {/* 5-Band SVG Gantt Timeline (08:30 -> 23:45 IST) */}
      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="flex items-center gap-2 text-sm">
            <Clock className="size-4 text-indigo-400" />
            Daily Schedule Timeline (08:30 → 23:45 IST)
          </CardTitle>
          <CardDescription className="text-xs">
            Live progress across pre-market setup, market hours, evening commodity session, and nightly cleanup.
          </CardDescription>
        </CardHeader>
        <CardContent>
          <svg
            viewBox="0 0 760 170"
            className="w-full"
            role="img"
            aria-label="Daily schedule Gantt timeline"
          >
            {ticks.map((t) => {
              const x = 180 + ((t.min - GANTT_START_MIN) / GANTT_SPAN) * 560;
              return (
                <g key={t.label}>
                  <line x1={x} y1={18} x2={x} y2={148} stroke="currentColor" strokeOpacity={0.1} />
                  <text
                    x={x}
                    y={162}
                    textAnchor="middle"
                    className="fill-muted-foreground text-[10px] tabular-nums"
                  >
                    {t.label}
                  </text>
                </g>
              );
            })}
            {bands.map((band, idx) => {
              const y = 26 + idx * 24;
              const startX =
                180 + (Math.max(0, band.start_minute_ist - GANTT_START_MIN) / GANTT_SPAN) * 560;
              const rawW =
                ((Math.max(band.end_minute_ist - band.start_minute_ist, 15)) / GANTT_SPAN) * 560;
              return (
                <g key={band.band_id}>
                  <text x={4} y={y + 12} className="fill-foreground text-[11px]">
                    {band.label}
                  </text>
                  <rect
                    x={startX}
                    y={y}
                    width={Math.max(18, rawW)}
                    height={16}
                    rx={4}
                    fill={bandColor(band.status)}
                    fillOpacity={0.85}
                  />
                </g>
              );
            })}
          </svg>
        </CardContent>
      </Card>

      {/* 16-Task Expandable Checklist */}
      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="text-sm">Daily Operational Checklist</CardTitle>
          <CardDescription className="text-xs">
            Expand any task for a plain-English explanation, saved checkpoint, and safe controls.
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-1.5">
          {tasks.map((task) => {
            const expanded = expandedId === task.task_id;
            const tone = statusTone(task.status);
            const isRunning = task.status.toUpperCase() === "RUNNING";
            const isPaused = task.pause_requested || task.status.toUpperCase() === "PAUSED";
            const isBusy = busyTaskId === task.task_id;
            return (
              <div
                key={task.task_id}
                className="rounded-lg border border-border bg-background/40 transition-colors hover:border-border/90"
              >
                <div className="flex flex-wrap items-center gap-3 px-3 py-2.5">
                  <button
                    type="button"
                    onClick={() => setExpandedId(expanded ? null : task.task_id)}
                    className="flex min-w-0 flex-1 items-center gap-2.5 text-left"
                    aria-expanded={expanded}
                  >
                    {expanded ? (
                      <ChevronDown className="size-4 shrink-0 text-muted-foreground" />
                    ) : (
                      <ChevronRight className="size-4 shrink-0 text-muted-foreground" />
                    )}
                    <ProgressRingSvg pct={task.progress_pct} tone={tone} size={22} />
                    <span className="w-7 shrink-0 font-mono text-[11px] text-muted-foreground tabular-nums">
                      #{task.task_number}
                    </span>
                    <div className="min-w-0 flex-1">
                      <div className="truncate text-xs font-medium text-foreground">{task.name}</div>
                      <div className="truncate text-[11px] text-muted-foreground">
                        {task.schedule_ist} · Last run {task.last_run_ist}
                      </div>
                    </div>
                  </button>

                  <div className="flex shrink-0 items-center gap-2">
                    <Badge variant="outline" className="text-[10px]">
                      Lane {task.lane}
                    </Badge>
                    <Badge
                      variant={
                        tone === "crimson"
                          ? "destructive"
                          : tone === "emerald"
                            ? "secondary"
                            : "outline"
                      }
                      className="text-[10px]"
                    >
                      {task.status}
                    </Badge>
                    <Button
                      size="icon"
                      variant="ghost"
                      aria-label={`View log for ${task.name}`}
                      onClick={() => onOpenLogs(task.task_id)}
                    >
                      <FileText className="size-3.5" />
                    </Button>
                  </div>
                </div>

                {expanded ? (
                  <div className="space-y-3 border-t border-border/70 bg-muted/20 px-4 py-3 text-xs">
                    <p className="leading-relaxed text-muted-foreground">{task.plain_explainer}</p>
                    <div className="grid gap-2 sm:grid-cols-3">
                      <div className="rounded-md border border-border bg-background/50 p-2">
                        <div className="text-[10px] text-muted-foreground">Checkpoint</div>
                        <div className="mt-0.5 font-medium text-foreground">{task.checkpoint_label}</div>
                      </div>
                      <div className="rounded-md border border-border bg-background/50 p-2">
                        <div className="text-[10px] text-muted-foreground">Risk to open trades</div>
                        <div className="mt-0.5 font-medium text-emerald-400">
                          {task.risk_to_open_trades}
                        </div>
                      </div>
                      <div className="rounded-md border border-border bg-background/50 p-2">
                        <div className="text-[10px] text-muted-foreground">Space saved</div>
                        <div className="mt-0.5 font-mono font-medium tabular-nums text-foreground">
                          {task.space_saved_label}
                        </div>
                      </div>
                    </div>
                    <div className="flex flex-wrap items-center gap-2">
                      {isRunning && !isPaused ? (
                        <Button
                          size="sm"
                          variant="outline"
                          disabled={isBusy}
                          onClick={() => onPauseTask(task.task_id)}
                        >
                          <Pause className="size-3" />
                          Pause
                        </Button>
                      ) : isPaused ? (
                        <Button
                          size="sm"
                          variant="outline"
                          disabled={isBusy}
                          onClick={() => onResumeTask(task.task_id)}
                        >
                          <Play className="size-3" />
                          Resume
                        </Button>
                      ) : null}
                      <Button
                        size="sm"
                        disabled={isBusy}
                        onClick={() => onTriggerTask(task.task_id)}
                      >
                        <RotateCw className={`size-3 ${isBusy ? "animate-spin" : ""}`} />
                        Run Now
                      </Button>
                      <Button
                        size="sm"
                        variant="ghost"
                        onClick={() => onOpenLogs(task.task_id)}
                      >
                        <FileText className="size-3" />
                        Open Live Log
                      </Button>
                    </div>
                  </div>
                ) : null}
              </div>
            );
          })}
        </CardContent>
      </Card>

      {/* 4-Card Broker Feed Lanes Strip */}
      <Card>
        <CardHeader className="flex flex-row items-center justify-between gap-2 pb-2">
          <div>
            <CardTitle className="flex items-center gap-2 text-sm">
              <Radio className="size-4 text-emerald-400" />
              Live Market Feed Lanes
            </CardTitle>
            <CardDescription className="text-xs">
              Active broker stream distribution across index options, equities, and commodities.
            </CardDescription>
          </div>
          {onRebalanceFyers ? (
            <div className="flex items-center gap-1">
              <Button size="sm" variant="outline" onClick={() => onRebalanceFyers("STANDARD")}>
                Fyers Standard
              </Button>
              <Button size="sm" variant="outline" onClick={() => onRebalanceFyers("PRIME")}>
                Fyers Prime
              </Button>
            </div>
          ) : null}
        </CardHeader>
        <CardContent>
          <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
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
                <div className="mt-2 font-mono text-sm font-semibold tabular-nums text-foreground">
                  {shard.assigned_symbols} symbols
                </div>
                <div className="mt-0.5 text-[11px] text-muted-foreground">
                  Cap {shard.max_symbols_per_socket} · Shards {shard.active_shards}
                </div>
              </div>
            ))}
          </div>
        </CardContent>
      </Card>
    </div>
  );
}
