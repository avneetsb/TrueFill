import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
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

const FORBIDDEN_JARGON_RE =
  /\b(C01|C17|C19|C20|C25|C27|RACE-|ARCH-|TFWL|OpenBao|Valkey|NATS|m0021|Buy Call|Sell Call|Place Order)\b/i;

const noop = async () => undefined;

describe("This Machine & Backup UI (Paper 14.1–14.10)", () => {
  it("renders circular resource gauges with zero forbidden jargon", () => {
    const html = renderToStaticMarkup(
      <ResourceGaugesSvg
        cpuPct={22}
        cpuCores={16}
        ramPct={32}
        usedRamTenthsGb={410}
        totalRamGb={128}
        diskUsedPct={30}
        freeDiskGb={1400}
        totalDiskGb={2000}
        computeModeLabel="Apple Silicon Metal"
      />,
    );
    expect(html).toContain("Processor");
    expect(html).toContain("Memory");
    expect(html).toContain("Local Disk");
    expect(html).toContain("128 GB");
    expect(html).not.toMatch(FORBIDDEN_JARGON_RE);
  });

  it("renders warnings table and 6-Digit Phone Code label on safe takeover", () => {
    const html = renderToStaticMarkup(
      <MachineWarningsPanel
        warnings={[
          {
            id: "usb_unplugged",
            tone: "warn",
            condition: "USB Vault Unplugged",
            status_label: "Monitoring",
            safety_behavior: "Nightly backup skips safely and sends a reminder.",
            active: true,
            observed_at: "2027-01-02T00:00:00Z",
          },
        ]}
        sessionLock={{
          lock_state: "ACTIVE",
          lock_epoch: 2,
          holder_host_id: "host-abc",
          conflict_detected: true,
          conflict_holder: "laptop-old",
          last_seen_at: "2027-01-02T00:00:00Z",
        }}
        onTakeover={noop}
      />,
    );
    expect(html).toContain("Edge &amp; Backup Alerts");
    expect(html).toContain("6-Digit Phone Code (Authenticator App)");
    expect(html).toContain("Epoch #2");
    expect(html).not.toMatch(FORBIDDEN_JARGON_RE);
  });

  it("renders loading skeleton, first-time wizard, and checksum mismatch error states", () => {
    const skeleton = renderToStaticMarkup(<MachineLoadingSkeleton />);
    const wizard = renderToStaticMarkup(
      <MachineFirstTimeWizard onDetectHost={noop} onOpenExportModal={vi.fn()} />,
    );
    const mismatch = renderToStaticMarkup(
      <ChecksumMismatchAlert
        message="Checksum mismatch detected on backup bundle."
        onRetryVerify={noop}
      />,
    );

    expect(skeleton).toContain("Checking processor, memory, storage");
    expect(wizard).toContain("First-Time Machine Setup");
    expect(mismatch).toContain("Backup Verification Failed");
    expect(skeleton + wizard + mismatch).not.toMatch(FORBIDDEN_JARGON_RE);
  });

  it("renders Backup Vault 4-pillar summary, modals, drawer, and transfer progress SVG", () => {
    const vault = renderToStaticMarkup(
      <BackupVaultAndDrillsPanel
        storage={{
          profiles: [],
          usb_vault: {
            mounted: true,
            label: "TrueFill USB Vault",
            vault_path: "/data/usb_vault",
            encryption_label: "AES-256 Encrypted",
            last_verified_ok: true,
            bundle_count: 3,
            total_size_mb: 128,
          },
          cloud_remotes: [
            {
              remote_id: "gdrive_archive",
              display_name: "Google Drive (Optional)",
              enabled: true,
              encrypted: true,
              status: "CONNECTED",
              stored_files: 14,
              stored_size_mb: 95,
              safe_to_disconnect: true,
            },
          ],
          nightly_sync_schedule_ist: "Nightly 02:00 IST",
          sunday_drill_schedule_ist: "Sunday 03:30 IST",
          bandwidth_cap_label: "10 MB/s max",
        }}
        drills={{
          drills: [],
          last_passed_at: "2027-01-01T22:00:00Z",
          total_passed: 4,
          total_failed: 0,
        }}
        onOpenExportModal={vi.fn()}
        onVerifyVault={noop}
        onOpenDrillDrawer={vi.fn()}
        onOpenMigrateModal={vi.fn()}
      />,
    );
    const exportModal = renderToStaticMarkup(
      <PortableExportModal open busy={false} onClose={vi.fn()} onExport={noop} />,
    );
    const migrateModal = renderToStaticMarkup(
      <MigrateOffCloudModal
        open
        remoteName="Google Drive (Optional)"
        busy={false}
        onClose={vi.fn()}
        onConfirm={noop}
      />,
    );
    const drawer = renderToStaticMarkup(
      <RestoreDrillDrawer
        open
        busy={false}
        drills={[
          {
            drill_id: "d-1",
            executed_at: "2027-01-01T22:00:00Z",
            trigger: "SUNDAY_CRON",
            outcome: "PASSED",
            files_restored: 24,
            duration_ms: 420,
            blake3_verified: true,
            summary: "All backup files verified cleanly.",
          },
        ]}
        onClose={vi.fn()}
        onRunDrill={noop}
      />,
    );
    const progress = renderToStaticMarkup(
      <TransferProgressSvg
        stages={[
          { stage: "Snapshot", status: "DONE", progress_pct: 100, throughput_mb_s: 120, detail: "Packed" },
          { stage: "Encrypt", status: "DONE", progress_pct: 100, throughput_mb_s: 88, detail: "AES-256" },
        ]}
      />,
    );

    expect(vault).toContain("Encrypted Backup Vault");
    expect(vault).toContain("Sunday Restore Drill");
    expect(exportModal).toContain("Create Encrypted USB Backup");
    expect(migrateModal).toContain("Copy Off Google Drive (Optional)");
    expect(drawer).toContain("Restore Drill History");
    expect(progress).toContain("Transfer Progress &amp; Speed");
    expect(vault + exportModal + migrateModal + drawer + progress).not.toMatch(FORBIDDEN_JARGON_RE);
  });

  it("renders read-only 20-drill resilience scorecard and parity self-test panel", () => {
    const html = renderToStaticMarkup(
      <ChaosAndParityPanel
        scorecards={{
          read_only: true,
          total_drills: 20,
          passed_drills: 20,
          rows: Array.from({ length: 20 }, (_, i) => ({
            drill_id: `D${String(i + 1).padStart(2, "0")}`,
            title: `Safety Drill ${i + 1}`,
            category: "Resilience",
            severity: "P0",
            status: "PASSED",
            last_run_at: "2027-01-01T00:00:00Z",
            recovery_ms: 120,
            invariant_verified: "Fail-closed guard verified",
          })),
        }}
        lastParity={{
          run_id: "r-1",
          recorded_at: "2027-01-02T00:00:00Z",
          service_name: "api-gateway",
          chip_id: "macos-arm64",
          backend_active: "METAL",
          black76_max_rel_err: 1e-6,
          indicator_max_rel_err: 1e-6,
          bootstrap_ks_pvalue: 0.5,
          amx_cov_max_abs_err: 1e-13,
          infer_max_abs_err: 1e-5,
          unaligned_copy_total: 0,
          passed: true,
          black76_opts_per_sec: 450000,
          parquet_scan_ms: 180,
          kernel_tick_p99_us: 18,
          ssd_write_mb_per_sec: 900,
          memory_free_gb: 90,
          total_memory_gb: 128,
          pack_speed_ticks_per_sec: 1200000,
          backup_drive_status: "Verified",
          backup_last_verified_days_ago: 1,
          duration_ms: 140,
        }}
        onRunSelfTest={noop}
      />,
    );
    expect(html).toContain("20-Drill Resilience Scorecard (Read-Only)");
    expect(html).toContain("20 / 20 Passed");
    expect(html).toContain("All 5 Passed");
    expect(html).not.toMatch(FORBIDDEN_JARGON_RE);
  });
});
