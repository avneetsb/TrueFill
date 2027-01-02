import { useMemo, useState } from "react";
import {
  CheckCircle2,
  ChevronDown,
  ChevronUp,
  Play,
  Search,
  ShieldCheck,
  X,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Progress } from "@/components/ui/progress";
import { formatStorageBytes, type AnalyticsGapDto } from "@/lib/api";

function severityVariant(sev?: string): "destructive" | "warning" | "secondary" {
  if (sev === "P0") return "destructive";
  if (sev === "P1") return "warning";
  return "secondary";
}

function statusLabel(status: string): string {
  if (status === "BACKFILL_QUEUED" || status === "QUEUED") return "Queued";
  if (status === "RUNNING") return "Downloading";
  if (status === "RESOLVED_REAL") return "Filled (Real)";
  if (status === "RESOLVED_SYNTH") return "Filled (Est)";
  if (status === "EXEMPT") return "Holiday (Exempt)";
  if (status === "OPEN") return "Open";
  return status;
}

export interface GapsAndBackfillSectionProps {
  gaps: AnalyticsGapDto[];
  busyGapId: string | null;
  busyAll: boolean;
  onConfirmBackfill: (gapId: string) => void;
  onBackfillAll: () => void;
}

export function GapsAndBackfillSection({
  gaps,
  busyGapId,
  busyAll,
  onConfirmBackfill,
  onBackfillAll,
}: GapsAndBackfillSectionProps) {
  const [statusFilter, setStatusFilter] = useState<string>("ALL");
  const [severityFilter, setSeverityFilter] = useState<string>("ALL");
  const [search, setSearch] = useState("");
  const [expandedId, setExpandedId] = useState<string | null>(null);
  const [modalGap, setModalGap] = useState<AnalyticsGapDto | null>(null);

  const openGaps = useMemo(
    () => gaps.filter((g) => !g.holiday_exempt && g.status === "OPEN"),
    [gaps],
  );
  const activeQueued = useMemo(
    () => gaps.find((g) => g.status === "BACKFILL_QUEUED" || g.status === "RUNNING") ?? null,
    [gaps],
  );

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    return gaps.filter((g) => {
      if (statusFilter === "OPEN" && g.status !== "OPEN") return false;
      if (statusFilter === "QUEUED" && g.status !== "BACKFILL_QUEUED" && g.status !== "QUEUED") {
        return false;
      }
      if (statusFilter === "EXEMPT" && !g.holiday_exempt) return false;
      if (severityFilter !== "ALL" && (g.severity ?? "INFO") !== severityFilter) return false;
      if (
        q &&
        !(g.symbol ?? "").toLowerCase().includes(q) &&
        !g.canonical_id.toLowerCase().includes(q) &&
        !(g.broker_name ?? "").toLowerCase().includes(q)
      ) {
        return false;
      }
      return true;
    });
  }, [gaps, statusFilter, severityFilter, search]);

  return (
    <div className="space-y-4" data-testid="gaps-backfill-section">
      {/* Live 4-Step Backfill Progress Storyboard */}
      {activeQueued && (
        <Card className="border-primary/40 bg-primary/5" data-testid="backfill-storyboard">
          <CardHeader className="pb-2">
            <CardTitle className="text-sm">
              Filling missing data: {activeQueued.symbol ?? activeQueued.canonical_id}
            </CardTitle>
            <CardDescription className="text-xs">
              Safe background download from {activeQueued.broker_name ?? "broker"} — live trading
              streams are never interrupted.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-2">
            <Progress value={Math.max(25, activeQueued.progress_pct ?? 25)} className="h-2" />
            <div className="grid gap-2 text-[11px] sm:grid-cols-4">
              {["1. Request queued", "2. Fetch historical bars", "3. Merge & verify", "4. Update readiness"].map(
                (step, idx) => (
                  <div
                    key={step}
                    className={`rounded border px-2 py-1 ${idx === 0 ? "border-primary bg-primary/10 font-medium" : "text-muted-foreground"}`}
                  >
                    {step}
                  </div>
                ),
              )}
            </div>
          </CardContent>
        </Card>
      )}

      <Card>
        <CardHeader className="pb-3">
          <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
            <div>
              <CardTitle className="text-base">Missing Data &amp; Recovery Log</CardTitle>
              <CardDescription className="text-xs">
                Official exchange holidays are marked exempt automatically and never trigger alerts.
              </CardDescription>
            </div>
            {openGaps.length > 0 && (
              <Button size="sm" onClick={onBackfillAll} disabled={busyAll}>
                <Play className="mr-1.5 h-3.5 w-3.5" />
                {busyAll ? "Queueing all..." : `Fill All Open Gaps (${openGaps.length})`}
              </Button>
            )}
          </div>
          <div className="mt-3 flex flex-col gap-2 sm:flex-row sm:items-center">
            <div className="relative flex-1">
              <Search className="absolute left-2.5 top-2.5 h-3.5 w-3.5 text-muted-foreground" />
              <Input
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="Filter by symbol or broker..."
                className="h-8 pl-8 text-xs"
              />
            </div>
            <div className="flex flex-wrap gap-1.5">
              {(["ALL", "OPEN", "QUEUED", "EXEMPT"] as const).map((st) => (
                <Button
                  key={st}
                  size="sm"
                  variant={statusFilter === st ? "default" : "outline"}
                  className="h-8 text-xs"
                  onClick={() => setStatusFilter(st)}
                >
                  {st === "ALL" ? "All" : st === "OPEN" ? "Open" : st === "QUEUED" ? "Queued" : "Holidays"}
                </Button>
              ))}
              {(["ALL", "P0", "P1", "P2"] as const).map((sv) => (
                <Button
                  key={sv}
                  size="sm"
                  variant={severityFilter === sv ? "secondary" : "ghost"}
                  className="h-8 text-xs"
                  onClick={() => setSeverityFilter(sv)}
                >
                  {sv === "ALL" ? "Any Priority" : sv}
                </Button>
              ))}
            </div>
          </div>
        </CardHeader>
        <CardContent className="space-y-2">
          {filtered.length === 0 ? (
            <div className="flex flex-col items-center justify-center rounded-lg border border-dashed py-8 text-center">
              <CheckCircle2 className="mb-2 h-6 w-6 text-emerald-500" />
              <p className="text-sm font-medium">All clear — no matching data gaps</p>
              <p className="text-xs text-muted-foreground">
                Your selected window has complete verified market coverage.
              </p>
            </div>
          ) : (
            filtered.map((g) => {
              const isExpanded = expandedId === g.gap_id;
              const canBackfill = !g.holiday_exempt && g.status === "OPEN";
              return (
                <div key={g.gap_id} className="rounded-lg border p-3 text-xs">
                  <div className="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
                    <div className="flex flex-wrap items-center gap-2">
                      <Badge variant={severityVariant(g.severity)}>{g.severity ?? "INFO"}</Badge>
                      <span className="font-mono font-semibold">{g.symbol ?? g.canonical_id}</span>
                      <span className="font-mono text-muted-foreground">{g.trade_date}</span>
                      {g.window_ist && <span className="text-muted-foreground">{g.window_ist}</span>}
                      <Badge variant="outline">{statusLabel(g.status)}</Badge>
                    </div>
                    <div className="flex items-center gap-2">
                      {canBackfill && (
                        <Button
                          size="sm"
                          variant="outline"
                          disabled={busyGapId === g.gap_id}
                          onClick={() => setModalGap(g)}
                        >
                          Backfill
                        </Button>
                      )}
                      <Button
                        size="sm"
                        variant="ghost"
                        onClick={() => setExpandedId(isExpanded ? null : g.gap_id)}
                        aria-label="Toggle gap details"
                      >
                        {isExpanded ? (
                          <ChevronUp className="h-4 w-4" />
                        ) : (
                          <ChevronDown className="h-4 w-4" />
                        )}
                      </Button>
                    </div>
                  </div>
                  {isExpanded && (
                    <div className="mt-3 grid gap-2 border-t pt-2.5 text-xs sm:grid-cols-3">
                      <div>
                        <p className="text-muted-foreground">Cause</p>
                        <p>{g.plain_english_cause ?? g.gap_class}</p>
                      </div>
                      <div>
                        <p className="text-muted-foreground">Impact</p>
                        <p>{g.impact_summary ?? "Tracked by daily coverage audit."}</p>
                      </div>
                      <div>
                        <p className="text-muted-foreground">Estimate</p>
                        <p className="font-mono">
                          {(g.est_quotes_to_fetch ?? 0).toLocaleString()} quotes ·{" "}
                          {formatStorageBytes(g.est_bytes ?? 0)} · ~{g.est_duration_secs ?? 5}s
                        </p>
                      </div>
                    </div>
                  )}
                </div>
              );
            })
          )}
        </CardContent>
      </Card>

      {/* Fill Missing Data Confirmation Modal (Paper 13.4) */}
      {modalGap && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4"
          role="dialog"
          aria-modal="true"
          data-testid="backfill-confirm-modal"
        >
          <Card className="w-full max-w-md shadow-xl">
            <CardHeader className="pb-2">
              <div className="flex items-center justify-between">
                <CardTitle className="text-base">Fill missing data</CardTitle>
                <Button variant="ghost" size="icon" onClick={() => setModalGap(null)} aria-label="Close modal">
                  <X className="h-4 w-4" />
                </Button>
              </div>
              <CardDescription className="text-xs">
                Download historical quotes for{" "}
                <span className="font-mono font-semibold text-foreground">
                  {modalGap.symbol ?? modalGap.canonical_id}
                </span>{" "}
                on {modalGap.trade_date}.
              </CardDescription>
            </CardHeader>
            <CardContent className="space-y-3 text-xs">
              <div className="grid grid-cols-2 gap-2 rounded-md border bg-muted/30 p-3">
                <div>
                  <span className="text-muted-foreground">Broker source</span>
                  <p className="font-medium">{modalGap.broker_name ?? "Assigned broker"}</p>
                </div>
                <div>
                  <span className="text-muted-foreground">Estimated size</span>
                  <p className="font-mono font-medium">{formatStorageBytes(modalGap.est_bytes ?? 0)}</p>
                </div>
                <div>
                  <span className="text-muted-foreground">Quotes to fetch</span>
                  <p className="font-mono font-medium">
                    {(modalGap.est_quotes_to_fetch ?? 0).toLocaleString()}
                  </p>
                </div>
                <div>
                  <span className="text-muted-foreground">Estimated time</span>
                  <p className="font-mono font-medium">~{modalGap.est_duration_secs ?? 6}s</p>
                </div>
              </div>
              <div className="flex items-start gap-2 rounded-md border border-emerald-500/30 bg-emerald-500/10 p-2.5 text-emerald-700 dark:text-emerald-300">
                <ShieldCheck className="mt-0.5 h-4 w-4 shrink-0" />
                <span>
                  No phone code required — this is a read-only historical quote download that never
                  places orders or touches trading funds.
                </span>
              </div>
              <div className="flex justify-end gap-2 pt-1">
                <Button variant="outline" size="sm" onClick={() => setModalGap(null)}>
                  Cancel
                </Button>
                <Button
                  size="sm"
                  onClick={() => {
                    onConfirmBackfill(modalGap.gap_id);
                    setModalGap(null);
                  }}
                >
                  Start Backfill
                </Button>
              </div>
            </CardContent>
          </Card>
        </div>
      )}
    </div>
  );
}
