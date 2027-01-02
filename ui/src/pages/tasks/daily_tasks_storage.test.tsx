import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { DailyTasksStoragePage } from "./DailyTasksStoragePage";
import {
  LiveLogSlideOverDrawer,
  ProgressRingSvg,
  RuleReviewModal,
  StorageCleanupPreviewModal,
  TaskDetailRetryModal,
} from "./DailyTasksModals";
import type {
  AutonomousRulesLedgerRespDto,
  DagRunGraphDto,
  DailyChecklistResponseDto,
  DailyHostStorageStatusDto,
  DailyStorageTieringDto,
  DailyTasksDlqItemDto,
} from "@/lib/api";

const INTERNAL_JARGON_RE =
  /\b(?:C(?:0[1-9]|1[0-9]|2[0-7])|RACE-\d+|ARCH-\d+|TFWL|BLAKE3|CompactL5|Float16|Valkey|NATS|m0010)\b/;
const MANUAL_TRADE_RE = /\b(?:Buy Call|Sell Call|Place Order)\b/i;

const sampleStorage: DailyHostStorageStatusDto = {
  host_profile: "MacBook Pro M4",
  nvme_total_bytes: 512_000_000_000,
  nvme_free_bytes: 320_000_000_000,
  nvme_free_pct_bps: 6_250,
  amber_threshold_pct_bps: 2_000,
  crimson_threshold_pct_bps: 1_500,
  status: "HEALTHY",
  ram_gb: 32,
  cpu_cores: 10,
  compute_backend: "Metal",
  on_battery: false,
  is_fanless: false,
  lane3_paused_on_battery: false,
  bronze_retention_days: 14,
  search_cache_cap_gib: 20,
  active_disk_cap_gb: 45,
  used_lakehouse_bytes: 14_200_000_000,
  monitoring_used_bytes: 4_100_000_000,
  monitoring_cap_bytes: 10_000_000_000,
  usb_backup_connected: true,
  usb_backup_last_copy_days_ago: 1,
  pinned_snapshot_count: 1,
};

const sampleTiering: DailyStorageTieringDto = {
  outer_wing_aging_days: 180,
  retained_l5_atm_offset: 10,
  deep_cold_zstd19_days: 365,
  total_annual_projected_bytes: 14_800_000_000,
  target_annual_bytes: 15_000_000_000,
  pg_metadata_bytes: 1_200_000_000,
  pg_metadata_target_bytes: 2_000_000_000,
  uncompressed_raw_annual_bytes: 266_000_000_000,
  compression_ratio_x: 18,
  five_year_bootstrap_bytes: 28_900_000_000,
  active_cap_bytes: 45_000_000_000,
  rules_corpus_bytes: 14_200_000,
  tax_records_bytes: 850_000_000,
  bronze_retention_days: 14,
  search_cache_cap_gib: 20,
  ssd_256gb_years: 10,
  ssd_512gb_years: 22,
  monitoring_used_bytes: 4_100_000_000,
  monitoring_cap_bytes: 10_000_000_000,
  per_symbol_groups: [
    {
      symbol_group: "NIFTY & BANKNIFTY",
      broker_label: "Dhan",
      price_history_bytes: 6_200_000_000,
      summaries_bytes: 400_000_000,
      annual_total_bytes: 6_600_000_000,
      aging_policy: "Outer strikes aged after 180d",
    },
  ],
  buckets: [
    {
      tier_name: "Recent Market Data",
      compression: "Fast",
      retention_policy: "14d",
      bytes_used: 4_200_000_000,
      tax_protected: false,
    },
    {
      tier_name: "Tax Ledger",
      compression: "Locked",
      retention_policy: "Permanent",
      bytes_used: 850_000_000,
      tax_protected: true,
    },
  ],
};

