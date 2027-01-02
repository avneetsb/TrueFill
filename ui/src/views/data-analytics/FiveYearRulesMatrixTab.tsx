import { CheckCircle2, HardDrive, ShieldCheck } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import { formatBpsPct, formatStorageBytes, type RulesReadinessMatrixDto } from "@/lib/api";

export interface FiveYearRulesMatrixTabProps {
  matrix: RulesReadinessMatrixDto | null;
}

export function FiveYearRulesMatrixTab({ matrix }: FiveYearRulesMatrixTabProps) {
  if (!matrix) {
    return (
      <Card>
        <CardContent className="py-8 text-center text-xs text-muted-foreground">
          Loading 5-year historical rules &amp; archive matrix...
        </CardContent>
      </Card>
    );
  }

  return (
    <div className="space-y-4" data-testid="five-year-rules-matrix-tab">
      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
        <Card>
          <CardHeader className="pb-2">
            <CardDescription>Live Depth (2025–2026)</CardDescription>
            <CardTitle className="font-mono text-2xl">
              {formatBpsPct(matrix.live_l5_coverage_bps)}
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">5-level order book archive</CardContent>
        </Card>
        <Card>
          <CardHeader className="pb-2">
            <CardDescription>Cold History (2021–2024)</CardDescription>
            <CardTitle className="font-mono text-2xl">
              {formatBpsPct(matrix.cold_1m_coverage_bps)}
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">1-minute bars + Bhavcopy</CardContent>
        </Card>
        <Card>
          <CardHeader className="pb-2">
            <CardDescription>Rules Corpus Complete</CardDescription>
            <CardTitle className="font-mono text-2xl">
              {formatBpsPct(matrix.rules_corpus_bps)}
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">
            {formatStorageBytes(matrix.rules_corpus_bytes)} total
          </CardContent>
        </Card>
        <Card>
          <CardHeader className="pb-2">
            <CardDescription>5-Year Archive Footprint</CardDescription>
            <CardTitle className="font-mono text-2xl">~29 GB</CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">
            Under 45 GB cap · ~15 GB/yr live
          </CardContent>
        </Card>
      </div>

      {/* 2021–2026 Segment Coverage Matrix */}
      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="text-base">5-Year Market Coverage by Segment (2021–2026)</CardTitle>
          <CardDescription className="text-xs">
            Point-in-time archive spans live 5-level snapshots and compact cold 1-minute history.
          </CardDescription>
        </CardHeader>
        <CardContent className="overflow-x-auto">
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Segment</TableHead>
                {matrix.years.map((y) => (
                  <TableHead key={y} className="font-mono">
                    {y}
                  </TableHead>
                ))}
                <TableHead>Size</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {matrix.segments.map((seg) => (
                <TableRow key={seg.segment_label}>
                  <TableCell className="font-medium">{seg.segment_label}</TableCell>
                  {seg.year_bps.map((bps, idx) => (
                    <TableCell key={`${seg.segment_label}-${idx}`} className="font-mono text-xs">
                      <Badge variant={bps >= 9_950 ? "success" : bps >= 9_850 ? "secondary" : "warning"}>
                        {formatBpsPct(bps)}
                      </Badge>
                    </TableCell>
                  ))}
                  <TableCell className="font-mono text-xs">{seg.size_display}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </CardContent>
      </Card>

      {/* Regulatory Epochs Checklist */}
      <Card>
        <CardHeader className="pb-2">
          <CardTitle className="text-base">Indian Regulatory Epochs Verified</CardTitle>
          <CardDescription className="text-xs">
            Active rule snapshot hash:{" "}
            <span className="font-mono">{matrix.rules_snapshot_hash.slice(0, 16)}…</span>
          </CardDescription>
        </CardHeader>
        <CardContent className="grid gap-2 md:grid-cols-2">
          {matrix.epochs.map((ep) => (
            <div key={ep.epoch_id} className="flex items-start gap-2 rounded-md border p-3 text-xs">
              <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-emerald-500" />
              <div>
                <div className="flex items-center gap-2">
                  <span className="font-mono font-semibold">{ep.effective_date_ist}</span>
                  <Badge variant={ep.verified ? "success" : "warning"}>
                    {ep.verified ? "Verified" : "Pending"}
                  </Badge>
                </div>
                <p className="mt-0.5 text-muted-foreground">{ep.summary}</p>
              </div>
            </div>
          ))}
        </CardContent>
      </Card>

      {/* Black-76 Cold Synthesis & CAS Exclusion Audit */}
      <div className="grid gap-4 md:grid-cols-2">
        <Card>
          <CardHeader className="pb-2">
            <CardTitle className="text-sm">Cold Archive On-the-Fly Synthesis</CardTitle>
            <CardDescription className="text-xs">
              2021–2024 historical chains stay compact by reconstructing book depth dynamically from
              volatility curves.
            </CardDescription>
          </CardHeader>
          <CardContent className="space-y-2 text-xs">
            <div className="flex items-center justify-between">
              <span className="text-muted-foreground">Status</span>
              <Badge variant={matrix.cas_and_synthesis.black76_synthesis_ready ? "success" : "warning"}>
                {matrix.cas_and_synthesis.black76_synthesis_ready ? "Ready" : "Unavailable"}
              </Badge>
            </div>
            <div className="flex items-center justify-between">
              <span className="text-muted-foreground">Estimated SSD saved</span>
              <span className="font-mono font-semibold">
                ~{matrix.cas_and_synthesis.estimated_ssd_saved_gb} GB
              </span>
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-2">
            <div className="flex items-center justify-between">
              <CardTitle className="text-sm">Closing Auction Lockout Audit</CardTitle>
              <ShieldCheck className="h-4 w-4 text-emerald-500" />
            </div>
            <CardDescription className="text-xs">
              Verifies zero entries, order updates, or holds crossed restricted auction windows.
            </CardDescription>
          </CardHeader>
          <CardContent className="grid grid-cols-3 gap-2 text-center text-xs">
            <div className="rounded border p-2">
              <p className="font-mono text-lg font-semibold">
                {matrix.cas_and_synthesis.cas_entries_blocked_or_zero}
              </p>
              <p className="text-muted-foreground">Entries</p>
            </div>
            <div className="rounded border p-2">
              <p className="font-mono text-lg font-semibold">
                {matrix.cas_and_synthesis.cas_modifies_crossing}
              </p>
              <p className="text-muted-foreground">Modifies</p>
            </div>
            <div className="rounded border p-2">
              <p className="font-mono text-lg font-semibold">
                {matrix.cas_and_synthesis.cas_holds_crossing}
              </p>
              <p className="text-muted-foreground">Holds</p>
            </div>
          </CardContent>
        </Card>
      </div>

      <Card className="border-primary/25 bg-primary/5">
        <CardContent className="flex items-start gap-3 p-3.5 text-xs">
          <HardDrive className="mt-0.5 h-4 w-4 shrink-0 text-primary" />
          <p>
            <span className="font-semibold">Lean 256 GB SSD Footprint:</span> Storing live 5-level
            data only for the active 52 symbols (~15 GB/yr) and compact 1-minute history for
            2021–2024 (~29 GB total bootstrap) keeps your entire 5-year archive safely under the
            45 GB local cap with years of runway left.
          </p>
        </CardContent>
      </Card>
    </div>
  );
}
