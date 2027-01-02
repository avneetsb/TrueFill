import { useState } from "react";
import { Check, Copy, Download, HardDrive, X } from "lucide-react";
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
  formatBpsPct,
  formatStorageBytes,
  type AnalyticsExportReportDto,
  type ExportAnalyticsReportOptions,
  type StorageHealthDto,
  type StorageTieringBreakdownDto,
  type SymbolStorageAuditDto,
} from "@/lib/api";

function pctOf(used: number, cap: number): number {
  if (cap <= 0) return 0;
  return Math.min(100, Math.round((Math.max(0, used) / cap) * 100));
}

export interface StorageBudgetSectionProps {
  storageHealth: StorageHealthDto | null;
  tiering: StorageTieringBreakdownDto | null;
  symbolAudit: SymbolStorageAuditDto[];
  onOpenSymbolAudit: () => void;
}

export function StorageBudgetSection({
  storageHealth,
  tiering,
  symbolAudit,
  onOpenSymbolAudit,
}: StorageBudgetSectionProps) {
  return (
    <div className="space-y-4" data-testid="storage-budget-section">
      <Card>
        <CardHeader className="pb-2">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <CardTitle className="text-base">Storage Budget &amp; SSD Runway</CardTitle>
              <CardDescription className="text-xs">
                Canonical targets: ~15 GB/yr live · ~29 GB 5-yr bootstrap · 45 GB active cap ·
                &lt; 15 MB/yr analytics metadata.
              </CardDescription>
            </div>
            {symbolAudit.length > 0 && (
              <Button size="sm" variant="outline" onClick={onOpenSymbolAudit}>
                <HardDrive className="mr-1.5 h-3.5 w-3.5" />
                Inspect By Symbol
              </Button>
            )}
          </div>
        </CardHeader>
        <CardContent className="space-y-4 text-xs">
          {storageHealth && (
            <>
              <div className="space-y-1">
                <div className="flex items-center justify-between">
                  <span className="text-muted-foreground">Annual live market archive</span>
                  <span className="font-mono font-semibold">
                    {formatStorageBytes(storageHealth.total_live_annual_bytes)} /{" "}
                    {formatStorageBytes(storageHealth.target_annual_bytes)}
                  </span>
                </div>
                <Progress
                  value={pctOf(storageHealth.total_live_annual_bytes, storageHealth.target_annual_bytes)}
                  className="h-2"
                />
              </div>

              <div className="space-y-1">
                <div className="flex items-center justify-between">
                  <span className="text-muted-foreground">Analytics metadata database</span>
                  <span className="font-mono font-semibold">
                    {formatStorageBytes(
                      storageHealth.analytics_pg_bytes ??
                        storageHealth.c23_pg_bytes ??
                        storageHealth.pg_metadata_bytes,
                    )}{" "}
                    /{" "}
                    {formatStorageBytes(
                      storageHealth.analytics_pg_cap_bytes ??
                        storageHealth.c23_pg_cap_bytes ??
                        15_000_000,
                    )}
                  </span>
                </div>
                <Progress
                  value={pctOf(
                    storageHealth.analytics_pg_bytes ??
                      storageHealth.c23_pg_bytes ??
                      storageHealth.pg_metadata_bytes,
                    storageHealth.analytics_pg_cap_bytes ??
                      storageHealth.c23_pg_cap_bytes ??
                      15_000_000,
                  )}
                  className="h-2"
                />
              </div>

              <div className="space-y-1">
                <div className="flex items-center justify-between">
                  <span className="text-muted-foreground">Total database metadata (incl. tax ledger)</span>
                  <span className="font-mono font-semibold">
                    {formatStorageBytes(storageHealth.pg_metadata_bytes)} /{" "}
                    {formatStorageBytes(storageHealth.pg_metadata_target_bytes)}
                  </span>
                </div>
                <Progress
                  value={pctOf(storageHealth.pg_metadata_bytes, storageHealth.pg_metadata_target_bytes)}
                  className="h-2"
                />
              </div>

              <div className="grid gap-2 sm:grid-cols-3">
                <div className="rounded border p-2.5">
                  <p className="text-muted-foreground">256 GB SSD runway</p>
                  <p className="font-mono text-base font-semibold">
                    ~{storageHealth.runway_256gb_years ?? 8} years
                  </p>
                </div>
                <div className="rounded border p-2.5">
                  <p className="text-muted-foreground">512 GB SSD runway</p>
                  <p className="font-mono text-base font-semibold">
                    ~{storageHealth.runway_512gb_years ?? 16} years
                  </p>
                </div>
                <div className="rounded border p-2.5">
                  <p className="text-muted-foreground">Free NVMe space</p>
                  <p className="font-mono text-base font-semibold">
                    {formatBpsPct(storageHealth.nvme_free_pct_bps)}
                  </p>
                </div>
              </div>
            </>
          )}
        </CardContent>
      </Card>

      {tiering && (
        <Card>
          <CardHeader className="pb-2">
            <CardTitle className="text-base">Tiered Compression Buckets</CardTitle>
          </CardHeader>
          <CardContent className="overflow-x-auto">
            <Table>
              <TableHeader>
                <TableRow>
                  <TableHead>Bucket</TableHead>
                  <TableHead>Compression</TableHead>
                  <TableHead>Retention</TableHead>
                  <TableHead>Size</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {tiering.buckets.map((b) => (
                  <TableRow key={b.tier_name}>
                    <TableCell className="font-medium">{b.tier_name}</TableCell>
                    <TableCell className="font-mono text-xs">{b.compression}</TableCell>
                    <TableCell className="text-xs text-muted-foreground">{b.retention_policy}</TableCell>
                    <TableCell className="font-mono text-xs">{formatStorageBytes(b.bytes_used)}</TableCell>
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </CardContent>
        </Card>
      )}
    </div>
  );
}

export function SymbolStorageAuditDrawer({
  open,
  rows,
  onClose,
}: {
  open: boolean;
  rows: SymbolStorageAuditDto[];
  onClose: () => void;
}) {
  if (!open) return null;
  return (
    <div
      className="fixed inset-0 z-50 flex justify-end bg-black/40"
      role="dialog"
      aria-modal="true"
      data-testid="symbol-storage-audit-drawer"
    >
      <div className="flex h-full w-full max-w-lg flex-col border-l bg-background p-5 shadow-xl">
        <div className="flex items-center justify-between border-b pb-3">
          <div>
            <h3 className="text-base font-semibold">Storage Audit by Symbol</h3>
            <p className="text-xs text-muted-foreground">
              Compressed archive size and quote count per tracked contract.
            </p>
          </div>
          <Button variant="ghost" size="icon" onClick={onClose} aria-label="Close drawer">
            <X className="h-4 w-4" />
          </Button>
        </div>
        <div className="mt-4 flex-1 overflow-y-auto">
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Symbol</TableHead>
                <TableHead>Broker</TableHead>
                <TableHead>Size</TableHead>
                <TableHead>Share</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {rows.map((r) => (
                <TableRow key={r.symbol}>
                  <TableCell className="font-mono font-medium">{r.symbol}</TableCell>
                  <TableCell className="text-xs">{r.broker_name}</TableCell>
                  <TableCell className="font-mono text-xs">{formatStorageBytes(r.bytes_on_disk)}</TableCell>
                  <TableCell className="font-mono text-xs">{formatBpsPct(r.share_bps)}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </div>
      </div>
    </div>
  );
}

export function ExportReportModal({
  open,
  exporting,
  lastReport,
  onClose,
  onExport,
}: {
  open: boolean;
  exporting: boolean;
  lastReport: AnalyticsExportReportDto | null;
  onClose: () => void;
  onExport: (opts: ExportAnalyticsReportOptions) => void;
}) {
  const [format, setFormat] = useState<"json" | "csv">("csv");
  const [windowLabel, setWindowLabel] = useState("Last 90 Days");
  const [includeReadiness, setIncludeReadiness] = useState(true);
  const [includeGaps, setIncludeGaps] = useState(true);
  const [includeCoverage, setIncludeCoverage] = useState(true);
  const [copied, setCopied] = useState(false);

  if (!open) return null;

  const handleDownload = () => {
    if (!lastReport) return;
    const blob = new Blob([lastReport.content], {
      type: lastReport.format === "csv" ? "text/csv;charset=utf-8" : "application/json",
    });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = lastReport.filename;
    a.click();
    URL.revokeObjectURL(url);
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4"
      role="dialog"
      aria-modal="true"
      data-testid="export-report-modal"
    >
      <Card className="w-full max-w-lg shadow-xl">
        <CardHeader className="pb-2">
          <div className="flex items-center justify-between">
            <CardTitle className="text-base">Export Audit Report</CardTitle>
            <Button variant="ghost" size="icon" onClick={onClose} aria-label="Close modal">
              <X className="h-4 w-4" />
            </Button>
          </div>
          <CardDescription className="text-xs">
            Generates a read-only JSON or spreadsheet-safe CSV signed with a tamper-evident hash.
          </CardDescription>
        </CardHeader>
        <CardContent className="space-y-4 text-xs">
          <div className="space-y-1.5">
            <p className="font-medium">Format</p>
            <div className="flex gap-2">
              <Button
                size="sm"
                variant={format === "csv" ? "default" : "outline"}
                onClick={() => setFormat("csv")}
              >
                CSV Spreadsheet
              </Button>
              <Button
                size="sm"
                variant={format === "json" ? "default" : "outline"}
                onClick={() => setFormat("json")}
              >
                JSON Structured
              </Button>
            </div>
          </div>

          <div className="space-y-1.5">
            <p className="font-medium">Date window</p>
            <div className="flex flex-wrap gap-2">
              {["Last 30 Days", "Last 90 Days", "Full FY"].map((w) => (
                <Button
                  key={w}
                  size="sm"
                  variant={windowLabel === w ? "secondary" : "outline"}
                  onClick={() => setWindowLabel(w)}
                >
                  {w}
                </Button>
              ))}
            </div>
          </div>

          <div className="space-y-1.5">
            <p className="font-medium">Sections included</p>
            <div className="flex flex-wrap gap-3">
              <label className="flex items-center gap-1.5">
                <input
                  type="checkbox"
                  checked={includeReadiness}
                  onChange={(e) => setIncludeReadiness(e.target.checked)}
                />
                Readiness gates
              </label>
              <label className="flex items-center gap-1.5">
                <input
                  type="checkbox"
                  checked={includeGaps}
                  onChange={(e) => setIncludeGaps(e.target.checked)}
                />
                Gap log
              </label>
              <label className="flex items-center gap-1.5">
                <input
                  type="checkbox"
                  checked={includeCoverage}
                  onChange={(e) => setIncludeCoverage(e.target.checked)}
                />
                Coverage summary
              </label>
            </div>
          </div>

          <div className="flex justify-end gap-2">
            <Button variant="outline" size="sm" onClick={onClose}>
              Close
            </Button>
            <Button
              size="sm"
              disabled={exporting}
              onClick={() =>
                onExport({
                  format,
                  window_label: windowLabel,
                  include_readiness: includeReadiness,
                  include_gaps: includeGaps,
                  include_coverage: includeCoverage,
                })
              }
            >
              {exporting ? "Generating..." : "Generate Report"}
            </Button>
          </div>

          {lastReport && (
            <div className="space-y-2 rounded-md border bg-muted/30 p-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <span className="font-mono font-medium">{lastReport.filename}</span>
                <Badge variant="success">{lastReport.row_count ?? 0} rows</Badge>
              </div>
              {lastReport.report_blake3_hex && (
                <div className="flex items-center justify-between gap-2 font-mono text-[11px] text-muted-foreground">
                  <span className="truncate">Hash: {lastReport.report_blake3_hex}</span>
                  <Button
                    size="sm"
                    variant="ghost"
                    className="h-6 px-2"
                    onClick={() => {
                      void navigator.clipboard?.writeText(lastReport.report_blake3_hex ?? "");
                      setCopied(true);
                      setTimeout(() => setCopied(false), 1500);
                    }}
                  >
                    {copied ? <Check className="h-3 w-3" /> : <Copy className="h-3 w-3" />}
                  </Button>
                </div>
              )}
              <Button size="sm" variant="outline" className="w-full" onClick={handleDownload}>
                <Download className="mr-1.5 h-3.5 w-3.5" />
                Download {lastReport.format.toUpperCase()}
              </Button>
            </div>
          )}
        </CardContent>
      </Card>
    </div>
  );
}