const sampleChecklist: DailyChecklistResponseDto = {
  trading_date_ist: "2027-01-02",
  done_count: 16,
  total_count: 16,
  scheduled_count: 0,
  failed_count: 0,
  stuck_count: 0,
  compression_ratio_x: 18,
  runner: {
    connected: true,
    last_heartbeat_age_secs: 2,
    overnight_cutoff_ist: "08:40 IST",
    active_workers: 4,
  },
  gantt_bands: [
    {
      band_id: "premarket",
      label: "Pre-Market Sync",
      start_minute_ist: 510,
      end_minute_ist: 535,
      window_label: "08:30–08:55",
      status: "COMPLETED",
    },
  ],
  streak_7d: [
    { day_label: "Mon", done_count: 16, total_count: 16 },
    { day_label: "Tue", done_count: 16, total_count: 16 },
  ],
  tasks: [
    {
      task_id: "01960000-0000-7000-8000-000000000001",
      task_number: "01",
      job_kind: "rules_sync",
      name: "Exchange Rule & Calendar Sync",
      lane: 1,
      schedule_ist: "07:30 IST",
      status: "COMPLETED",
      progress_pct: 100,
      duration_ms: 1200,
      last_run_ist: "07:30:01 IST",
      space_saved_label: "—",
      retry_count: 0,
      max_retries: 3,
      risk_to_open_trades: "None",
      plain_explainer: "Checks official exchange calendars and contract rules before market open.",
      checkpoint_label: "All exchanges verified",
      lease_token: 1,
      pause_requested: false,
    },
  ],
};

