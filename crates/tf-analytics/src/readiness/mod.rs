//! Four-stage fail-closed readiness evaluator (`Backtesting`, `ModelTraining`, `PaperTrading`,
//! `LiveTrading`) with TTL-bounded Valkey caching (`tf:readiness:{stage}`, `tf-p1-f12-t6`)
//! and broker hub–auth live control-plane readiness gates (`tf-p5-f5-t03`).
//!
//! Missing/expired Valkey cache entries or storage errors ALWAYS evaluate strictly to
//! [`ReadinessVerdict::FailClosed`] — never optimistic `Pass`.

/// broker hub, vault, observability and auth control-plane Stage-4 `LIVE_TRADING` readiness checks (`tf-p5-f5-t03`).
pub mod control_plane;

use app_cache::CacheStore;
use chrono::{DateTime, Duration, Utc};
use uuid::Uuid;

use crate::GateVerdict;
use crate::config::AnalyticsConfig;
use crate::dto::{GateCheckResult, PipelineStage, ReadinessSnapshot, ReadinessVerdict};
use crate::error::AnalyticsError;
use crate::readiness::control_plane::{ControlPlaneHealthInputs, evaluate_control_plane_readiness};

/// Inputs collected for evaluating all 4 downstream TrueFill pipeline stages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadinessInputs {
    /// Silver coverage ratio in bps (`0..=10_000`).
    pub silver_coverage_bps: u16,
    /// Unresolved Tier-A `SilentFeedStall` gaps inside the evaluation window.
    pub unresolved_tier_a_silent_stalls: u32,
    /// `true` iff the dataset coverage hash is valid and sealed.
    pub coverage_hash_valid: bool,
    /// `LIVE_REAL + HIST_REAL` share in bps (`0..=10_000`).
    pub real_and_hist_share_bps: u16,
    /// Count of `FULL_SYNTH` rows inside the model-training dataset (`0` required).
    pub training_full_synth_rows: u64,
    /// `ATM ± 10` option-chain completeness in bps (`0..=10_000`).
    pub option_chain_atm10_bps: u16,
    /// Unacknowledged `Float16` saturation events (`0` required).
    pub unacked_float16_sat_count: u32,
    /// `true` iff `08:40 IST` pre-market readiness check ran freshly today.
    pub premarket_check_fresh: bool,
    /// `true` iff Screener `ActiveUniverseSnapshot` is loaded in Valkey.
    pub active_universe_loaded: bool,
    /// Maximum broker WS heartbeat age across connected feeds (seconds).
    pub max_broker_ws_heartbeat_age_secs: u64,
    /// Open unresolved `P0`/`P1` data gaps across Dhan, Zerodha, Fyers.
    pub open_p0_p1_gaps: u32,
    /// `true` iff singleton `host_session_locks` is held cleanly (`ActivePrimary`).
    pub host_session_lock_valid: bool,
    /// `true` iff `LiveBrokerAccountState` is fresh (`<= 30 s`) across all 3 brokers.
    pub live_broker_account_state_fresh: bool,
    /// 32-byte BLAKE3 coverage snapshot hash.
    pub snapshot_hash: [u8; 32],
}

