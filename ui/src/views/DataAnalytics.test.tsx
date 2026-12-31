import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { DataAnalytics, type DataAnalyticsInitialData } from "./DataAnalytics";

const INTERNAL_SPEC_CODE_RE = /\bC(?:0[1-9]|1[0-9]|2[0-3])\b/;

describe("DataAnalytics view (View 13)", () => {
  it("renders all 4 plain-English readiness stages, coverage calendar, gap backfill, storage budget, and zero jargon", () => {
    const data: DataAnalyticsInitialData = {
      readiness: {
        snapshot_hash: "snap-hash-01",
        control_plane_checks: [],
        stages: [
          {
            stage: "BACKTESTING",
            label: "Backtesting",
            verdict: "PASS",
            coverage_bps: 9_960,
            blocking_reasons: [],
            evaluated_at: "2026-12-30T03:10:00Z",
            expires_at: "2026-12-30T03:25:00Z",
          },
          {
            stage: "MODEL_TRAINING",
            label: "Model Training",
            verdict: "PASS",
            coverage_bps: 9_920,
            blocking_reasons: [],
            evaluated_at: "2026-12-30T03:10:00Z",
            expires_at: "2026-12-30T03:25:00Z",
          },
          {
            stage: "PAPER_TRADING",
            label: "Paper Trading",
            verdict: "WARN",
            coverage_bps: 9_870,
            blocking_reasons: ["1 short commodity gap queued for historical fill"],
            evaluated_at: "2026-12-30T03:10:00Z",
            expires_at: "2026-12-30T03:25:00Z",
          },
          {
            stage: "LIVE_TRADING",
            label: "Live Trading",
            verdict: "FAIL_CLOSED",
            coverage_bps: 9_870,
            blocking_reasons: ["Operator live-trading sign-off pending"],
            evaluated_at: "2026-12-30T03:10:00Z",
            expires_at: "2026-12-30T03:25:00Z",
          },
        ],
      },
      coverage: {
        window_days: 30,
        overall_coverage_bps: 9_960,
        total_symbols_tracked: 42,
        open_actionable_gaps: 1,
        footer_scan_bytes_pct_bps: 280,
        calendar_days: [
          {
            trade_date: "2026-12-30",
            coverage_bps: 10_000,
            live_real_rows: 1_902_400,
            hist_real_rows: 8_200,
            backfill_synth_rows: 0,
            bytes_compressed: 54_050_000,
          },
        ],
      },
      gaps: [
        {
          gap_id: "01960000-0000-7000-8000-000000000001",
          trade_date: "2026-12-29",
          canonical_id: "MCX:CRUDEOIL:COM:20270119:0:FUT",
          instrument_key: 555,
          gap_start_ts_ns: 1,
          gap_end_ts_ns: 2,
          gap_class: "SHORT_BROKER_DROP",
          holiday_exempt: false,
          backfill_idempotency_key: "key-1",
          status: "OPEN",
        },
      ],
      optionHealth: [
        {
          trade_date: "2026-12-30",
          underlying: "NIFTY",
          expiry_date: "2026-12-31",
          atm_pm10_expected: 42,
          atm_pm10_present: 42,
          strike_coverage_bps: 10_000,
          missing_oi_count: 0,
          crossed_book_count: 0,
          iv_solver_fail_count: 0,
        },
      ],
      feedQuality: [
        {
          trade_date: "2026-12-30",
          broker_name: "Dhan",
          segment: "F&O",
          decode_p50_us: 14,
          decode_p99_us: 48,
          reconnect_count: 0,
          seq_gap_count: 0,
          float16_sat_count: 0,
          outlier_clamp_count: 0,
        },
      ],
      storageHealth: {
        silver_bytes: 9_850_000_000,
        gold_bytes: 1_620_000_000,
        bronze_bytes: 1_940_000_000,
        pg_metadata_bytes: 48_000_000,
        total_live_annual_bytes: 13_458_000_000,
        target_annual_bytes: 14_500_000_000,
        pg_metadata_target_bytes: 100_000_000,
        host_cap_bytes: 45_000_000_000,
        nvme_free_pct_bps: 6_420,
      },
      wsLaneHealth: [
        {
          trade_date: "2026-12-30",
          broker_name: "Dhan",
          lane: "EXEC_HOT",
          drop_count: 0,
          shed_count: 0,
          failover_count: 0,
          max_failover_ms: 0,
          seq_gap_count: 0,
        },
      ],
    };

    const html = renderToStaticMarkup(<DataAnalytics initialData={data} />);
    expect(html).toContain("Data Analytics");
    expect(html).toContain("Backtesting");
    expect(html).toContain("Model Training");
    expect(html).toContain("Paper Trading");
    expect(html).toContain("Live Trading");
    expect(html).toContain("Blocked (Fail-Closed)");
    expect(html).toContain("99.60%");
    expect(html).toContain("13.45 GB");
    expect(html).toContain("48.0 MB");
    expect(html).toContain("Backfill");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
  });
});