describe("DailyTasksStoragePage (Paper 06.1–06.9)", () => {
  it("renders overview, all-done streak, compression, and zero jargon or manual trade buttons", () => {
    const html = renderToStaticMarkup(
      <DailyTasksStoragePage
        initialChecklist={sampleChecklist}
        initialStorage={sampleStorage}
        initialTiering={sampleTiering}
        initialPins={[
          {
            pin_id: "pin-1",
            label: "Budget Week",
            scope: "NIFTY",
            protected_bytes: 500_000_000,
            created_at_ist: "2027-01-01",
          },
        ]}
      />,
    );
    expect(html).toContain("Daily Tasks &amp; Storage");
    expect(html).toContain("All 16 daily tasks finished cleanly");
    expect(html).toContain("Budget Week");
    expect(html).not.toMatch(INTERNAL_JARGON_RE);
    expect(html).not.toMatch(MANUAL_TRADE_RE);
  });

  it("renders runner disconnected and USB unplugged warning states (06.3)", () => {
    const html = renderToStaticMarkup(
      <DailyTasksStoragePage
        initialChecklist={{
          ...sampleChecklist,
          done_count: 10,
          runner: { ...sampleChecklist.runner, connected: false, last_heartbeat_age_secs: 95 },
        }}
        initialStorage={{ ...sampleStorage, usb_backup_connected: false, on_battery: true }}
        initialTiering={sampleTiering}
      />,
    );
    expect(html).toContain("Reconnect Runner");
    expect(html).toContain("External USB backup drive is unplugged");
    expect(html).toContain("Running on battery");
    expect(html).not.toMatch(INTERNAL_JARGON_RE);
  });

  it("renders rules ledger tab with CORPUS badge and approval controls (06.5)", () => {
    const ledger: AutonomousRulesLedgerRespDto = {
      total_watchers: 18,
      extra_feeds_count: 2,
      poll_cadence_ist: "07:30 & 18:30 IST",
      rules_corpus_bytes: 14_200_000,
      historical_span_label: "2021–2026+",
      staged_review_count: 1,
      entries: [
        {
          entry_id: "bse-1",
          effective_date_ist: "2026-10-30",
          exchange: "BSE",
          source_watcher: "BSE_WATCHER",
          category: "LOT_SIZE",
          title: "SENSEX Lot Size Revision",
          detail: "20 → 25",
          diff_sha256_hex: "abcdef1234567890",
          review_state: "STAGED_REVIEW",
        },
      ],
    };
    const html = renderToStaticMarkup(
      <DailyTasksStoragePage
        initialTab="rules"
        initialChecklist={sampleChecklist}
        initialStorage={sampleStorage}
        initialLedger={ledger}
      />,
    );
    expect(html).toContain("RULES CORPUS");
    expect(html).toContain("SENSEX Lot Size Revision");
    expect(html).toContain("Approve");
    expect(html).not.toMatch(INTERNAL_JARGON_RE);
  });

  it("renders history/DAG tab and live log/speed tab (06.6, 06.7)", () => {
    const dag: DagRunGraphDto = {
      dag_run_id: "dag-1",
      dag_name: "Pre-Market Readiness",
      state: "RUNNING",
      trigger_ist: "07:30 IST",
      warnings: [],
      nodes: [
        {
          node_key: "rules",
          label: "Rules Sync",
          job_kind: "rules_sync",
          lane: 1,
          status: "COMPLETED",
          progress_pct: 100,
          duration_ms: 500,
          checkpoint_label: "Done",
        },
      ],
      edges: [],
    };
    const histHtml = renderToStaticMarkup(
      <DailyTasksStoragePage
        initialTab="history"
        initialChecklist={sampleChecklist}
        initialStorage={sampleStorage}
        initialDag={dag}
        initialHistory={{
          stuck_count: 0,
          failed_count: 0,
          overnight_cutoff_ist: "08:40 IST",
          runs: [],
        }}
      />,
    );
    expect(histHtml).toContain("Cancel Active DAG");
    expect(histHtml).toContain("Safe overnight cutoff at 08:40 IST");

    const logHtml = renderToStaticMarkup(
      <DailyTasksStoragePage
        initialTab="logs"
        initialChecklist={sampleChecklist}
        initialStorage={sampleStorage}
        initialLogs={{
          job_id: "j-1",
          job_name: "Compression Job",
          status: "RUNNING",
          checkpoint_summary: "Partition 4/10",
          egress_note: "Allowlist enforced",
          lines: [{ ts_ist: "16:10:00", level: "INFO", message: "Compressed 1.2 GB" }],
        }}
      />,
    );
    expect(logHtml).toContain("Hardware Speed");
    expect(logHtml).toContain("Compressed 1.2 GB");
  });

  it("renders modals, slide-over drawer, and tablet/mobile viewport hints (06.4, 06.8, 06.9)", () => {
    const dlqItem: DailyTasksDlqItemDto = {
      dlq_id: "d-1",
      job_name: "MCX Gap Refill",
      lane: 2,
      edge_policy: "DEGRADED_CONTINUE",
      error_summary: "Session expired",
      progress_pct: 50,
      failed_at: "2027-01-02T03:00:00Z",
      replayed: false,
      retries_today: 1,
      max_retries: 3,
      risk_to_open_trades: "None",
      plain_explainer: "Safe to retry.",
      last_attempt_ist: "08:30 IST",
      last_checkpoint_summary: "50% saved",
    };

    const modalHtml = renderToStaticMarkup(
      <div>
        <ProgressRingSvg pct={75} />
        <TaskDetailRetryModal open item={dlqItem} onClose={() => {}} onRetry={() => {}} />
        <StorageCleanupPreviewModal
          open
          preview={{
            total_reclaimable_bytes: 2_000_000_000,
            tax_protected_bytes_removed: 0,
            active_universe_bytes_removed: 0,
            pinned_snapshot_count: 1,
            items: [
              {
                item_key: "tax",
                label: "Tax Ledger",
                bytes: 850_000_000,
                disposition: "KEEP",
                protected: true,
                note: "Locked permanently",
              },
            ],
          }}
          onClose={() => {}}
          onExecute={() => {}}
        />
        <RuleReviewModal
          open
          mode="approve"
          entry={{
            entry_id: "e-1",
            effective_date_ist: "2026-10-30",
            exchange: "BSE",
            source_watcher: "BSE",
            category: "LOT_SIZE",
            title: "Lot change",
            detail: "20 -> 25",
            diff_sha256_hex: "deadbeef",
            review_state: "STAGED_REVIEW",
          }}
          onClose={() => {}}
          onApprove={() => {}}
          onReject={() => {}}
        />
        <LiveLogSlideOverDrawer
          open
          logs={null}
          levelFilter="ALL"
          onLevelFilterChange={() => {}}
          onRefresh={() => {}}
          onClose={() => {}}
        />
      </div>,
    );
    expect(modalHtml).toContain("PROTECTED");
    expect(modalHtml).toContain("Retry Now (Safe)");
    expect(modalHtml).toContain("Enter 6-Digit Phone Code");
    expect(modalHtml).toContain("Live task log drawer");

    const mobileHtml = renderToStaticMarkup(
      <DailyTasksStoragePage viewportHint="mobile" initialStorage={sampleStorage} />,
    );
    expect(mobileHtml).toContain('data-viewport-hint="mobile"');

    const tabletHtml = renderToStaticMarkup(
      <DailyTasksStoragePage viewportHint="tablet" initialStorage={sampleStorage} />,
    );
    expect(tabletHtml).toContain('data-viewport-hint="tablet"');
  });
});
