import { useCallback, useEffect, useState } from "react";
import { Cloud, Cpu, RefreshCw, Server } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import {
  api,
  type ChaosScorecardsListDto,
  type ComputeParityRunDto,
  type HostRuntimeProfileDto,
  type HostStorageProfilesRespDto,
  type LocalAiEngineConfigDto,
  type RestoreDrillsListDto,
  type TransferStageDto,
} from "@/lib/api";
import { LocalAiEnginePanel, type LocalAiPreset } from "@/views/LocalAiEnginePanel";
import { BackupVaultAndDrillsPanel } from "./BackupVaultAndDrillsPanel";
import { ChaosAndParityPanel } from "./ChaosAndParityPanel";
import {
  MigrateOffCloudModal,
  PortableExportModal,
  RestoreDrillDrawer,
  TransferProgressSvg,
} from "./MachineModals";
import {
  ChecksumMismatchAlert,
  MachineFirstTimeWizard,
  MachineLoadingSkeleton,
} from "./MachineStatesPanel";
import { MachineWarningsPanel } from "./MachineWarningsPanel";
import { ResourceGaugesSvg } from "./ResourceGaugesSvg";

export interface ThisMachineBackupPageProps {
  onNotify?: (msg: string) => void;
}

export function ThisMachineBackupPage({ onNotify }: ThisMachineBackupPageProps) {
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState(false);
  const [profile, setProfile] = useState<HostRuntimeProfileDto | null>(null);
  const [storage, setStorage] = useState<HostStorageProfilesRespDto | null>(null);
  const [drills, setDrills] = useState<RestoreDrillsListDto | null>(null);
  const [scorecards, setScorecards] = useState<ChaosScorecardsListDto | null>(null);
  const [lastParity, setLastParity] = useState<ComputeParityRunDto | null>(null);
  const [aiCfg, setAiCfg] = useState<LocalAiEngineConfigDto | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [checksumError, setChecksumError] = useState<string | null>(null);
  const [transferStages, setTransferStages] = useState<TransferStageDto[]>([]);
  const [exportOpen, setExportOpen] = useState(false);
  const [drillDrawerOpen, setDrillDrawerOpen] = useState(false);
  const [migrateTarget, setMigrateTarget] = useState<{ id: string; name: string } | null>(null);

  const loadAll = useCallback(async () => {
    setLoading(true);
    setErrorMsg(null);
    try {
      const [prof, stor, drl, chs, cmp, ai] = await Promise.all([
        api.getHostProfile(),
        api.getHostStorageProfiles(),
        api.listRestoreDrills(20),
        api.getChaosScorecards(),
        api.getComputeStatus().catch(() => null),
        api.getAiEngineConfig().catch(() => null),
      ]);
      setProfile(prof);
      setStorage(stor);
      setDrills(drl);
      setScorecards(chs);
      if (cmp && "last_parity_run" in cmp && cmp.last_parity_run) {
        setLastParity(cmp.last_parity_run as unknown as ComputeParityRunDto);
      }
      if (ai) setAiCfg(ai);
    } catch (e) {
      setErrorMsg(e instanceof Error ? e.message : "Could not load machine diagnostics.");
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadAll();
  }, [loadAll]);

  const handleDetectHost = async () => {
    setBusy(true);
    try {
      const next = await api.detectHostProfile();
      setProfile(next);
      onNotify?.("Machine hardware profile refreshed and auto-tuned.");
    } finally {
      setBusy(false);
    }
  };

  const handleExport = async (passphrase: string, label: string, totpCode: string) => {
    setBusy(true);
    setChecksumError(null);
    try {
      const res = await api.exportPortableBackup(
        { passphrase, label, include_lakehouse: true, include_audit_logs: true, include_vault_snapshot: true },
        totpCode,
      );
      setTransferStages(res.stages);
      onNotify?.(`Encrypted backup bundle created (${Math.round(res.size_bytes / 1024)} KB).`);
      await loadAll();
    } catch (e) {
      setChecksumError(e instanceof Error ? e.message : "Backup export failed.");
    } finally {
      setBusy(false);
    }
  };

  const handleVerifyVault = async () => {
    setBusy(true);
    setChecksumError(null);
    try {
      const res = await api.verifyVaultBackup();
      if (!res.verified) {
        setChecksumError(res.detail);
      } else {
        onNotify?.(`Backup verified (${res.files_checked} files checked, 0 mismatches).`);
      }
    } finally {
      setBusy(false);
    }
  };

  const handleRunDrill = async (simulateTamper: boolean) => {
    setBusy(true);
    setChecksumError(null);
    try {
      const rec = await api.runRestoreDrill(simulateTamper);
      if (rec.outcome !== "PASSED") {
        setChecksumError(rec.summary);
      } else {
        onNotify?.(`Restore drill passed (${rec.files_restored} files verified).`);
      }
      const next = await api.listRestoreDrills(20);
      setDrills(next);
    } finally {
      setBusy(false);
    }
  };

  const handleTakeover = async (reason: string, confirmOff: boolean, totpCode: string) => {
    setBusy(true);
    try {
      const lock = await api.takeoverHostSessionLock(
        { reason, confirm_previous_machine_off: confirmOff },
        totpCode,
      );
      setProfile((prev) => (prev ? { ...prev, session_lock: lock } : prev));
      onNotify?.(`Single-machine lock moved to Epoch #${lock.lock_epoch}.`);
    } finally {
      setBusy(false);
    }
  };

  const handleMigrateOff = async (destination: string, disconnect: boolean, totpCode: string) => {
    if (!migrateTarget) return;
    setBusy(true);
    setChecksumError(null);
    try {
      const res = await api.migrateOffCloudRemote(
        migrateTarget.id,
        { destination_label: destination, disconnect_after_verify: disconnect },
        totpCode,
      );
      setTransferStages(res.stages);
      onNotify?.(
        res.disconnected
          ? `${migrateTarget.name} verified and safely disconnected.`
          : `${res.files_copied} files copied and verified.`,
      );
      await loadAll();
    } catch (e) {
      setChecksumError(e instanceof Error ? e.message : "Cloud migration failed.");
    } finally {
      setBusy(false);
    }
  };

  const handleRunSelfTest = async () => {
    setBusy(true);
    try {
      const res = await api.runComputeSelfTest(true);
      setLastParity(res);
      onNotify?.(res.passed ? "All 5 math checks passed." : "Self-test flagged a review item.");
    } finally {
      setBusy(false);
    }
  };

  if (loading && !profile) {
    return <MachineLoadingSkeleton />;
  }

  return (
    <div className="space-y-5" data-testid="this-machine-backup-page">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div>
          <h2 className="flex items-center gap-2 text-xl font-semibold tracking-tight">
            <Server className="h-5 w-5 text-primary" />
            This Machine &amp; Backup
          </h2>
          <p className="text-sm text-muted-foreground">
            Hardware auto-tuning, encrypted USB backups, restore drills, resilience scorecards, and optional local AI.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {profile && (
            <Badge variant="outline" className="font-mono text-xs">
              {profile.hardware_label}
            </Badge>
          )}
          <Button type="button" size="sm" variant="outline" disabled={busy} onClick={() => void handleDetectHost()}>
            <RefreshCw className="h-4 w-4" />
            Re-Detect Host
          </Button>
          <Button type="button" size="sm" disabled={busy} onClick={() => setExportOpen(true)}>
            Create Encrypted Backup
          </Button>
        </div>
      </div>

      {errorMsg && (
        <ChecksumMismatchAlert message={errorMsg} onRetryVerify={loadAll} />
      )}

      {checksumError && (
        <ChecksumMismatchAlert message={checksumError} onRetryVerify={handleVerifyVault} />
      )}

      {profile && !profile.has_metal && (
        <Card className="border-sky-500/40 bg-sky-500/5" data-testid="cloud-cpu-mode-banner">
          <CardContent className="flex flex-wrap items-center justify-between gap-2 p-3 text-xs">
            <div className="flex items-center gap-2">
              <Cloud className="h-4 w-4 text-sky-500" />
              <span className="font-medium">Standard CPU Acceleration Active</span>
              <span className="text-muted-foreground">
                Cloud Linux / non-Apple host detected automatically. Portable math engines run at full accuracy.
              </span>
            </div>
            <Badge variant="secondary">{profile.compute_mode_label}</Badge>
          </CardContent>
        </Card>
      )}

      {profile?.first_time_setup_needed && (
        <MachineFirstTimeWizard
          onDetectHost={handleDetectHost}
          onOpenExportModal={() => setExportOpen(true)}
        />
      )}

      {profile && (
        <ResourceGaugesSvg
          cpuPct={profile.cpu_usage_pct}
          cpuCores={profile.cpu_cores}
          ramPct={profile.ram_usage_pct}
          usedRamTenthsGb={profile.used_ram_tenths_gb}
          totalRamGb={profile.total_ram_gb}
          diskUsedPct={profile.disk_used_pct}
          freeDiskGb={profile.free_disk_gb}
          totalDiskGb={profile.total_disk_gb}
          computeModeLabel={profile.compute_mode_label || profile.compute_backend || "Auto-Tuned"}
        />
      )}

      <TransferProgressSvg stages={transferStages} />

      <Tabs defaultValue="overview" className="space-y-4">
        <TabsList className="flex h-auto flex-wrap justify-start gap-1">
          <TabsTrigger value="overview">Overview &amp; Tiers</TabsTrigger>
          <TabsTrigger value="backups">Backups &amp; Drills</TabsTrigger>
          <TabsTrigger value="alerts">Alerts &amp; Takeover</TabsTrigger>
          <TabsTrigger value="resilience">Resilience (20 Drills)</TabsTrigger>
          <TabsTrigger value="local-ai">
            <Cpu className="mr-1 h-3.5 w-3.5" />
            Local AI Engine
          </TabsTrigger>
        </TabsList>

        <TabsContent value="overview" className="space-y-4">
          {profile && (
            <Card>
              <CardHeader>
                <CardTitle className="text-base">Automatic Storage &amp; Memory Sizing</CardTitle>
                <CardDescription>
                  TrueFill scales buffer retention and search caches to match this computer automatically.
                </CardDescription>
              </CardHeader>
              <CardContent className="space-y-3">
                {profile.auto_scale_tiers.map((t) => (
                  <div
                    key={t.tier_name}
                    className={`rounded-lg border p-3 text-xs ${t.is_active ? "border-primary bg-primary/5" : ""}`}
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div className="flex items-center gap-2">
                        <span className="font-semibold">{t.tier_name}</span>
                        {t.is_active && <Badge>Active Tier</Badge>}
                      </div>
                      <span className="font-mono text-muted-foreground">
                        {t.raw_buffer_label} · {t.cache_label}
                      </span>
                    </div>
                    <div className="mt-2 h-1.5 w-full overflow-hidden rounded bg-muted">
                      <div className="h-full bg-primary" style={{ width: `${t.bar_pct}%` }} />
                    </div>
                    <p className="mt-1.5 text-muted-foreground">{t.local_ai_note}</p>
                  </div>
                ))}
              </CardContent>
            </Card>
          )}
        </TabsContent>

        <TabsContent value="backups">
          {storage && drills && (
            <BackupVaultAndDrillsPanel
              storage={storage}
              drills={drills}
              busy={busy}
              onOpenExportModal={() => setExportOpen(true)}
              onVerifyVault={handleVerifyVault}
              onOpenDrillDrawer={() => setDrillDrawerOpen(true)}
              onOpenMigrateModal={(id, name) => setMigrateTarget({ id, name })}
            />
          )}
        </TabsContent>

        <TabsContent value="alerts">
          {profile && (
            <MachineWarningsPanel
              warnings={profile.warnings}
              sessionLock={profile.session_lock}
              busy={busy}
              onTakeover={handleTakeover}
            />
          )}
        </TabsContent>

        <TabsContent value="resilience">
          <ChaosAndParityPanel
            scorecards={scorecards}
            lastParity={lastParity}
            busy={busy}
            onRunSelfTest={handleRunSelfTest}
          />
        </TabsContent>

        <TabsContent value="local-ai">
          <LocalAiEnginePanel
            initialPreset={(aiCfg?.preset as LocalAiPreset) ?? "splash"}
            initialBaseUrl={aiCfg?.base_url ?? "http://127.0.0.1:8000/v1"}
            initialModel={aiCfg?.model ?? "mlx-community/Qwen3.6-35B-A3B-6bit"}
            initialReachable={Boolean(aiCfg?.last_probe_reachable)}
            initialLoadedModels={
              aiCfg && aiCfg.discovered_models.length > 0 ? aiCfg.discovered_models : undefined
            }
            onProbe={async (preset, baseUrl) => {
              const res = await api.probeAiEngine(preset, baseUrl);
              return {
                reachable: res.reachable,
                latency_ms: res.latency_ms,
                loaded_models: res.loaded_models,
                detail: res.detail,
              };
            }}
            onSave={async (cfg) => {
              const saved = await api.updateAiEngineConfig(cfg);
              setAiCfg(saved);
            }}
            onNotify={onNotify}
          />
        </TabsContent>
      </Tabs>

      <PortableExportModal
        open={exportOpen}
        busy={busy}
        onClose={() => setExportOpen(false)}
        onExport={handleExport}
      />

      <MigrateOffCloudModal
        open={Boolean(migrateTarget)}
        remoteName={migrateTarget?.name ?? "Cloud Remote"}
        busy={busy}
        onClose={() => setMigrateTarget(null)}
        onConfirm={handleMigrateOff}
      />

      <RestoreDrillDrawer
        open={drillDrawerOpen}
        drills={drills?.drills ?? []}
        busy={busy}
        onClose={() => setDrillDrawerOpen(false)}
        onRunDrill={handleRunDrill}
      />
    </div>
  );
}
