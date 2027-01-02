import type {
  CircularImpactReportDto,
  DailyHostStorageStatusDto,
  DailyTasksDlqItemDto,
  HostStorageStatusDto,
  JobDlqItemDto,
} from "@/lib/api";
import { DailyTasksStoragePage } from "@/pages/tasks/DailyTasksStoragePage";
import { classifyDiskTone } from "@/pages/tasks/StorageOverviewSection";

export { classifyDiskTone };

export interface PreMarketTaskNode {
  id: string;
  label: string;
  lane: 1 | 2 | 3;
  policy: "HARD_BLOCK" | "DEGRADED_CONTINUE";
  progressPct: number;
  status: "COMPLETED" | "RUNNING" | "PENDING";
}

export const PRE_MARKET_READINESS_NODES: PreMarketTaskNode[] = [
  {
    id: "rules_sync",
    label: "Exchange Calendar & Rule Sync (07:30 IST)",
    lane: 1,
    policy: "HARD_BLOCK",
    progressPct: 100,
    status: "COMPLETED",
  },
  {
    id: "data_readiness",
    label: "Data Coverage & Readiness Check (08:40 IST)",
    lane: 2,
    policy: "HARD_BLOCK",
    progressPct: 100,
    status: "COMPLETED",
  },
  {
    id: "risk_derive",
    label: "Pre-Market Margin & Cash Check (08:45 IST)",
    lane: 1,
    policy: "HARD_BLOCK",
    progressPct: 100,
    status: "COMPLETED",
  },
  {
    id: "cold_compaction",
    label: "Nightly Storage Compaction & Backup",
    lane: 3,
    policy: "DEGRADED_CONTINUE",
    progressPct: 85,
    status: "RUNNING",
  },
];

export interface JobsPipelineProps {
  initialCirculars?: CircularImpactReportDto[];
  initialDlq?: JobDlqItemDto[];
  initialStorage?: HostStorageStatusDto;
  onError?: (msg: string) => void;
  onNotify?: (msg: string) => void;
}

function adaptLegacyStorage(s?: HostStorageStatusDto): DailyHostStorageStatusDto | null {
  if (!s) return null;
  return {
    host_profile: s.host_profile,
    nvme_total_bytes: s.nvme_total_bytes,
    nvme_free_bytes: s.nvme_free_bytes,
    nvme_free_pct_bps: s.nvme_free_pct_bps,
    amber_threshold_pct_bps: s.amber_threshold_pct_bps,
    crimson_threshold_pct_bps: s.crimson_threshold_pct_bps,
    status: s.status,
    ram_gb: 32,
    cpu_cores: 10,
    compute_backend: "Metal",
    on_battery: false,
    is_fanless: false,
    lane3_paused_on_battery: false,
    bronze_retention_days: 14,
    search_cache_cap_gib: 20,
    active_disk_cap_gb: 45,
    used_lakehouse_bytes: 18_000_000_000,
    monitoring_used_bytes: 4_200_000_000,
    monitoring_cap_bytes: 10_000_000_000,
    usb_backup_connected: true,
    usb_backup_last_copy_days_ago: 1,
    pinned_snapshot_count: 2,
  };
}

function adaptLegacyDlq(items?: JobDlqItemDto[]): DailyTasksDlqItemDto[] | undefined {
  if (!items) return undefined;
  return items.map((d) => ({
    ...d,
    retries_today: 0,
    max_retries: 3,
    risk_to_open_trades: "None — background job only",
    plain_explainer: d.error_summary,
    last_attempt_ist: d.failed_at,
    last_checkpoint_summary: `${d.progress_pct}% complete`,
  }));
}

/**
 * View 06 wrapper preserving legacy exports while delegating to the full
 * Paper `06.1`–`06.9` `DailyTasksStoragePage`.
 */
export function JobsPipeline({
  initialCirculars,
  initialDlq,
  initialStorage,
  onError,
  onNotify,
}: JobsPipelineProps) {
  return (
    <DailyTasksStoragePage
      initialCirculars={initialCirculars}
      initialDlq={adaptLegacyDlq(initialDlq)}
      initialStorage={adaptLegacyStorage(initialStorage)}
      initialDag={
        initialDlq
          ? {
              dag_run_id: "01960000-0000-7000-8000-000000000900",
              dag_name: "Pre-Market Readiness Graph",
              state: "SUCCEEDED",
              trigger_ist: "07:30 IST",
              warnings: [],
              nodes: PRE_MARKET_READINESS_NODES.map((n) => ({
                node_key: n.id,
                label: n.label,
                job_kind: n.id,
                lane: n.lane,
                status: n.status,
                progress_pct: n.progressPct,
                duration_ms: 1000,
                checkpoint_label: `${n.progressPct}%`,
              })),
              edges: PRE_MARKET_READINESS_NODES.map((n) => ({
                parent: "rules_sync",
                child: n.id,
                failure_policy: n.policy,
              })),
            }
          : null
      }
      onError={onError}
      onNotify={onNotify}
    />
  );
}