/// Optional extended + broker hub, vault, observability and auth inputs layered on top of [`ReadinessInputs`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtendedReadinessInputs {
    /// Core inputs.
    pub core: ReadinessInputs,
    /// Count of corrupt Parquet checksum files (`0` required).
    pub corrupt_files: u32,
    /// `true` iff Market Rules `RulesSnapshot` is loaded.
    pub rules_snapshot_present: bool,
    /// `SVI p95` residual bps (soft warning above `max_svi_p95_residual_bps`).
    pub svi_p95_residual_bps: u32,
    /// Trading-day depth for Tier-A equity/index (`>= 250`).
    pub trading_days_tier_a: u16,
    /// Trading-day depth for MCX commodities (`>= 180`).
    pub trading_days_mcx: u16,
    /// Distinct market regimes represented in training window (`>= 3`).
    pub distinct_regimes: u8,
    /// Point-in-time look-ahead leaks detected (`0` required).
    pub pit_leak_count: u32,
    /// RL stratified skipped-signal fraction (`>= 500 bps`).
    pub rl_skipped_fraction_bps: u16,
    /// Connected live WebSocket brokers (`>= 2` for Paper, `3` for Live).
    pub live_ws_connected: u8,
    /// Latest tick age in milliseconds (`< 3_000` for Paper).
    pub last_tick_age_ms: u32,
    /// `true` iff calendar covers today cleanly.
    pub rules_calendar_today_valid: bool,
    /// Prior trading-day Tier-A coverage bps (`>= 9_900` for Live).
    pub prev_day_coverage_bps: u16,
    /// `true` iff SEBI compliance checklist verified (`11/11`).
    pub sebi_checklist_ok: bool,
    /// `true` iff prior-day tax reconciliation completed cleanly.
    pub tax_recon_prev_day_ok: bool,
    /// Optional live broker hub, vault, observability and auth control-plane health checks merged into Stage 4 (`LIVE_TRADING`).
    pub control_plane: Option<ControlPlaneHealthInputs>,
}

impl From<ReadinessInputs> for ExtendedReadinessInputs {
    fn from(core: ReadinessInputs) -> Self {
        Self {
            live_ws_connected: 3,
            last_tick_age_ms: (core.max_broker_ws_heartbeat_age_secs.min(60) * 100) as u32,
            prev_day_coverage_bps: core.silver_coverage_bps,
            core,
            corrupt_files: 0,
            rules_snapshot_present: true,
            svi_p95_residual_bps: 14,
            trading_days_tier_a: 504,
            trading_days_mcx: 380,
            distinct_regimes: 5,
            pit_leak_count: 0,
            rl_skipped_fraction_bps: 1_200,
            rules_calendar_today_valid: true,
            sebi_checklist_ok: true,
            tax_recon_prev_day_ok: true,
            control_plane: None,
        }
    }
}

fn fmt_bps_pct(bps: u16) -> String {
    format!("{}.{:02}%", bps / 100, bps % 100)
}

/// Evaluate all 4 pipeline stages strictly in integer basis points with cascading fail-closed
/// rules: `Backtesting` -> `ModelTraining`, and `PaperTrading` -> `LiveTrading`.
#[must_use]
pub fn evaluate_four_stage_readiness(
    inputs: &ReadinessInputs,
    cfg: &AnalyticsConfig,
    now: DateTime<Utc>,
) -> [ReadinessSnapshot; 4] {
    let ext = ExtendedReadinessInputs::from(inputs.clone());
    evaluate_four_stage_readiness_extended(&ext, cfg, now)
}

