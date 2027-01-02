import { Activity, ShieldAlert } from "lucide-react";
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
import type { FeedQualityDto, WsLaneHealthRowDto } from "@/lib/api";

export interface WsLanesAndFeedQualityTabProps {
  feedQuality: FeedQualityDto[];
  wsLaneHealth: WsLaneHealthRowDto[];
  rebalancing: boolean;
  onRebalanceFyers: (tier: "STANDARD" | "PRIME") => void;
}

export function WsLanesAndFeedQualityTab({
  feedQuality,
  wsLaneHealth,
  rebalancing,
  onRebalanceFyers,
}: WsLanesAndFeedQualityTabProps) {
  const medianRtt =
    feedQuality.length > 0
      ? Math.round(
          feedQuality.reduce((acc, f) => acc + (f.rtt_ms ?? Math.round(f.decode_p50_us)), 0) /
            feedQuality.length,
        )
      : 0;
  const maxSkew = feedQuality.reduce((m, f) => Math.max(m, f.max_clock_skew_ms ?? 0), 0);
  const maxCrossDiff = feedQuality.reduce((m, f) => Math.max(m, f.cross_broker_diff_bps ?? 0), 0);
  const satTotal = feedQuality.reduce((acc, f) => acc + f.float16_sat_count, 0);
  const nanTotal = feedQuality.reduce((acc, f) => acc + (f.nan_inf_count ?? 0), 0);
  const staleTotal = feedQuality.reduce((acc, f) => acc + (f.stale_episodes_gt3s ?? 0), 0);
  const activeTier = wsLaneHealth[0]?.fyers_plan_tier ?? "STANDARD";

  return (
    <div className="space-y-4" data-testid="ws-lanes-feed-quality-tab">
      {/* 6-Tile Feed Health Scorecard */}
      <div className="grid gap-3 grid-cols-2 lg:grid-cols-6">
        {[
          { label: "Median RTT", value: `${medianRtt} ms`, ok: medianRtt < 50 },
          { label: "Max Clock Skew", value: `${maxSkew} ms`, ok: maxSkew < 100 },
          { label: "Cross-Broker Diff", value: `${maxCrossDiff} bps`, ok: maxCrossDiff < 15 },
          { label: "Clipped Greeks", value: String(satTotal), ok: satTotal === 0 },
          { label: "Invalid Numbers", value: String(nanTotal), ok: nanTotal === 0 },
          { label: "Stale > 3s", value: String(staleTotal), ok: staleTotal <= 1 },
        ].map((tile) => (
          <Card key={tile.label}>
            <CardHeader className="p-3 pb-1">
              <CardDescription className="text-[11px]">{tile.label}</CardDescription>
              <CardTitle className="font-mono text-lg">{tile.value}</CardTitle>
            </CardHeader>
            <CardContent className="p-3 pt-0">
              <Badge variant={tile.ok ? "success" : "warning"} className="text-[10px]">
                {tile.ok ? "Healthy" : "Check"}
              </Badge>
            </CardContent>
          </Card>
        ))}
      </div>

      {/* 4 Segregated WebSocket Lanes */}
      <Card>
        <CardHeader className="pb-2">
          <div className="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
            <div>
              <CardTitle className="text-base">Segregated 4-Lane Live Quote Streams</CardTitle>
              <CardDescription className="text-xs">
                Execution quotes are isolated on their own fast lane so background history downloads
                never add latency.
              </CardDescription>
            </div>
            <div className="flex items-center gap-2">
              <Badge variant="outline">Fyers plan: {activeTier}</Badge>
              <Button
                size="sm"
                variant="outline"
                disabled={rebalancing}
                onClick={() => onRebalanceFyers(activeTier === "PRIME" ? "STANDARD" : "PRIME")}
              >
                <Activity className="mr-1.5 h-3.5 w-3.5" />
                Switch to {activeTier === "PRIME" ? "Standard" : "Prime"}
              </Button>
            </div>
          </div>
        </CardHeader>
        <CardContent className="grid gap-3 md:grid-cols-2 xl:grid-cols-4">
          {wsLaneHealth.map((lane) => (
            <div key={`${lane.broker_name}-${lane.lane}`} className="rounded-lg border p-3 text-xs space-y-2">
              <div className="flex items-center justify-between">
                <span className="font-mono font-semibold">{lane.lane}</span>
                <Badge variant={lane.drop_count === 0 ? "success" : "destructive"}>
                  {lane.drop_count === 0 ? "0 drops" : `${lane.drop_count} drops`}
                </Badge>
              </div>
              <p className="text-muted-foreground">
                Broker: <span className="font-medium text-foreground">{lane.broker_name}</span>
              </p>
              <div className="grid grid-cols-2 gap-1 font-mono text-[11px]">
                <span className="text-muted-foreground">p99: {lane.p99_ms ?? lane.max_failover_ms} ms</span>
                <span className="text-muted-foreground">Rate: {lane.ticks_per_sec ?? 0}/s</span>
                <span className="text-muted-foreground">Symbols: {lane.assigned_symbols ?? 0}</span>
                <span className="text-muted-foreground">Daily: {lane.daily_mb ?? 0} MB</span>
              </div>
              {lane.rate_cap_summary && (
                <p className="text-[11px] text-muted-foreground">{lane.rate_cap_summary}</p>
              )}
            </div>
          ))}
        </CardContent>
      </Card>

      {/* Per-Broker Feed Quality Table */}
      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="text-base">Per-Broker Feed Quality &amp; Latency</CardTitle>
        </CardHeader>
        <CardContent className="overflow-x-auto">
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Broker</TableHead>
                <TableHead>Segment</TableHead>
                <TableHead>Decode p50 / p99</TableHead>
                <TableHead>RTT / Skew</TableHead>
                <TableHead>Reconnects</TableHead>
                <TableHead>Outlier Clamps</TableHead>
                <TableHead>Numeric Health</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {feedQuality.map((f) => (
                <TableRow key={`${f.broker_name}-${f.segment}`}>
                  <TableCell className="font-medium">{f.broker_name}</TableCell>
                  <TableCell className="text-xs">{f.segment}</TableCell>
                  <TableCell className="font-mono text-xs">
                    {f.decode_p50_us} µs / {f.decode_p99_us} µs
                  </TableCell>
                  <TableCell className="font-mono text-xs">
                    {f.rtt_ms ?? 0} ms / {f.max_clock_skew_ms ?? 0} ms
                  </TableCell>
                  <TableCell className="font-mono text-xs">{f.reconnect_count}</TableCell>
                  <TableCell className="font-mono text-xs">{f.outlier_clamp_count}</TableCell>
                  <TableCell>
                    <Badge variant={f.float16_sat_count === 0 && (f.nan_inf_count ?? 0) === 0 ? "success" : "destructive"}>
                      {f.float16_sat_count === 0 && (f.nan_inf_count ?? 0) === 0 ? "Clean" : "Alert"}
                    </Badge>
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </CardContent>
      </Card>

      <Card className="border-amber-500/30 bg-amber-500/5">
        <CardContent className="flex items-start gap-2.5 p-3 text-xs">
          <ShieldAlert className="mt-0.5 h-4 w-4 shrink-0 text-amber-500" />
          <p>
            <span className="font-semibold">Stale-Price Protection Active:</span> Any symbol whose
            live quote pauses longer than 3 seconds is automatically excluded from opening new
            entries until fresh two-sided quotes resume.
          </p>
        </CardContent>
      </Card>
    </div>
  );
}
