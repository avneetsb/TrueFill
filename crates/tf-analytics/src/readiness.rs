//! Four-stage fail-closed readiness evaluator (`Backtesting`, `ModelTraining`, `PaperTrading`,
//! `LiveTrading`) with TTL-bounded Valkey caching (`tf:c23:readiness:{stage}`, `tf-p1-f12-t6`).
//!
//! Missing/expired Valkey cache entries or storage errors ALWAYS evaluate strictly to
//! [`ReadinessVerdict::FailClosed`] — never optimistic `Pass`.

use app_cache::CacheStore;
use chrono::{DateTime, Duration, Utc};
use uuid::Uuid;

use crate::config::AnalyticsConfig;
use crate::dto::{PipelineStage, ReadinessSnapshot, ReadinessVerdict};
use crate::error::AnalyticsError;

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
    /// `true` iff C22 `ActiveUniverseSnapshot` is loaded in Valkey.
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

/// Evaluate all 4 pipeline stages strictly in integer basis points with cascading fail-closed
/// rules: `Backtesting` -> `ModelTraining`, and `PaperTrading` -> `LiveTrading`.
#[must_use]
pub fn evaluate_four_stage_readiness(
    inputs: &ReadinessInputs,
    cfg: &AnalyticsConfig,
    now: DateTime<Utc>,
) -> [ReadinessSnapshot; 4] {
    let expires_at = now + Duration::seconds(cfg.readiness_cache_ttl_secs as i64);

    // Stage 1: Backtesting
    let mut bt_reasons = Vec::new();
    if inputs.silver_coverage_bps < cfg.backtesting_min_coverage_bps {
        bt_reasons.push(format!(
            "silver coverage {} bps < {} bps floor",
            inputs.silver_coverage_bps, cfg.backtesting_min_coverage_bps
        ));
    }
    if inputs.unresolved_tier_a_silent_stalls > 0 {
        bt_reasons.push(format!(
            "{} unresolved Tier-A SilentFeedStall gaps",
            inputs.unresolved_tier_a_silent_stalls
        ));
    }
    if !inputs.coverage_hash_valid {
        bt_reasons.push("missing or invalid coverage_hash".to_string());
    }
    let bt_verdict = if bt_reasons.is_empty() {
        ReadinessVerdict::Pass
    } else {
        ReadinessVerdict::FailClosed
    };

    // Stage 2: Model Training (cascades from Backtesting!)
    let mut mt_reasons = Vec::new();
    if bt_verdict != ReadinessVerdict::Pass {
        mt_reasons.push("upstream Backtesting gate is FailClosed".to_string());
    }
    if inputs.real_and_hist_share_bps < cfg.training_min_real_share_bps {
        mt_reasons.push(format!(
            "LIVE_REAL+HIST_REAL share {} bps < {} bps",
            inputs.real_and_hist_share_bps, cfg.training_min_real_share_bps
        ));
    }
    if inputs.training_full_synth_rows > 0 {
        mt_reasons.push(format!(
            "FULL_SYNTH rows ({}) prohibited in model training",
            inputs.training_full_synth_rows
        ));
    }
    if inputs.option_chain_atm10_bps < cfg.min_option_chain_atm10_bps {
        mt_reasons.push(format!(
            "ATM ± 10 option chain {} bps < {} bps",
            inputs.option_chain_atm10_bps, cfg.min_option_chain_atm10_bps
        ));
    }
    if inputs.unacked_float16_sat_count > cfg.max_float16_sat_count {
        mt_reasons.push(format!(
            "{} unacknowledged Float16 saturation events",
            inputs.unacked_float16_sat_count
        ));
    }
    let mt_verdict = if mt_reasons.is_empty() {
        ReadinessVerdict::Pass
    } else {
        ReadinessVerdict::FailClosed
    };

    // Stage 3: Paper Trading
    let mut pt_reasons = Vec::new();
    if !inputs.premarket_check_fresh {
        pt_reasons.push("08:40 IST pre-market readiness check is stale/missing".to_string());
    }
    if !inputs.active_universe_loaded {
        pt_reasons.push("active universe snapshot not loaded".to_string());
    }
    if inputs.max_broker_ws_heartbeat_age_secs > cfg.max_ws_heartbeat_age_secs {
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

    // Stage 4: Live Trading (cascades from Paper Trading!)
    let mut lt_reasons = Vec::new();
    if pt_verdict != ReadinessVerdict::Pass {
        lt_reasons.push("upstream Paper Trading gate is FailClosed".to_string());
    }
    if inputs.open_p0_p1_gaps > 0 {
        lt_reasons.push(format!(
            "{} open P0/P1 data gaps across brokers",
            inputs.open_p0_p1_gaps
        ));
    }
    if !inputs.host_session_lock_valid {
        lt_reasons.push("host_session_locks is not ActivePrimary".to_string());
    }
    if !inputs.live_broker_account_state_fresh {
        lt_reasons.push("LiveBrokerAccountState is stale (> 30s)".to_string());
    }
    let lt_verdict = if lt_reasons.is_empty() {
        ReadinessVerdict::Pass
    } else {
        ReadinessVerdict::FailClosed
    };

    let mk = |stage, verdict, blocking_reasons| ReadinessSnapshot {
        eval_id: Uuid::now_v7(),
        stage,
        verdict,
        blocking_reasons,
        evaluated_at: now,
        expires_at,
        snapshot_hash: inputs.snapshot_hash,
    };

    [
        mk(PipelineStage::Backtesting, bt_verdict, bt_reasons),
        mk(PipelineStage::ModelTraining, mt_verdict, mt_reasons),
        mk(PipelineStage::PaperTrading, pt_verdict, pt_reasons),
        mk(PipelineStage::LiveTrading, lt_verdict, lt_reasons),
    ]
}

/// Persist readiness verdicts to Valkey (`tf:c23:readiness:{stage}`) with strict TTL ceiling.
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

        // 1. Missing cache entry evaluates strictly to FailClosed!
        let missing =
            read_cached_verdict_fail_closed(&cache, PipelineStage::LiveTrading, now).await;
        assert_eq!(missing.verdict, ReadinessVerdict::FailClosed);

        // 2. All green -> all 4 stages Pass and cache cleanly.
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

        // 3. Expired snapshot evaluates strictly to FailClosed!
        let expired = read_cached_verdict_fail_closed(
            &cache,
            PipelineStage::LiveTrading,
            now + Duration::seconds(cfg.readiness_cache_ttl_secs as i64 + 1),
        )
        .await;
        assert_eq!(expired.verdict, ReadinessVerdict::FailClosed);

        // 4. Cascading block: Backtesting failure automatically blocks ModelTraining!
        let mut bt_fail = green_inputs();
        bt_fail.silver_coverage_bps = 9_500;
        let res_bt = evaluate_four_stage_readiness(&bt_fail, &cfg, now);
        assert_eq!(res_bt[0].verdict, ReadinessVerdict::FailClosed);
        assert_eq!(res_bt[1].verdict, ReadinessVerdict::FailClosed);
        assert_eq!(res_bt[2].verdict, ReadinessVerdict::Pass);
        assert_eq!(res_bt[3].verdict, ReadinessVerdict::Pass);

        // 5. Cascading block: PaperTrading failure automatically blocks LiveTrading!
        let mut pt_fail = green_inputs();
        pt_fail.max_broker_ws_heartbeat_age_secs = 45;
        let res_pt = evaluate_four_stage_readiness(&pt_fail, &cfg, now);
        assert_eq!(res_pt[2].verdict, ReadinessVerdict::FailClosed);
        assert_eq!(res_pt[3].verdict, ReadinessVerdict::FailClosed);
    }
}
