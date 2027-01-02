import { Activity, ShieldCheck, Sparkles } from "lucide-react";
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
import type { ChaosScorecardsListDto, ComputeParityRunDto } from "@/lib/api";

export interface ChaosAndParityPanelProps {
  scorecards: ChaosScorecardsListDto | null;
  lastParity: ComputeParityRunDto | null;
  busy?: boolean;
  onRunSelfTest: () => Promise<void>;
}

export function ChaosAndParityPanel({
  scorecards,
  lastParity,
  busy = false,
  onRunSelfTest,
}: ChaosAndParityPanelProps) {
  return (
    <div className="space-y-4">
      <Card>
        <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-2">
          <div>
            <CardTitle className="flex items-center gap-2 text-base">
              <Sparkles className="h-4 w-4 text-primary" />
              Speed &amp; Accuracy Self-Test (5 Math Checks)
            </CardTitle>
            <CardDescription>
              Verifies pricing, indicators, simulations, matrix math, and model scoring stay identical on this machine.
            </CardDescription>
          </div>
          <Button type="button" size="sm" disabled={busy} onClick={() => void onRunSelfTest()}>
            <Activity className="h-4 w-4" />
            Run Self-Test
          </Button>
        </CardHeader>
        <CardContent>
          {lastParity ? (
            <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4 text-xs">
              <div className="rounded-lg border p-3">
                <div className="text-muted-foreground">Overall Result</div>
                <div className="mt-1 flex items-center gap-2">
                  <Badge variant={lastParity.passed ? "default" : "destructive"}>
                    {lastParity.passed ? "All 5 Passed" : "Review Needed"}
                  </Badge>
                  <span className="font-mono">{lastParity.backend_active}</span>
                </div>
              </div>
              <div className="rounded-lg border p-3">
                <div className="text-muted-foreground">Options Pricing Speed</div>
                <div className="mt-1 font-mono text-sm font-semibold">
                  {lastParity.black76_opts_per_sec.toLocaleString()} / sec
                </div>
              </div>
              <div className="rounded-lg border p-3">
                <div className="text-muted-foreground">Disk Write Throughput</div>
                <div className="mt-1 font-mono text-sm font-semibold">
                  {lastParity.ssd_write_mb_per_sec} MB/s
                </div>
              </div>
              <div className="rounded-lg border p-3">
                <div className="text-muted-foreground">Decision Tick P99</div>
                <div className="mt-1 font-mono text-sm font-semibold">
                  {lastParity.kernel_tick_p99_us} µs
                </div>
              </div>
            </div>
          ) : (
            <p className="text-xs text-muted-foreground">
              Click Run Self-Test to verify math accuracy and benchmark this machine.
            </p>
          )}
        </CardContent>
      </Card>

      <Card>
        <CardHeader className="flex flex-row flex-wrap items-center justify-between gap-2">
          <div>
            <CardTitle className="flex items-center gap-2 text-base">
              <ShieldCheck className="h-4 w-4 text-emerald-500" />
              20-Drill Resilience Scorecard (Read-Only)
            </CardTitle>
            <CardDescription>
              Proves emergency stops, broker disconnects, disk-full guards, and backup tamper alerts work as expected. Fault injection cannot be triggered from this screen.
            </CardDescription>
          </div>
          {scorecards && (
            <Badge variant={scorecards.passed_drills === scorecards.total_drills ? "default" : "outline"}>
              {scorecards?.passed_drills ?? 0} / {scorecards?.total_drills ?? 0} Passed
            </Badge>
          )}
        </CardHeader>
        <CardContent>
          {scorecards?.rows && scorecards.rows.length > 0 ? (
            <div className="overflow-auto">
              <Table>
                <TableHeader>
                  <TableRow>
                    <TableHead>Drill</TableHead>
                    <TableHead>Safety Check</TableHead>
                    <TableHead>Category</TableHead>
                    <TableHead>Status</TableHead>
                    <TableHead>Recovery</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {scorecards.rows.map((r) => (
                    <TableRow key={r.drill_id}>
                      <TableCell className="font-mono text-xs">{r.drill_id}</TableCell>
                      <TableCell className="font-medium text-xs">{r.title}</TableCell>
                      <TableCell className="text-xs text-muted-foreground">{r.category}</TableCell>
                      <TableCell>
                        <Badge variant={r.status === "PASSED" ? "default" : "destructive"}>
                          {r.status === "PASSED" ? "Passed" : r.status}
                        </Badge>
                      </TableCell>
                      <TableCell className="font-mono text-xs">{r.recovery_ms} ms</TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            </div>
          ) : (
            <p className="text-xs text-muted-foreground">No resilience drill records loaded yet.</p>
          )}
        </CardContent>
      </Card>
    </div>
  );
}
