import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { DataAnalytics, type DataAnalyticsInitialData } from "./DataAnalytics";
import { FiveYearRulesMatrixTab } from "./data-analytics/FiveYearRulesMatrixTab";
import { GapsAndBackfillSection } from "./data-analytics/GapsAndBackfillSection";
import { WsLanesAndFeedQualityTab } from "./data-analytics/WsLanesAndFeedQualityTab";

const INTERNAL_SPEC_CODE_RE = /\bC(?:0[1-9]|1[0-9]|2[0-7])\b/;
const MANUAL_TRADE_RE = /\b(?:Place Order|Buy Now|Sell Now|Submit Order)\b/i;

function buildFixtureData(): DataAnalyticsInitialData {
  return {
    readiness: {
      snapshot_hash: "snap-hash-01",
      evaluated_at: "2026-12-30T03:10:00Z",
      cache_ttl_secs: 120,
      control_plane_checks: [
        {
          check_key: "vault_unsealed",
          label: "Secret vault unlocked",
          verdict: "PASS",
          detail: "Persistent storage healthy",
        },
        {
          check_key: "brokers_connected",
          label: "Primary brokers connected",
          verdict: "BLOCK",
          detail: "Waiting for daily broker sign-in",
        },
      ],
      anomaly_alerts: [
        {
          alert_id: "anom-float16",
          severity: "INFO",
          kind: "FLOAT16_HEALTH",
          title: "Numeric quote safety verified",
          summary: "Zero invalid values detected.",
        },
      ],
      stages: [
        {
          stage: "BACKTESTING",
          label: "Backtesting",
          verdict: "PASS",
          coverage_bps: 9_960,
          blocking_reasons: [],
          evaluated_at: "2026-12-30T03:10:00Z",
          expires_at: "2026-12-30T03:25:00Z",
          plain_english_meaning: "Past market replays can run reliably.",
          checks: [
            {
              check_key: "coverage_bps",
              label: "Silver archive coverage",
              passed: true,
              required_display: ">= 95.00%",
              actual_display: "99.60%",
              blocking: true,
            },
          ],
        },
        {
          stage: "MODEL_TRAINING",
          label: "Model Training",
          verdict: "PASS",
          coverage_bps: 9_920,
          blocking_reasons: [],
          evaluated_at: "2026-12-30T03:10:00Z",
          expires_at: "2026-12-30T03:25:00Z",
          plain_english_meaning: "Real-quote depth passes checks.",
        },
        {
          stage: "PAPER_TRADING",
          label: "Paper Trading",
          verdict: "WARN",
          coverage_bps: 9_870,
          blocking_reasons: ["1 short commodity gap queued for historical fill"],
          evaluated_at: "2026-12-30T03:10:00Z",
          expires_at: "2026-12-30T03:25:00Z",
          plain_english_meaning: "Paper trading runs while minor gaps fill.",
          remediation_action: "Fill Missing Data Gaps",
        },
        {
          stage: "LIVE_TRADING",
          label: "Live Trading",
          verdict: "FAIL_CLOSED",
          coverage_bps: 9_870,
          blocking_reasons: ["Daily broker sign-in pending"],
          evaluated_at: "2026-12-30T03:10:00Z",
          expires_at: "2026-12-30T03:25:00Z",
          plain_english_meaning: "Real-money orders stay locked automatically.",
          remediation_action: "Review Pre-Flight Checks",
        },
      ],
    },
    coverage: {
      window_days: 30,
      overall_coverage_bps: 9_960,
      total_symbols_tracked: 52,
      open_actionable_gaps: 1,
      footer_scan_bytes_pct_bps: 280,
      scan_state: "VERIFIED",
      checked_pct_bps: 10_000,
      open_p0_gaps: 0,
      total_gap_duration_secs: 180,
      last_checked_ist: "2026-12-30 08:40 IST",
      last_scan_files: 1_428,
      last_scan_corrupt_files: 0,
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
      symbol_calendar_matrix: [
        {
          symbol: "NIFTY",
          instrument_key: 101,
          exchange: "NSE",
          broker_name: "Dhan",
          tier: "TIER_A_FULL_L5",
          cells: [
            {
              trade_date: "2026-12-30",
              coverage_bps: 10_000,
              dominant_source: "LIVE_REAL",
              total_quotes: 410_000,
              gap_secs: 0,
              status_label: "Complete",
            },
          ],
        },
      ],
      provenance_by_broker: [
        {
          broker_name: "Dhan",
          segment: "F&O Chains",
          live_real_bps: 9_780,
          hist_real_bps: 180,
          backfill_synth_bps: 40,
          full_synth_bps: 0,
          missing_bps: 0,
        },
      ],
      symbol_storage_audit: [
        {
          symbol: "NIFTY",
          instrument_key: 101,
          broker_name: "Dhan",
          tier: "TIER_A_FULL_L5",
          bytes_on_disk: 3_420_000_000,
          share_bps: 2_310,
          rows_captured: 42_810_000,
          last_verified_ist: "2026-12-30 08:40 IST",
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
        symbol: "CRUDEOIL",
        exchange: "MCX",
        broker_name: "Fyers",
        severity: "P1",
        duration_secs: 180,
        window_ist: "16:30 – 16:33 IST",
        est_quotes_to_fetch: 540,
        est_bytes: 182_000,
        est_duration_secs: 8,
      },
    ],
    optionHealth: [
      {
        trade_date: "2026-12-30",
        underlying: "BANKNIFTY",
        expiry_date: "2026-12-31",
        atm_pm10_expected: 42,
        atm_pm10_present: 41,
        strike_coverage_bps: 9_762,
        missing_oi_count: 1,
        crossed_book_count: 0,
        iv_solver_fail_count: 0,
        quoted_both_sides_bps: 9_762,
        iv_valid_bps: 9_950,
        greeks_valid_bps: 9_950,
        svi_p95_residual_bps: 24,
        svi_max_residual_bps: 61,
        health_status: "WARN",
        wing_gap_detail: "Far put strike (-10, 52600 PE) missed 150 s snapshot.",
        strikes: [
          { offset: -10, label: "-10", ce_status: "HIST", pe_status: "GAP", svi_residual_bps: 26 },
          { offset: 0, label: "ATM", ce_status: "REAL", pe_status: "REAL", svi_residual_bps: 6 },
          { offset: 10, label: "+10", ce_status: "HIST", pe_status: "HIST", svi_residual_bps: 26 },
        ],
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
        rtt_ms: 14,
        max_clock_skew_ms: 11,
        cross_broker_diff_bps: 3,
        nan_inf_count: 0,
        stale_episodes_gt3s: 0,
      },
    ],
    storageHealth: {
      silver_bytes: 9_850_000_000,
      gold_bytes: 1_620_000_000,
      bronze_bytes: 1_940_000_000,
      pg_metadata_bytes: 48_000_000,
      total_live_annual_bytes: 13_458_000_000,
      target_annual_bytes: 15_000_000_000,
      pg_metadata_target_bytes: 120_000_000,
      host_cap_bytes: 45_000_000_000,
      nvme_free_pct_bps: 6_420,
      c23_pg_bytes: 10_800_000,
      c23_pg_cap_bytes: 15_000_000,
      runway_256gb_years: 8,
      runway_512gb_years: 16,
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
        assigned_symbols: 20,
        max_symbols_per_socket: 100,
        fyers_plan_tier: "STANDARD",
        p99_ms: 14,
        ticks_per_sec: 420,
        daily_mb: 185,
      },
    ],
    rulesMatrix: {
      rules_snapshot_hash: "abcdef0123456789abcdef0123456789",
      years: [2021, 2022, 2023, 2024, 2025, 2026],
      live_l5_coverage_bps: 9_940,
      cold_1m_coverage_bps: 9_910,
      rules_corpus_bps: 10_000,
      rules_corpus_bytes: 18_400_000,
      segments: [
        {
          segment_label: "Zerodha EQ (20 MIS)",
          year_bps: [9_880, 9_910, 9_940, 9_950, 9_970, 9_980],
          size_display: "~3.2 GB/yr",
          storage_mode: "LIVE_L5",
        },
      ],
      epochs: [
        {
          epoch_id: "EP-2026-04-BUDGET",
          effective_date_ist: "2026-04-01",
          summary: "Budget 2026 STT schedule verified.",
          verified: true,
        },
      ],
      cas_and_synthesis: {
        black76_synthesis_ready: true,
        cold_synth_share_bps: 10_000,
        estimated_ssd_saved_gb: 60,
        cas_entries_blocked_or_zero: 0,
        cas_modifies_crossing: 0,
        cas_holds_crossing: 0,
        cas_audit_clean: true,
      },
    },
  };
}

