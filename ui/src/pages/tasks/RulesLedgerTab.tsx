import { CalendarClock, CheckCircle2, RefreshCw, ShieldCheck, XCircle } from "lucide-react";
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
import {
  formatStorageBytes,
  type AutonomousRuleLedgerEntryDto,
  type AutonomousRulesLedgerRespDto,
  type CircularImpactReportDto,
  type RuleUpdaterRunDto,
} from "@/lib/api";

const WATCHER_SOURCES = [
  "NSE Equity & F&O Circulars",
  "NSE Lot Size Revisions",
  "NSE Weekly Expiry Shifts",
  "NSE Market Holidays",
  "NSE Corporate Actions",
  "NSE Surveillance / Ban List",
  "BSE Equity & Derivatives Circulars",
  "BSE Lot Size Revisions",
  "BSE Expiry Calendar",
  "MCX Commodity Circulars",
  "MCX Contract Specifications",
  "MCX Margin & Delivery Window",
  "SEBI Policy Circulars",
  "SEBI F&O Eligibility Criteria",
  "SEBI True-to-Label Fee Rules",
  "Income Tax / Finance Act STT",
  "Stamp Duty & GST Schedule",
  "Exchange Transaction Charges",
];

export interface RulesLedgerTabProps {
  ledger: AutonomousRulesLedgerRespDto | null;
  circulars: CircularImpactReportDto[];
  updaterRuns: RuleUpdaterRunDto[];
  syncing?: boolean;
  onSyncCirculars: () => void;
  onReviewEntry: (entry: AutonomousRuleLedgerEntryDto, mode: "approve" | "reject") => void;
}

