import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { classifyDiskTone, JobsPipeline } from "./JobsPipeline";
import type {
  CircularImpactReportDto,
  HostStorageStatusDto,
  JobDlqItemDto,
} from "@/lib/api";

const INTERNAL_SPEC_CODE_RE = /\bC(?:0[1-9]|1[0-9]|2[0-3])\b/;

describe("JobsPipeline view", () => {
  it("classifies disk thresholds matching 20% amber and 15% crimson guards", () => {
    expect(classifyDiskTone(6_420)).toBe("healthy");
    expect(classifyDiskTone(1_950)).toBe("amber");
    expect(classifyDiskTone(1_499)).toBe("crimson");
  });

  it("renders circular radar, pre-market task graph, DLQ replay, NVMe gauge, and zero jargon", () => {
    const circulars: CircularImpactReportDto[] = [
      {
        exchange: "NSE",
        segment: "FNO",
        underlying: "NIFTY",
        effective_from_ns: 1_798_761_600_000_000_000,
        milestone: "T-3d",
        old_lot_size: 75,
        new_lot_size: 65,
        lot_delta_bps: -1_333,
        requires_governance_regate: true,
        source_ref: "NSE/FAOP/64910",
      },
    ];
    const dlq: JobDlqItemDto[] = [
      {
        dlq_id: "01960000-0000-7000-8000-000000000201",
        job_name: "Historical MCX Gap Refill",
        lane: 2,
        edge_policy: "DEGRADED_CONTINUE",
        error_summary: "Broker session required manual sign-in",
        progress_pct: 65,
        failed_at: "2026-12-30T08:15:00Z",
        replayed: false,
        retries_today: 1,
        max_retries: 3,
        risk_to_open_trades: "NONE",
        plain_explainer: "Re-authenticate broker session to resume backfill.",
        last_attempt_ist: "08:15:00 IST",
        last_checkpoint_summary: "MCX GoldM 65% synced",
      },
    ];
    const storage: HostStorageStatusDto = {
      host_profile: "Single Host (Apple Silicon)",
      nvme_total_bytes: 512_000_000_000,
      nvme_free_bytes: 71_680_000_000,
      nvme_free_pct_bps: 1_400,
      amber_threshold_pct_bps: 2_000,
      crimson_threshold_pct_bps: 1_500,
      status: "CRITICAL",
      ram_gb: 24,
      cpu_cores: 10,
      compute_backend: "Metal + AMX",
      on_battery: false,
      is_fanless: false,
      lane3_paused_on_battery: false,
      bronze_retention_days: 30,
      search_cache_cap_gib: 4,
      active_disk_cap_gb: 45,
      used_lakehouse_bytes: 18_500_000_000,
      monitoring_used_bytes: 1_200_000_000,
      monitoring_cap_bytes: 8_000_000_000,
      usb_backup_connected: true,
      usb_backup_last_copy_days_ago: 1,
      pinned_snapshot_count: 2,
    };

    const html = renderToStaticMarkup(
      <JobsPipeline
        initialCirculars={circulars}
        initialDlq={dlq}
        initialStorage={storage}
      />,
    );
    expect(html).toContain("Daily Tasks &amp; Storage");
    expect(html).toContain("Requires Strategy Re-Check");
    expect(html).toContain("T-3d");
    expect(html).toContain("Lot size 75 → 65");
    expect(html).toContain("Hard Block");
    expect(html).toContain("Continue Degraded");
    expect(html).toContain("Replay Task");
    expect(html).toContain("14.00% Free");
    expect(html).toContain('data-disk-tone="crimson"');
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
  });
});