/// Evaluate all 4 pipeline stages including extended criteria and live broker hub, vault, observability and auth
/// control-plane Stage-4 health checks.
#[must_use]
pub fn evaluate_four_stage_readiness_extended(
    ext: &ExtendedReadinessInputs,
    cfg: &AnalyticsConfig,
    now: DateTime<Utc>,
) -> [ReadinessSnapshot; 4] {
    let inputs = &ext.core;
    let expires_at = now + Duration::seconds(cfg.readiness_cache_ttl_secs as i64);

    // Stage 1: Backtesting
    let mut bt_checks = Vec::new();
    let mut bt_reasons = Vec::new();
    let mut bt_warn = false;

    let cov_ok = inputs.silver_coverage_bps >= cfg.backtesting_min_coverage_bps;
    bt_checks.push(GateCheckResult {
        check_key: "coverage_bps".to_string(),
        passed: cov_ok,
        required_display: format!(">= {}", fmt_bps_pct(cfg.backtesting_min_coverage_bps)),
        actual_display: fmt_bps_pct(inputs.silver_coverage_bps),
        blocking: true,
    });
    if !cov_ok {
        bt_reasons.push(format!(
            "silver coverage {} bps < {} bps floor",
            inputs.silver_coverage_bps, cfg.backtesting_min_coverage_bps
        ));
    } else if inputs.silver_coverage_bps < 9_800 {
        bt_warn = true;
    }

    let bt_real_ok = inputs.real_and_hist_share_bps >= cfg.backtest_min_real_prov_bps;
    bt_checks.push(GateCheckResult {
        check_key: "live_plus_hist_real_bps".to_string(),
        passed: bt_real_ok,
        required_display: format!(">= {}", fmt_bps_pct(cfg.backtest_min_real_prov_bps)),
        actual_display: fmt_bps_pct(inputs.real_and_hist_share_bps),
        blocking: true,
    });
    if !bt_real_ok {
        bt_reasons.push(format!(
            "real quotes share {} bps < {} bps floor",
            inputs.real_and_hist_share_bps, cfg.backtest_min_real_prov_bps
        ));
    }

    let no_stalls = inputs.unresolved_tier_a_silent_stalls == 0;
    bt_checks.push(GateCheckResult {
        check_key: "zero_silent_stalls".to_string(),
        passed: no_stalls,
        required_display: "0".to_string(),
        actual_display: inputs.unresolved_tier_a_silent_stalls.to_string(),
        blocking: true,
    });
    if !no_stalls {
        bt_reasons.push(format!(
            "{} unresolved Tier-A SilentFeedStall gaps",
            inputs.unresolved_tier_a_silent_stalls
        ));
    }

    let no_corrupt = ext.corrupt_files == 0 && inputs.coverage_hash_valid;
    bt_checks.push(GateCheckResult {
        check_key: "zero_corrupt_checksums".to_string(),
        passed: no_corrupt,
        required_display: "0 bad files".to_string(),
        actual_display: if !inputs.coverage_hash_valid {
            "invalid hash".to_string()
        } else {
            format!("{} bad files", ext.corrupt_files)
        },
        blocking: true,
    });
    if !inputs.coverage_hash_valid {
        bt_reasons.push("missing or invalid coverage_hash".to_string());
    }
    if ext.corrupt_files > 0 {
        bt_reasons.push(format!(
            "{} archive file(s) failed integrity checksum",
            ext.corrupt_files
        ));
    }

    let svi_ok = ext.svi_p95_residual_bps <= cfg.max_svi_p95_residual_bps;
    bt_checks.push(GateCheckResult {
        check_key: "svi_p95_residual_bps".to_string(),
        passed: svi_ok,
        required_display: format!("<= {} bps", cfg.max_svi_p95_residual_bps),
        actual_display: format!("{} bps", ext.svi_p95_residual_bps),
        blocking: false,
    });
    if !svi_ok {
        bt_warn = true;
    }

    let rules_ok = ext.rules_snapshot_present;
    bt_checks.push(GateCheckResult {
        check_key: "rules_snapshot_present".to_string(),
        passed: rules_ok,
        required_display: "Loaded".to_string(),
        actual_display: if rules_ok { "Loaded" } else { "Missing" }.to_string(),
        blocking: true,
    });
    if !rules_ok {
        bt_reasons.push("historical rules snapshot missing".to_string());
    }

    let bt_verdict = if !bt_reasons.is_empty() {
        ReadinessVerdict::FailClosed
    } else if bt_warn {
        ReadinessVerdict::Warn
    } else {
        ReadinessVerdict::Pass
    };

    // Stage 2: Model Training (cascades from Backtesting!)
    let mut mt_checks = Vec::new();
    let mut mt_reasons = Vec::new();

    let bt_ok_for_mt = bt_verdict != ReadinessVerdict::FailClosed;
    mt_checks.push(GateCheckResult {
        check_key: "upstream_backtesting".to_string(),
        passed: bt_ok_for_mt,
        required_display: "Ready".to_string(),
        actual_display: if bt_ok_for_mt { "Ready" } else { "Blocked" }.to_string(),
        blocking: true,
    });
    if !bt_ok_for_mt {
        mt_reasons.push("upstream Backtesting gate is FailClosed".to_string());
    }

    let days_ok = ext.trading_days_tier_a >= cfg.train_min_days_tier_a
        && ext.trading_days_mcx >= cfg.train_min_days_mcx;
    mt_checks.push(GateCheckResult {
        check_key: "trading_days_depth".to_string(),
        passed: days_ok,
        required_display: format!(
            "{}d EQ/F&O · {}d MCX",
            cfg.train_min_days_tier_a, cfg.train_min_days_mcx
        ),
        actual_display: format!("{}d / {}d", ext.trading_days_tier_a, ext.trading_days_mcx),
        blocking: true,
    });
    if !days_ok {
        mt_reasons.push(format!(
            "trading history depth {}d/{}d below minimum {}d/{}d",
            ext.trading_days_tier_a,
            ext.trading_days_mcx,
            cfg.train_min_days_tier_a,
            cfg.train_min_days_mcx
        ));
    }

    let mt_real_ok = inputs.real_and_hist_share_bps >= cfg.training_min_real_share_bps;
    mt_checks.push(GateCheckResult {
        check_key: "real_and_hist_share_bps".to_string(),
        passed: mt_real_ok,
        required_display: format!(">= {}", fmt_bps_pct(cfg.training_min_real_share_bps)),
        actual_display: fmt_bps_pct(inputs.real_and_hist_share_bps),
        blocking: true,
    });
    if !mt_real_ok {
        mt_reasons.push(format!(
            "LIVE_REAL+HIST_REAL share {} bps < {} bps",
            inputs.real_and_hist_share_bps, cfg.training_min_real_share_bps
        ));
    }

    let no_full_synth = inputs.training_full_synth_rows == 0;
    mt_checks.push(GateCheckResult {
        check_key: "zero_full_synth_rows".to_string(),
        passed: no_full_synth,
        required_display: "0".to_string(),
        actual_display: inputs.training_full_synth_rows.to_string(),
        blocking: true,
    });
    if !no_full_synth {
        mt_reasons.push(format!(
            "FULL_SYNTH rows ({}) prohibited in model training",
            inputs.training_full_synth_rows
        ));
    }

    let regimes_ok = ext.distinct_regimes >= cfg.train_min_distinct_regimes;
    mt_checks.push(GateCheckResult {
        check_key: "distinct_regimes".to_string(),
        passed: regimes_ok,
        required_display: format!(">= {}", cfg.train_min_distinct_regimes),
        actual_display: format!("{} moods", ext.distinct_regimes),
        blocking: true,
    });
    if !regimes_ok {
        mt_reasons.push(format!(
            "only {} distinct market moods represented (min {})",
            ext.distinct_regimes, cfg.train_min_distinct_regimes
        ));
    }

    let opt_ok = inputs.option_chain_atm10_bps >= cfg.min_option_chain_atm10_bps;
    mt_checks.push(GateCheckResult {
        check_key: "option_chain_atm10_bps".to_string(),
        passed: opt_ok,
        required_display: format!(">= {}", fmt_bps_pct(cfg.min_option_chain_atm10_bps)),
        actual_display: fmt_bps_pct(inputs.option_chain_atm10_bps),
        blocking: true,
    });
    if !opt_ok {
        mt_reasons.push(format!(
            "ATM ± 10 option chain {} bps < {} bps",
            inputs.option_chain_atm10_bps, cfg.min_option_chain_atm10_bps
        ));
    }

    let f16_ok = inputs.unacked_float16_sat_count <= cfg.max_float16_sat_count;
    mt_checks.push(GateCheckResult {
        check_key: "float16_saturation_clips".to_string(),
        passed: f16_ok,
        required_display: format!("<= {}", cfg.max_float16_sat_count),
        actual_display: inputs.unacked_float16_sat_count.to_string(),
        blocking: true,
    });
    if !f16_ok {
        mt_reasons.push(format!(
            "{} unacknowledged Float16 saturation events",
            inputs.unacked_float16_sat_count
        ));
    }

    let pit_ok = ext.pit_leak_count == 0;
    mt_checks.push(GateCheckResult {
        check_key: "pit_leak_count".to_string(),
        passed: pit_ok,
        required_display: "0".to_string(),
        actual_display: ext.pit_leak_count.to_string(),
        blocking: true,
    });
    if !pit_ok {
        mt_reasons.push(format!(
            "{} look-ahead leakage events detected",
            ext.pit_leak_count
        ));
    }

    let rl_ok = ext.rl_skipped_fraction_bps >= cfg.train_min_rl_skipped_bps;
    mt_checks.push(GateCheckResult {
        check_key: "rl_skipped_fraction_bps".to_string(),
        passed: rl_ok,
        required_display: format!(">= {}", fmt_bps_pct(cfg.train_min_rl_skipped_bps)),
        actual_display: fmt_bps_pct(ext.rl_skipped_fraction_bps),
        blocking: true,
    });
    if !rl_ok {
        mt_reasons.push(format!(
            "skipped-signal share {} bps < {} bps",
            ext.rl_skipped_fraction_bps, cfg.train_min_rl_skipped_bps
        ));
    }

    let mt_verdict = if mt_reasons.is_empty() {
        ReadinessVerdict::Pass
    } else {
        ReadinessVerdict::FailClosed
    };

    // Stage 3: Paper Trading
    let mut pt_checks = Vec::new();
    let mut pt_reasons = Vec::new();

    pt_checks.push(GateCheckResult {
        check_key: "premarket_check_fresh".to_string(),
        passed: inputs.premarket_check_fresh,
        required_display: "Fresh (08:40 IST)".to_string(),
        actual_display: if inputs.premarket_check_fresh {
            "Fresh"
        } else {
            "Stale / Missing"
        }
        .to_string(),
        blocking: true,
    });
    if !inputs.premarket_check_fresh {
        pt_reasons.push("08:40 IST pre-market readiness check is stale/missing".to_string());
    }

    pt_checks.push(GateCheckResult {
        check_key: "active_universe_loaded".to_string(),
        passed: inputs.active_universe_loaded,
        required_display: "Loaded".to_string(),
        actual_display: if inputs.active_universe_loaded {
            "Loaded"
        } else {
            "Missing"
        }
        .to_string(),
        blocking: true,
    });
    if !inputs.active_universe_loaded {
        pt_reasons.push("active universe snapshot not loaded".to_string());
    }

    let ws_conn_ok = ext.live_ws_connected >= cfg.paper_min_ws_connected;
    pt_checks.push(GateCheckResult {
        check_key: "live_ws_connected".to_string(),
        passed: ws_conn_ok,
        required_display: format!(">= {}/3 brokers", cfg.paper_min_ws_connected),
        actual_display: format!("{}/3 brokers", ext.live_ws_connected),
        blocking: true,
    });
    if !ws_conn_ok {
        pt_reasons.push(format!(
            "only {}/3 live broker feeds connected (min {})",
            ext.live_ws_connected, cfg.paper_min_ws_connected
        ));
    }

    pt_checks.push(GateCheckResult {
        check_key: "calendar_today_valid".to_string(),
        passed: ext.rules_calendar_today_valid,
        required_display: "Valid".to_string(),
        actual_display: if ext.rules_calendar_today_valid {
            "Valid"
        } else {
            "Missing"
        }
        .to_string(),
        blocking: true,
    });
    if !ext.rules_calendar_today_valid {
        pt_reasons.push("today's holiday and trading calendar is missing".to_string());
    }

    let hb_ok = inputs.max_broker_ws_heartbeat_age_secs <= cfg.max_ws_heartbeat_age_secs;
    pt_checks.push(GateCheckResult {
        check_key: "broker_ws_heartbeat_age_secs".to_string(),
        passed: hb_ok,
        required_display: format!("<= {}s", cfg.max_ws_heartbeat_age_secs),
        actual_display: format!("{}s", inputs.max_broker_ws_heartbeat_age_secs),
        blocking: true,
    });
    if !hb_ok {
        pt_reasons.push(format!(
            "broker WS heartbeat age {}s > {}s ceiling",
            inputs.max_broker_ws_heartbeat_age_secs, cfg.max_ws_heartbeat_age_secs
        ));
    }

    let pt_verdict = if pt_reasons.is_empty() {
        ReadinessVerdict::Pass
    } else {
        ReadinessVerdict::FailClosed
    };

    // Stage 4: Live Trading (cascades from Paper Trading + merges broker hub, vault, observability and auth control-plane checks!)
    let mut lt_checks = Vec::new();
    let mut lt_reasons = Vec::new();
    let mut lt_warn = false;

    let pt_ok_for_lt = pt_verdict == ReadinessVerdict::Pass;
    lt_checks.push(GateCheckResult {
        check_key: "upstream_paper_trading".to_string(),
        passed: pt_ok_for_lt,
        required_display: "Ready".to_string(),
        actual_display: if pt_ok_for_lt { "Ready" } else { "Blocked" }.to_string(),
        blocking: true,
    });
    if !pt_ok_for_lt {
        lt_reasons.push("upstream Paper Trading gate is FailClosed".to_string());
    }

    let gaps_ok = inputs.open_p0_p1_gaps == 0;
    lt_checks.push(GateCheckResult {
        check_key: "open_p0_p1_gaps".to_string(),
        passed: gaps_ok,
        required_display: "0".to_string(),
        actual_display: inputs.open_p0_p1_gaps.to_string(),
        blocking: true,
    });
    if !gaps_ok {
        lt_reasons.push(format!(
            "{} open P0/P1 data gaps across brokers",
            inputs.open_p0_p1_gaps
        ));
    }

    lt_checks.push(GateCheckResult {
        check_key: "host_session_lock_valid".to_string(),
        passed: inputs.host_session_lock_valid,
        required_display: "ActivePrimary".to_string(),
        actual_display: if inputs.host_session_lock_valid {
            "ActivePrimary"
        } else {
            "Stale / Contended"
        }
        .to_string(),
        blocking: true,
    });
    if !inputs.host_session_lock_valid {
        lt_reasons.push("host_session_locks is not ActivePrimary".to_string());
    }

    lt_checks.push(GateCheckResult {
        check_key: "live_broker_account_state_fresh".to_string(),
        passed: inputs.live_broker_account_state_fresh,
        required_display: "<= 30s".to_string(),
        actual_display: if inputs.live_broker_account_state_fresh {
            "Fresh"
        } else {
            "Stale (> 30s)"
        }
        .to_string(),
        blocking: true,
    });
    if !inputs.live_broker_account_state_fresh {
        lt_reasons.push("LiveBrokerAccountState is stale (> 30s)".to_string());
    }

    let prev_ok = ext.prev_day_coverage_bps >= cfg.live_min_prev_day_cov_bps;
    lt_checks.push(GateCheckResult {
        check_key: "prev_day_coverage_bps".to_string(),
        passed: prev_ok,
        required_display: format!(">= {}", fmt_bps_pct(cfg.live_min_prev_day_cov_bps)),
        actual_display: fmt_bps_pct(ext.prev_day_coverage_bps),
        blocking: true,
    });
    if !prev_ok {
        lt_reasons.push(format!(
            "prior-day coverage {} bps < {} bps",
            ext.prev_day_coverage_bps, cfg.live_min_prev_day_cov_bps
        ));
    }

    lt_checks.push(GateCheckResult {
        check_key: "sebi_checklist_ok".to_string(),
        passed: ext.sebi_checklist_ok,
        required_display: "Verified".to_string(),
        actual_display: if ext.sebi_checklist_ok {
            "Verified"
        } else {
            "Pending"
        }
        .to_string(),
        blocking: true,
    });
    if !ext.sebi_checklist_ok {
        lt_reasons.push("SEBI compliance safety checklist not yet verified".to_string());
    }

    lt_checks.push(GateCheckResult {
        check_key: "prev_day_tax_recon_ok".to_string(),
        passed: ext.tax_recon_prev_day_ok,
        required_display: "Reconciled".to_string(),
        actual_display: if ext.tax_recon_prev_day_ok {
            "Reconciled"
        } else {
            "Pending"
        }
        .to_string(),
        blocking: true,
    });
    if !ext.tax_recon_prev_day_ok {
        lt_reasons.push("prior-day trade & tax reconciliation pending".to_string());
    }

    if let Some(cp) = &ext.control_plane {
        let report = evaluate_control_plane_readiness(cp);
        for c in report.checks {
            let passed = c.verdict == GateVerdict::Pass;
            let blocking = c.verdict == GateVerdict::Block;
            if c.verdict == GateVerdict::Warn {
                lt_warn = true;
            }
            lt_checks.push(GateCheckResult {
                check_key: c.check_key,
                passed,
                required_display: "Healthy".to_string(),
                actual_display: match c.verdict {
                    GateVerdict::Pass => "Pass",
                    GateVerdict::Warn => "Warning",
                    GateVerdict::Block => "Blocked",
                }
                .to_string(),
                blocking,
            });
        }
        for r in report.blocking_reasons {
            lt_reasons.push(r);
        }
    }

    let lt_verdict = if !lt_reasons.is_empty() {
        ReadinessVerdict::FailClosed
    } else if lt_warn {
        ReadinessVerdict::Warn
    } else {
        ReadinessVerdict::Pass
    };

    let paper_cov = if pt_verdict == ReadinessVerdict::Pass {
        10_000
    } else {
        inputs.silver_coverage_bps
    };
    let live_cov = if lt_verdict == ReadinessVerdict::Pass {
        10_000
    } else {
        ext.prev_day_coverage_bps
    };

    let mk = |stage, verdict, coverage_bps, checks, blocking_reasons| ReadinessSnapshot {
        eval_id: Uuid::now_v7(),
        stage,
        verdict,
        coverage_bps,
        checks,
        blocking_reasons,
        evaluated_at: now,
        expires_at,
        snapshot_hash: inputs.snapshot_hash,
    };

    [
        mk(
            PipelineStage::Backtesting,
            bt_verdict,
            inputs.silver_coverage_bps,
            bt_checks,
            bt_reasons,
        ),
        mk(
            PipelineStage::ModelTraining,
            mt_verdict,
            inputs.real_and_hist_share_bps,
            mt_checks,
            mt_reasons,
        ),
        mk(
            PipelineStage::PaperTrading,
            pt_verdict,
            paper_cov,
            pt_checks,
            pt_reasons,
        ),
        mk(
            PipelineStage::LiveTrading,
            lt_verdict,
            live_cov,
            lt_checks,
            lt_reasons,
        ),
    ]
}

