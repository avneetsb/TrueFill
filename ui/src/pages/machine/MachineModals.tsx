import { useState } from "react";
import { CheckCircle2, CloudOff, Download, HardDriveUpload, History, X } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import type { RestoreDrillRecordDto, TransferStageDto } from "@/lib/api";

export function TransferProgressSvg({ stages }: { stages: TransferStageDto[] }) {
  if (stages.length === 0) return null;
  const maxRate = Math.max(10, ...stages.map((s) => s.throughput_mb_s || 0));

  return (
    <Card className="border-primary/30 bg-muted/20" data-testid="transfer-progress-panel">
      <CardHeader className="pb-2">
        <CardTitle className="text-sm">Transfer Progress &amp; Speed</CardTitle>
      </CardHeader>
      <CardContent className="space-y-3">
        <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-4">
          {stages.map((st, idx) => (
            <div key={st.stage} className="rounded-md border bg-background p-2.5 text-xs">
              <div className="flex items-center justify-between gap-2">
                <span className="font-medium">
                  {idx + 1}. {st.stage}
                </span>
                <Badge variant={st.status === "DONE" ? "default" : "secondary"}>{st.progress_pct}%</Badge>
              </div>
              <div className="mt-1.5 h-1.5 w-full overflow-hidden rounded bg-muted">
                <div
                  className="h-full bg-emerald-500 transition-all"
                  style={{ width: `${Math.max(0, Math.min(100, st.progress_pct))}%` }}
                />
              </div>
              <p className="mt-1 text-[11px] text-muted-foreground">{st.detail}</p>
            </div>
          ))}
        </div>
        <svg viewBox="0 0 360 72" className="h-16 w-full rounded border bg-background p-1" role="img" aria-label="Transfer throughput chart">
          {stages.map((st, i) => {
            const x = 16 + i * 86;
            const barH = Math.max(6, Math.round(((st.throughput_mb_s || 1) / maxRate) * 44));
            const y = 52 - barH;
            return (
              <g key={st.stage}>
                <rect x={x} y={y} width={54} height={barH} rx={4} fill="#10b981" fillOpacity="0.82" />
                <text x={x + 27} y={66} textAnchor="middle" fontSize="9" fill="currentColor" opacity="0.7">
                  {st.throughput_mb_s} MB/s
                </text>
              </g>
            );
          })}
        </svg>
      </CardContent>
    </Card>
  );
}

export function PortableExportModal({
  open,
  busy,
  onClose,
  onExport,
}: {
  open: boolean;
  busy: boolean;
  onClose: () => void;
  onExport: (passphrase: string, label: string, totpCode: string) => Promise<void>;
}) {
  const [passphrase, setPassphrase] = useState("");
  const [label, setLabel] = useState("Weekly USB Backup");
  const [totpCode, setTotpCode] = useState("");
  const [err, setErr] = useState<string | null>(null);

  if (!open) return null;

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setErr(null);
    if (passphrase.length < 12) {
      setErr("Passphrase must be at least 12 characters.");
      return;
    }
    if (!/^\d{6}$/.test(totpCode.trim())) {
      setErr("Enter a valid 6-Digit Phone Code (Authenticator App).");
      return;
    }
    await onExport(passphrase, label.trim() || "Portable Backup", totpCode.trim());
    setPassphrase("");
    setTotpCode("");
    onClose();
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4" role="dialog" aria-modal="true" aria-label="Create Encrypted USB Backup">
      <Card className="w-full max-w-md">
        <CardHeader className="flex flex-row items-start justify-between">
          <div>
            <CardTitle className="flex items-center gap-2 text-base">
              <HardDriveUpload className="h-4 w-4 text-primary" />
              Create Encrypted USB Backup
            </CardTitle>
            <CardDescription>Bundles history, audit logs, and encrypted settings onto your drive.</CardDescription>
          </div>
          <Button type="button" variant="ghost" size="icon" onClick={onClose} aria-label="Close modal">
            <X className="h-4 w-4" />
          </Button>
        </CardHeader>
        <CardContent>
          <form onSubmit={(e) => void submit(e)} className="space-y-3">
            <div className="space-y-1.5">
              <Label htmlFor="export-label">Backup Label</Label>
              <Input id="export-label" value={label} onChange={(e) => setLabel(e.target.value)} />
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="export-pass">Encryption Passphrase (min 12 chars)</Label>
              <Input
                id="export-pass"
                type="password"
                autoComplete="new-password"
                value={passphrase}
                onChange={(e) => setPassphrase(e.target.value)}
              />
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="export-totp">6-Digit Phone Code (Authenticator App)</Label>
              <Input
                id="export-totp"
                inputMode="numeric"
                maxLength={6}
                value={totpCode}
                onChange={(e) => setTotpCode(e.target.value.replace(/\D/g, ""))}
              />
            </div>
            {err && <p className="text-xs text-destructive">{err}</p>}
            <div className="flex justify-end gap-2 pt-2">
              <Button type="button" variant="outline" onClick={onClose}>
                Cancel
              </Button>
              <Button type="submit" disabled={busy}>
                <Download className="h-4 w-4" />
                Create Encrypted Bundle
              </Button>
            </div>
          </form>
        </CardContent>
      </Card>
    </div>
  );
}