describe("DataAnalytics view (View 13 / Paper 13.1–13.9)", () => {
  it("renders all 4 plain-English readiness stages, heatmap, strike pills, control plane, and zero jargon", () => {
    const html = renderToStaticMarkup(<DataAnalytics initialData={buildFixtureData()} />);
    expect(html).toContain("Data Analytics");
    expect(html).toContain("Backtesting");
    expect(html).toContain("Model Training");
    expect(html).toContain("Paper Trading");
    expect(html).toContain("Live Trading");
    expect(html).toContain("Blocked (Fail-Closed)");
    expect(html).toContain("99.60%");
    expect(html).toContain("Secret vault unlocked");
    expect(html).toContain("Symbol Coverage Calendar");
    expect(html).toContain("Data Source Quality Mix");
    expect(html).toContain("Option Chain Completeness");
    expect(html).toContain("Far put strike (-10, 52600 PE)");
    expect(html).not.toMatch(INTERNAL_SPEC_CODE_RE);
    expect(html).not.toMatch(MANUAL_TRADE_RE);
  });

  it("renders First-Time Scan Wizard when unscanned and Error Recovery when corrupt files exist", () => {
    const unscanned = buildFixtureData();
    if (unscanned.coverage) unscanned.coverage.scan_state = "UNSCANNED";
    const wizardHtml = renderToStaticMarkup(<DataAnalytics initialData={unscanned} />);
    expect(wizardHtml).toContain("Run your first data check");
    expect(wizardHtml).not.toMatch(INTERNAL_SPEC_CODE_RE);

    const corrupt = buildFixtureData();
    if (corrupt.coverage) corrupt.coverage.last_scan_corrupt_files = 2;
    const errHtml = renderToStaticMarkup(<DataAnalytics initialData={corrupt} />);
    expect(errHtml).toContain("Archive integrity issue detected");
    expect(errHtml).toContain("Restore from verified backup");
    expect(errHtml).not.toMatch(INTERNAL_SPEC_CODE_RE);
  });

  it("renders Gaps, 5-Year Rules Matrix, and Live Feeds tabs cleanly with zero jargon", () => {
    const data = buildFixtureData();
    const gapsHtml = renderToStaticMarkup(
      <GapsAndBackfillSection
        gaps={data.gaps ?? []}
        busyGapId={null}
        busyAll={false}
        onConfirmBackfill={() => undefined}
        onBackfillAll={() => undefined}
      />,
    );
    expect(gapsHtml).toContain("Missing Data");
    expect(gapsHtml).toContain("CRUDEOIL");
    expect(gapsHtml).toContain("Backfill");
    expect(gapsHtml).not.toMatch(INTERNAL_SPEC_CODE_RE);

    const rulesHtml = renderToStaticMarkup(
      <FiveYearRulesMatrixTab matrix={data.rulesMatrix ?? null} />,
    );
    expect(rulesHtml).toContain("5-Year Market Coverage by Segment");
    expect(rulesHtml).toContain("Indian Regulatory Epochs Verified");
    expect(rulesHtml).toContain("Closing Auction Lockout Audit");
    expect(rulesHtml).not.toMatch(INTERNAL_SPEC_CODE_RE);

    const wsHtml = renderToStaticMarkup(
      <WsLanesAndFeedQualityTab
        feedQuality={data.feedQuality ?? []}
        wsLaneHealth={data.wsLaneHealth ?? []}
        rebalancing={false}
        onRebalanceFyers={() => undefined}
      />,
    );
    expect(wsHtml).toContain("Segregated 4-Lane Live Quote Streams");
    expect(wsHtml).toContain("Stale-Price Protection Active");
    expect(wsHtml).not.toMatch(INTERNAL_SPEC_CODE_RE);
  });
});