/** 5-Year Historical Rules Ledger, 30-Day Circular Radar & 18 Watcher Audit (`06.5`). */
export function RulesLedgerTab({
  ledger,
  circulars,
  updaterRuns,
  syncing = false,
  onSyncCirculars,
  onReviewEntry,
}: RulesLedgerTabProps) {
  const entries = ledger?.entries ?? [];
  const corpusBytes = ledger?.rules_corpus_bytes ?? 14_200_000;

  return (
    <div className="space-y-4">
      {/* Header Badge + Sync Action */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap items-center gap-2">
          <Badge variant="outline" className="border-emerald-500/40 text-emerald-400">
            RULES CORPUS &lt; 25 MB
          </Badge>
          <span className="text-xs text-muted-foreground">
            {ledger?.poll_cadence_ist ?? "Polled daily at 07:30 & 18:30 IST"}
          </span>
        </div>
        <Button size="sm" variant="outline" disabled={syncing} onClick={onSyncCirculars}>
          <RefreshCw className={`size-3.5 ${syncing ? "animate-spin" : ""}`} />
          {syncing ? "Checking..." : "Check Exchange Circulars"}
        </Button>
      </div>

      {/* 4 Rules KPI Cards */}
      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
        <Card>
          <CardHeader className="pb-2">
            <CardDescription className="text-xs">Automated Watchers</CardDescription>
            <CardTitle className="font-mono text-2xl tabular-nums">
              {ledger?.total_watchers ?? 18}
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">
            +{ledger?.extra_feeds_count ?? 2} supplementary feeds
          </CardContent>
        </Card>
        <Card>
          <CardHeader className="pb-2">
            <CardDescription className="text-xs">Awaiting Approval</CardDescription>
            <CardTitle className="font-mono text-2xl tabular-nums">
              {ledger?.staged_review_count ?? 0}
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-amber-400">
            6-digit phone code required
          </CardContent>
        </Card>
        <Card>
          <CardHeader className="pb-2">
            <CardDescription className="text-xs">Corpus Size</CardDescription>
            <CardTitle className="font-mono text-2xl tabular-nums">
              {formatStorageBytes(corpusBytes)}
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-emerald-400">
            Compact versioned history
          </CardContent>
        </Card>
        <Card>
          <CardHeader className="pb-2">
            <CardDescription className="text-xs">Historical Span</CardDescription>
            <CardTitle className="font-mono text-2xl tabular-nums">
              {ledger?.historical_span_label ?? "2021–2026+"}
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">
            Point-in-time accurate rules
          </CardContent>
        </Card>
      </div>

      {/* 30-Day Upcoming Circular Impact Radar */}
      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="flex items-center gap-2 text-sm">
            <CalendarClock className="size-4 text-amber-400" />
            Upcoming Exchange Circular Radar (Next 30 Days)
          </CardTitle>
          <CardDescription className="text-xs">
            Tracks lot size revisions, expiry shifts, and changes requiring strategy re-check.
          </CardDescription>
        </CardHeader>
        <CardContent className="overflow-x-auto">
          {circulars.length === 0 ? (
            <p className="py-4 text-center text-xs text-muted-foreground">
              No pending exchange circular changes in the next 30 days.
            </p>
          ) : (
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead className="text-xs">Symbol</TableHead>
                  <TableHead className="text-xs">Milestone</TableHead>
                  <TableHead className="text-xs">Change</TableHead>
                  <TableHead className="text-xs">Reference</TableHead>
                  <TableHead className="text-xs">Status</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {circulars.map((c) => (
                  <TableRow key={`${c.exchange}-${c.underlying}-${c.source_ref}`}>
                    <TableCell className="text-xs font-medium">
                      {c.exchange} · {c.underlying}
                    </TableCell>
                    <TableCell className="font-mono text-xs tabular-nums">
                      <Badge variant="outline">{c.milestone}</Badge>
                    </TableCell>
                    <TableCell className="text-xs">
                      Lot size {c.old_lot_size} → {c.new_lot_size}
                    </TableCell>
                    <TableCell className="font-mono text-[11px] text-muted-foreground">
                      {c.source_ref}
                    </TableCell>
                    <TableCell className="text-xs">
                      {c.requires_governance_regate ? (
                        <Badge variant="destructive" className="text-[10px]">
                          Requires Strategy Re-Check
                        </Badge>
                      ) : (
                        <Badge variant="secondary" className="text-[10px]">
                          Auto-Tracked
                        </Badge>
                      )}
                    </TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          )}
        </CardContent>
      </Card>

      {/* Chronological Rules Timeline */}
      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="text-sm">Rule Change Timeline &amp; Operator Approval</CardTitle>
          <CardDescription className="text-xs">
            Every regulatory update carries a cryptographic digest before it can affect trading or tax math.
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-2.5">
          {entries.map((entry) => {
            const staged = entry.review_state.toUpperCase() === "STAGED_REVIEW";
            const rejected = entry.review_state.toUpperCase() === "REJECTED";
            return (
              <div
                key={entry.entry_id}
                className="flex flex-wrap items-start justify-between gap-3 rounded-lg border border-border bg-background/50 p-3 text-xs"
              >
                <div className="min-w-0 flex-1 space-y-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="font-mono text-[11px] text-muted-foreground tabular-nums">
                      {entry.effective_date_ist}
                    </span>
                    <Badge variant="outline" className="text-[10px]">
                      {entry.exchange}
                    </Badge>
                    <span className="font-semibold text-foreground">{entry.title}</span>
                    {staged ? (
                      <Badge className="bg-amber-500/20 text-amber-300 border-amber-500/40 text-[10px]">
                        Needs Approval
                      </Badge>
                    ) : rejected ? (
                      <Badge variant="destructive" className="text-[10px]">
                        Rejected
                      </Badge>
                    ) : (
                      <Badge variant="secondary" className="text-[10px]">
                        <CheckCircle2 className="mr-1 size-3 text-emerald-400" />
                        Active
                      </Badge>
                    )}
                  </div>
                  <p className="text-muted-foreground">{entry.detail}</p>
                  <div className="font-mono text-[10px] text-muted-foreground">
                    {entry.source_watcher} · Digest {entry.diff_sha256_hex.slice(0, 16)}...
                  </div>
                </div>

                {staged ? (
                  <div className="flex shrink-0 items-center gap-2">
                    <Button
                      size="sm"
                      onClick={() => onReviewEntry(entry, "approve")}
                    >
                      <ShieldCheck className="size-3" />
                      Approve
                    </Button>
                    <Button
                      size="sm"
                      variant="outline"
                      onClick={() => onReviewEntry(entry, "reject")}
                    >
                      <XCircle className="size-3" />
                      Reject
                    </Button>
                  </div>
                ) : null}
              </div>
            );
          })}
        </CardContent>
      </Card>

      {/* 18-Source Watcher Audit Table */}
      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="text-sm">18 Automated Exchange &amp; Tax Watchers</CardTitle>
          <CardDescription className="text-xs">
            Strict allowlist egress prevents unauthorized outbound network calls.
          </CardDescription>
        </CardHeader>
        <CardContent className="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
          {WATCHER_SOURCES.map((sourceName, idx) => {
            const run = updaterRuns[idx];
            return (
              <div
                key={sourceName}
                className="flex items-center justify-between gap-2 rounded-md border border-border bg-background/40 px-3 py-2 text-xs"
              >
                <span className="truncate text-foreground">{sourceName}</span>
                <Badge variant="outline" className="shrink-0 text-[10px] text-emerald-400">
                  {run?.status ?? "OK"}
                </Badge>
              </div>
            );
          })}
        </CardContent>
      </Card>
    </div>
  );
}
