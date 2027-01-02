import { Copy, Download, ShieldCheck } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import type { TaxSnapshotSummaryDto } from "@/lib/api";
import { taxExportPackUrl } from "@/lib/api";

const CA_PACK_FILES = [
  { name: "01_equity_delivery_stcg_111a.csv", label: "Equity Delivery STCG (111A)" },
  { name: "02_equity_delivery_ltcg_112a.csv", label: "Equity Delivery LTCG (112A)" },
  { name: "03_business_speculative_intraday.csv", label: "Speculative Intraday Equity" },
  { name: "04_business_non_speculative_fno_mcx.csv", label: "Non-Speculative F&O & MCX" },
  { name: "05_business_expenses_and_icai_44ab.csv", label: "Expenses & ICAI Sec 44AB" },
  { name: "06_loss_setoff_and_advance_tax_234bc.csv", label: "Loss Set-off & Advance Tax" },
  { name: "07_truefill_ca_schedules_workbook.xlsx", label: "Multi-Sheet CA Excel Workbook" },
  { name: "08_reconciliation_diffs_and_sha256_manifest.json", label: "Signed SHA-256 + Ed25519 Manifest" },
];

interface TaxCaPackManifestProps {
  fyLabel: string;
  entityCode: string;
  snapshotState: string;
  lastManifestSha256: string | null;
  snapshots: TaxSnapshotSummaryDto[];
  onCopy?: (msg: string) => void;
}

export function TaxCaPackManifest({
  fyLabel,
  entityCode,
  snapshotState,
  lastManifestSha256,
  snapshots,
  onCopy,
}: TaxCaPackManifestProps) {
  const handleCopyDigest = async () => {
    if (!lastManifestSha256) return;
    try {
      await navigator.clipboard.writeText(lastManifestSha256);
      onCopy?.("Manifest SHA-256 copied to clipboard.");
    } catch {
      onCopy?.("Unable to access clipboard.");
    }
  };

  return (
    <Card data-testid="tax-ca-pack-manifest">
      <CardHeader className="flex flex-wrap items-center justify-between gap-2 pb-2">
        <div>
          <CardTitle className="flex items-center gap-2 text-base">
            <ShieldCheck className="h-4 w-4 text-emerald-600" />
            Signed 8-File CA Export Pack ({fyLabel})
          </CardTitle>
          <CardDescription>
            Every archive includes SHA-256 digests and an Ed25519 signature — zero raw PANs inside.
          </CardDescription>
        </div>
        <div className="flex items-center gap-2">
          <Badge variant={snapshotState === "LOCKED" ? "success" : "secondary"}>
            {snapshotState}
          </Badge>
          <a
            href={taxExportPackUrl(fyLabel, entityCode)}
            className="inline-flex items-center gap-1.5 rounded bg-primary px-3 py-1.5 text-xs font-medium text-primary-foreground hover:opacity-90"
          >
            <Download className="h-3.5 w-3.5" /> Download Full ZIP
          </a>
        </div>
      </CardHeader>
      <CardContent className="space-y-4">
        {lastManifestSha256 && (
          <div className="flex items-center justify-between gap-2 rounded border bg-muted/40 px-3 py-2 text-xs">
            <span className="truncate font-mono">SHA-256: {lastManifestSha256}</span>
            <Button size="sm" variant="ghost" className="h-7 px-2" onClick={handleCopyDigest}>
              <Copy className="h-3.5 w-3.5" />
            </Button>
          </div>
        )}

        <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-4">
          {CA_PACK_FILES.map((f) => (
            <a
              key={f.name}
              href={taxExportPackUrl(fyLabel, entityCode, f.name)}
              className="flex items-center justify-between gap-2 rounded border px-3 py-2 text-xs hover:bg-muted/60"
            >
              <div className="min-w-0">
                <p className="truncate font-medium">{f.label}</p>
                <p className="truncate font-mono text-[10px] text-muted-foreground">{f.name}</p>
              </div>
              <Download className="h-3.5 w-3.5 shrink-0 text-muted-foreground" />
            </a>
          ))}
        </div>

        {snapshots.length > 0 && (
          <div className="space-y-1 border-t pt-3">
            <p className="text-xs font-semibold">Snapshot Revision History</p>
            <div className="space-y-1.5">
              {snapshots.map((s) => (
                <div
                  key={s.snapshot_id}
                  className="flex flex-wrap items-center justify-between gap-2 rounded border px-3 py-1.5 text-xs"
                >
                  <div className="flex items-center gap-2">
                    <span className="font-mono font-semibold">v{s.version_num}</span>
                    <Badge variant={s.state === "LOCKED" ? "success" : "secondary"}>
                      {s.state === "SUPERSEDED_BY_AMENDMENT" ? "Superseded" : s.state}
                    </Badge>
                    {s.itr_ack_number && (
                      <span className="font-mono text-[11px] text-muted-foreground">
                        ITR Ack: {s.itr_ack_number}
                      </span>
                    )}
                  </div>
                  <span className="font-mono text-[10px] text-muted-foreground">
                    {s.export_manifest_sha256.slice(0, 16)}… · {s.locked_at_utc.slice(0, 19)}Z
                  </span>
                </div>
              ))}
            </div>
          </div>
        )}
      </CardContent>
    </Card>
  );
}