export function MigrateOffCloudModal({
  open,
  remoteName,
  busy,
  onClose,
  onConfirm,
}: {
  open: boolean;
  remoteName: string;
  busy: boolean;
  onClose: () => void;
  onConfirm: (destinationLabel: string, disconnect: boolean, totpCode: string) => Promise<void>;
}) {
  const [destination, setDestination] = useState("Local Encrypted USB Vault");
  const [disconnect, setDisconnect] = useState(true);
  const [totpCode, setTotpCode] = useState("");
  const [err, setErr] = useState<string | null>(null);

  if (!open) return null;

  const submit = async (e: React.FormEvent) => {
    e.preventDefault();
    setErr(null);
    if (!/^\d{6}$/.test(totpCode.trim())) {
      setErr("Enter a valid 6-Digit Phone Code (Authenticator App).");
      return;
    }
    await onConfirm(destination.trim() || "Local Encrypted USB Vault", disconnect, totpCode.trim());
    setTotpCode("");
    onClose();
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4" role="dialog" aria-modal="true" aria-label="Move Off Optional Cloud">
      <Card className="w-full max-w-md">
        <CardHeader className="flex flex-row items-start justify-between">
          <div>
            <CardTitle className="flex items-center gap-2 text-base">
              <CloudOff className="h-4 w-4 text-amber-500" />
              Copy Off {remoteName} &amp; Disconnect
            </CardTitle>
            <CardDescription>Verifies every file checksum before disconnecting optional cloud storage.</CardDescription>
          </div>
          <Button type="button" variant="ghost" size="icon" onClick={onClose} aria-label="Close modal">
            <X className="h-4 w-4" />
          </Button>
        </CardHeader>
        <CardContent>
          <form onSubmit={(e) => void submit(e)} className="space-y-3">
            <div className="space-y-1.5">
              <Label htmlFor="migrate-dest">Destination Vault</Label>
              <Input id="migrate-dest" value={destination} onChange={(e) => setDestination(e.target.value)} />
            </div>
            <label className="flex items-center gap-2 text-xs">
              <input type="checkbox" checked={disconnect} onChange={(e) => setDisconnect(e.target.checked)} />
              <span>Disconnect cloud remote only after zero-loss checksum proof passes</span>
            </label>
            <div className="space-y-1.5">
              <Label htmlFor="migrate-totp">6-Digit Phone Code (Authenticator App)</Label>
              <Input
                id="migrate-totp"
                inputMode="numeric"
                maxLength={6}
                value={totpCode}
                onChange={(e) => setTotpCode(e.target.value.replace(/\D/g, ""))}
              />
            </div>
            {err && <p className="text-xs text-destructive">{err}</p>}
            <div className="flex justify-end gap-2 pt-2">
              <Button type="button" variant="outline" onClick={onClose}>
                Cancel
              </Button>
              <Button type="submit" disabled={busy}>
                Verify &amp; Move Off Cloud
              </Button>
            </div>
          </form>
        </CardContent>
      </Card>
    </div>
  );
}

export function RestoreDrillDrawer({
  open,
  drills,
  busy,
  onClose,
  onRunDrill,
}: {
  open: boolean;
  drills: RestoreDrillRecordDto[];
  busy: boolean;
  onClose: () => void;
  onRunDrill: (simulateTamper: boolean) => Promise<void>;
}) {
  if (!open) return null;

  return (
    <div className="fixed inset-0 z-50 flex justify-end bg-black/40" role="dialog" aria-modal="true" aria-label="Restore Drill History">
      <div className="flex h-full w-full max-w-2xl flex-col border-l bg-background shadow-xl">
        <div className="flex items-center justify-between border-b p-4">
          <div className="flex items-center gap-2 font-semibold">
            <History className="h-4 w-4 text-primary" />
            <span>Restore Drill History</span>
          </div>
          <Button type="button" variant="ghost" size="icon" onClick={onClose} aria-label="Close drawer">
            <X className="h-4 w-4" />
          </Button>
        </div>
        <div className="flex flex-wrap gap-2 border-b p-4">
          <Button type="button" size="sm" disabled={busy} onClick={() => void onRunDrill(false)}>
            <CheckCircle2 className="h-4 w-4" />
            Run Restore Drill Now
          </Button>
          <Button type="button" size="sm" variant="outline" disabled={busy} onClick={() => void onRunDrill(true)}>
            Simulate Tamper Alert
          </Button>
        </div>
        <div className="flex-1 overflow-auto p-4">
          <Table>
            <TableHeader>
              <TableRow>
                <TableHead>Time</TableHead>
                <TableHead>Result</TableHead>
                <TableHead>Files</TableHead>
                <TableHead>Summary</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {drills.map((d) => (
                <TableRow key={d.drill_id}>
                  <TableCell className="font-mono text-xs whitespace-nowrap">{d.executed_at.slice(0, 19).replace("T", " ")}</TableCell>
                  <TableCell>
                    <Badge variant={d.outcome === "PASSED" ? "default" : "destructive"}>
                      {d.outcome === "PASSED" ? "Passed" : "Tamper Alert"}
                    </Badge>
                  </TableCell>
                  <TableCell className="font-mono text-xs">{d.files_restored}</TableCell>
                  <TableCell className="text-xs text-muted-foreground">{d.summary}</TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </div>
      </div>
    </div>
  );
}