/// Persist readiness verdicts to Valkey (`tf:readiness:{stage}`) with strict TTL ceiling.
pub async fn cache_readiness_verdicts(
    cache: &dyn CacheStore,
    verdicts: &[ReadinessSnapshot],
    ttl_secs: u64,
) -> Result<(), AnalyticsError> {
    for snap in verdicts {
        let raw = serde_json::to_string(snap)
            .map_err(|e| AnalyticsError::Store(format!("serialize readiness failed: {e}")))?;
        cache
            .set_raw(snap.stage.valkey_key(), &raw, ttl_secs.max(1))
            .await
            .map_err(|e| AnalyticsError::Store(e.to_string()))?;
    }
    Ok(())
}

/// Read cached verdict for `stage` at `now` — missing, unreadable, or expired entries STRICTLY
/// fail closed ([`ReadinessVerdict::FailClosed`]).
pub async fn read_cached_verdict_fail_closed(
    cache: &dyn CacheStore,
    stage: PipelineStage,
    now: DateTime<Utc>,
) -> ReadinessSnapshot {
    let fail_closed = |reason: String| ReadinessSnapshot {
        eval_id: Uuid::now_v7(),
        stage,
        verdict: ReadinessVerdict::FailClosed,
        coverage_bps: 0,
        checks: Vec::new(),
        blocking_reasons: vec![reason],
        evaluated_at: now,
        expires_at: now,
        snapshot_hash: [0u8; 32],
    };

    let Ok(Some(raw)) = cache.get_raw(stage.valkey_key()).await else {
        return fail_closed("readiness cache miss or store unavailable (fail-closed)".to_string());
    };
    let Ok(snap) = serde_json::from_str::<ReadinessSnapshot>(&raw) else {
        return fail_closed("corrupt readiness cache entry (fail-closed)".to_string());
    };
    if snap.expires_at <= now {
        return fail_closed("readiness snapshot expired (fail-closed)".to_string());
    }
    snap
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use app_cache::InMemoryCache;

    fn green_inputs() -> ReadinessInputs {
        ReadinessInputs {
            silver_coverage_bps: 9_950,
            unresolved_tier_a_silent_stalls: 0,
            coverage_hash_valid: true,
            real_and_hist_share_bps: 9_920,
            training_full_synth_rows: 0,
            option_chain_atm10_bps: 9_800,
            unacked_float16_sat_count: 0,
            premarket_check_fresh: true,
            active_universe_loaded: true,
            max_broker_ws_heartbeat_age_secs: 2,
            open_p0_p1_gaps: 0,
            host_session_lock_valid: true,
            live_broker_account_state_fresh: true,
            snapshot_hash: [0x42; 32],
        }
    }

    #[tokio::test]
    async fn four_stage_cascading_blocks_and_ttl_expiry_fail_closed() {
        let cfg = AnalyticsConfig::default();
        let now = Utc::now();
        let cache = InMemoryCache::default();

        let missing =
            read_cached_verdict_fail_closed(&cache, PipelineStage::LiveTrading, now).await;
        assert_eq!(missing.verdict, ReadinessVerdict::FailClosed);

        let green = evaluate_four_stage_readiness(&green_inputs(), &cfg, now);
        assert!(green.iter().all(|s| s.verdict == ReadinessVerdict::Pass));
        cache_readiness_verdicts(&cache, &green, cfg.readiness_cache_ttl_secs)
            .await
            .expect("cache set");

        let hit = read_cached_verdict_fail_closed(
            &cache,
            PipelineStage::LiveTrading,
            now + Duration::seconds(60),
        )
        .await;
        assert_eq!(hit.verdict, ReadinessVerdict::Pass);

        let expired = read_cached_verdict_fail_closed(
            &cache,
            PipelineStage::LiveTrading,
            now + Duration::seconds(cfg.readiness_cache_ttl_secs as i64 + 1),
        )
        .await;
        assert_eq!(expired.verdict, ReadinessVerdict::FailClosed);

        let mut bt_fail = ExtendedReadinessInputs::from(green_inputs());
        bt_fail.core.silver_coverage_bps = 9_400; // < 9_500 floor
        bt_fail.prev_day_coverage_bps = 9_950;
        let res_bt = evaluate_four_stage_readiness_extended(&bt_fail, &cfg, now);
        assert_eq!(res_bt[0].verdict, ReadinessVerdict::FailClosed);
        assert_eq!(res_bt[1].verdict, ReadinessVerdict::FailClosed);
        assert_eq!(res_bt[2].verdict, ReadinessVerdict::Pass);
        assert_eq!(res_bt[3].verdict, ReadinessVerdict::Pass);

        let mut pt_fail = green_inputs();
        pt_fail.max_broker_ws_heartbeat_age_secs = 45;
        let res_pt = evaluate_four_stage_readiness(&pt_fail, &cfg, now);
        assert_eq!(res_pt[2].verdict, ReadinessVerdict::FailClosed);
        assert_eq!(res_pt[3].verdict, ReadinessVerdict::FailClosed);

        // Control-plane dev vault blocks LiveTrading while leaving stages 1-3 green.
        let mut ext = ExtendedReadinessInputs::from(green_inputs());
        ext.control_plane = Some(ControlPlaneHealthInputs {
            vault_unsealed: true,
            vault_persistent_raft: false,
            primary_brokers_authenticated: true,
            static_egress_ip_verified: true,
            vault_acl_policy_clean: true,
            auth_lockout_clear: true,
            observability_storage_bps: 1_500,
        });
        let cp_res = evaluate_four_stage_readiness_extended(&ext, &cfg, now);
        assert_eq!(cp_res[0].verdict, ReadinessVerdict::Pass);
        assert_eq!(cp_res[1].verdict, ReadinessVerdict::Pass);
        assert_eq!(cp_res[2].verdict, ReadinessVerdict::Pass);
        assert_eq!(cp_res[3].verdict, ReadinessVerdict::FailClosed);
    }
}
