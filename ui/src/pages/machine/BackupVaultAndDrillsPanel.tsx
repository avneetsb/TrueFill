import { ArchiveRestore, CloudOff, ShieldCheck, Usb } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import type { HostStorageProfilesRespDto, RestoreDrillsListDto } from "@/lib/api";

export interface BackupVaultAndDrillsPanelProps {
  storage: HostStorageProfilesRespDto;
  drills: RestoreDrillsListDto;
  busy?: boolean;
  onOpenExportModal: () => void;
  onVerifyVault: () => Promise<void>;
  onOpenDrillDrawer: () => void;
  onOpenMigrateModal: (remoteId: string, remoteName: string) => void;
}

export function BackupVaultAndDrillsPanel({
  storage,
  drills,
  busy = false,
  onOpenExportModal,
  onVerifyVault,
  onOpenDrillDrawer,
  onOpenMigrateModal,
}: BackupVaultAndDrillsPanelProps) {
  const { usb_vault: usb } = storage;

  return (
    <div className="space-y-4">
      <div className="grid gap-3 md:grid-cols-2 lg:grid-cols-4">
        <Card>
          <CardHeader className="pb-2">
            <CardTitle className="flex items-center gap-2 text-sm">
              <Usb className="h-4 w-4 text-emerald-500" />
              Encrypted Backup Vault
            </CardTitle>
            <CardDescription className="text-xs">{usb.encryption_label}</CardDescription>
          </CardHeader>
          <CardContent className="space-y-2 text-xs">
            <div className="flex items-center justify-between">
              <span className="text-muted-foreground">Status</span>
              <Badge variant={usb.mounted ? "default" : "outline"}>
                {usb.mounted ? "Connected" : "Unplugged"}
              </Badge>
            </div>
            <div className="flex items-center justify-between">
              <span className="text-muted-foreground">Bundles</span>
              <span className="font-mono">{usb.bundle_count} ({usb.total_size_mb} MB)</span>
            </div>
            <Button type="button" size="sm" className="w-full" disabled={busy} onClick={onOpenExportModal}>
              Create Encrypted USB Backup
            </Button>
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-2">
            <CardTitle className="flex items-center gap-2 text-sm">
              <ShieldCheck className="h-4 w-4 text-sky-500" />
              Integrity Verification
            </CardTitle>
            <CardDescription className="text-xs">{storage.nightly_sync_schedule_ist}</CardDescription>
          </CardHeader>
          <CardContent className="space-y-2 text-xs">
            <div className="flex items-center justify-between">
              <span className="text-muted-foreground">Last Check</span>
              <Badge variant={usb.last_verified_ok ? "default" : "destructive"}>
                {usb.last_verified_ok ? "Verified" : "Check Needed"}
              </Badge>
            </div>
            <div className="flex items-center justify-between">
              <span className="text-muted-foreground">Bandwidth Cap</span>
              <span className="font-mono">{storage.bandwidth_cap_label}</span>
            </div>
            <Button type="button" size="sm" variant="outline" className="w-full" disabled={busy} onClick={() => void onVerifyVault()}>
              Verify Backup Checksums
            </Button>
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-2">
            <CardTitle className="flex items-center gap-2 text-sm">
              <ArchiveRestore className="h-4 w-4 text-emerald-500" />
              Sunday Restore Drill
            </CardTitle>
            <CardDescription className="text-xs">{storage.sunday_drill_schedule_ist}</CardDescription>
          </CardHeader>
          <CardContent className="space-y-2 text-xs">
            <div className="flex items-center justify-between">
              <span className="text-muted-foreground">Passed / Failed</span>
              <span className="font-mono">
                {drills.total_passed} / {drills.total_failed}
              </span>
            </div>
            <div className="flex items-center justify-between">
              <span className="text-muted-foreground">Last Passed</span>
              <span className="font-mono text-[11px]">
                {drills.last_passed_at ? drills.last_passed_at.slice(0, 10) : "Never"}
              </span>
            </div>
            <Button type="button" size="sm" variant="outline" className="w-full" onClick={onOpenDrillDrawer}>
              Open Restore Drill History
            </Button>
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-2">
            <CardTitle className="flex items-center gap-2 text-sm">
              <CloudOff className="h-4 w-4 text-amber-500" />
              Optional Cloud Offboarding
            </CardTitle>
            <CardDescription className="text-xs">Move data home with zero loss</CardDescription>
          </CardHeader>
          <CardContent className="space-y-2 text-xs">
            {storage.cloud_remotes.map((r) => (
              <div key={r.remote_id} className="space-y-1.5 rounded border p-2">
                <div className="flex items-center justify-between">
                  <span className="font-medium">{r.display_name}</span>
                  <Badge variant={r.enabled ? "outline" : "secondary"}>
                    {r.enabled ? "Connected" : "Disconnected"}
                  </Badge>
                </div>
                <div className="text-[11px] text-muted-foreground">
                  {r.stored_files} files · {r.stored_size_mb} MB
                </div>
                {r.enabled && (
                  <Button
                    type="button"
                    size="sm"
                    variant="outline"
                    className="w-full"
                    disabled={busy}
                    onClick={() => onOpenMigrateModal(r.remote_id, r.display_name)}
                  >
                    Copy Off &amp; Disconnect
                  </Button>
                )}
              </div>
            ))}
          </CardContent>
        </Card>
      </div>
    </div>
  );
}
