import { Download, X } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { formatPaiseInr } from "@/lib/api";

export interface ContractNoteDiffModalProps {
  open: boolean;
  tradeId: string | null;
  broker: string;
  truefillNetPaise: number;
  brokerNoteNetPaise: number;
  likelyCause: string;
  onClose: () => void;
}

/**
 * Covers Paper screen 08.4 (Broker Contract-Note Diff & Export Drawer Overlays).
 */
export function ContractNoteDiffModal({
  open,
  tradeId,
  broker,
  truefillNetPaise,
  brokerNoteNetPaise,
  likelyCause,
  onClose,
}: ContractNoteDiffModalProps) {
  if (!open || !tradeId) return null;
  const diff = truefillNetPaise - brokerNoteNetPaise;
  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Contract Note Comparison"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4"
    >
      <Card className="w-full max-w-md border-border">
        <CardHeader className="flex flex-row items-start justify-between">
          <div>
            <CardTitle className="text-base">Statement Check · {tradeId}</CardTitle>
            <CardDescription>{broker} contract note comparison</CardDescription>
          </div>
          <Button size="icon" variant="ghost" onClick={onClose} aria-label="Close modal">
            <X className="h-4 w-4" />
          </Button>
        </CardHeader>
        <CardContent className="space-y-3 text-xs">
          <div className="flex justify-between rounded border px-3 py-2">
            <span>TrueFill Ledger Net</span>
            <span className="font-mono font-semibold">{formatPaiseInr(truefillNetPaise)}</span>
          </div>
          <div className="flex justify-between rounded border px-3 py-2">
            <span>Broker Statement Net</span>
            <span className="font-mono font-semibold">{formatPaiseInr(brokerNoteNetPaise)}</span>
          </div>
          <div className="flex items-center justify-between rounded border px-3 py-2">
            <span>Difference</span>
            <Badge variant={Math.abs(diff) > 100 ? "warning" : "success"}>
              {formatPaiseInr(diff)}
            </Badge>
          </div>
          <p className="text-muted-foreground">{likelyCause}</p>
        </CardContent>
      </Card>
    </div>
  );
}

export interface ExportDrawerProps {
  open: boolean;
  lastSha256?: string | null;
  lastDownloadUrl?: string | null;
  onExport: (format: "CSV" | "NDJSON" | "PARQUET") => void;
  onClose: () => void;
}

export function JournalExportModal({
  open,
  lastSha256,
  lastDownloadUrl,
  onExport,
  onClose,
}: ExportDrawerProps) {
  if (!open) return null;
  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Export Trade Journal"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4"
    >
      <Card className="w-full max-w-md border-border">
        <CardHeader className="flex flex-row items-start justify-between">
          <div>
            <CardTitle className="flex items-center gap-2 text-base">
              <Download className="h-4 w-4" /> Export Trade Journal
            </CardTitle>
            <CardDescription>
              Spreadsheet cells are protected against formula injection automatically.
            </CardDescription>
          </div>
          <Button size="icon" variant="ghost" onClick={onClose} aria-label="Close export modal">
            <X className="h-4 w-4" />
          </Button>
        </CardHeader>
        <CardContent className="space-y-3">
          <div className="grid grid-cols-3 gap-2">
            {(["CSV", "NDJSON", "PARQUET"] as const).map((fmt) => (
              <Button key={fmt} variant="outline" size="sm" onClick={() => onExport(fmt)}>
                {fmt}
              </Button>
            ))}
          </div>
          {lastSha256 && (
            <div className="rounded border p-2.5 text-[11px]">
              <div className="font-medium">Verified Checksum (SHA-256)</div>
              <div className="mt-1 break-all font-mono text-muted-foreground">{lastSha256}</div>
              {lastDownloadUrl && (
                <a
                  href={lastDownloadUrl}
                  className="mt-2 inline-block font-medium underline"
                  download
                >
                  Download Export File
                </a>
              )}
            </div>
          )}
        </CardContent>
      </Card>
    </div>
  );
}
