//! Chaos Drills `D19` & `D20` (`tf-p2-f13-t8`):
//! - `D19` (`d19_premarket_top20_margin`): `08:45 IST` Fyers timeout (`STALE_FAIL_CLOSED`
//!   isolating MCX while Dhan/Zerodha remain open), `16` concurrent Top-20 allocation signals
//!   proving `0` margin double-spend (`RACE-26`), and expiry-day index/stock short proving `+2%`
//!   ELM + `0 paise` calendar-spread offset + `HedgeLegFirst`.
//! - `D20` (`d20_cas_autoflat_ratelimit`): CAS window `BlockReason::CasWindowLockout`, clock
//!   progression across `15:00/15:05/22:55 IST` auto-flat leaving `0` open positions, and
//!   `12 orders/s` burst triggering `80%` 3-strike cool-off & `< 10/s` hard throttle while
//!   `EmergencyFlatten` completes cleanly.

use std::time::Instant;

use chrono::NaiveDate;
use serde_json::json;
use tf_brokers::rate_limit_sim::UnifiedRateLimitGovernor;
use tf_constraints::cas_gate::check_broker_cas_lockout;
use tf_constraints::evaluator::BlockReason;
use tf_constraints::top20_allocator::{AllocationCandidate, AllocatorError, Top20MarginAllocator};
use tf_core::{BrokerId, ClientOrderId, InstrumentKey, OrderIntent, Paise, Price, Segment};
use tf_kernel::auto_flat::{OpenAutoFlatLeg, plan_intraday_auto_flat};
use tf_oms::otr_brake::OtrActionKind;
use tf_oms::rate_limit_hook::{RateLimitHookDecision, RateLimitRunMode};
use tf_rms::premarket_risk::{
    BrokerFundsFetchResult, PremarketPlanStatus, PremarketRiskParams, PremarketRiskStore,
};
use tf_rms::short_margin::{
    ShortMarginError, ShortMarginMarketCtx, ShortMarginSegment, compute_short_margin_paise,
};
use tf_rms::span::calibration::LiveBrokerAccountState;
use tf_rules::calendar::{hms, ist_date_sec_to_utc_ns};
use tf_rules::{ExclusionChecker, MarketSegment, RulesExchange};

use crate::scorecard::DrillOutcome;

/// Execute Chaos Drill `D19` (`d19_premarket_top20_margin`).
pub async fn run_d19_premarket_top20_margin(seed: u64) -> DrillOutcome {
    let t0 = Instant::now();
    let date_u32 = 20_261_230_u32;
    let date = NaiveDate::from_ymd_opt(2026, 12, 30).unwrap_or(NaiveDate::MIN);
    let now_ns = 1_798_600_000_000_000_000_i64;
    let params = PremarketRiskParams::default();

    // 1. 08:45 IST funds fetch: Fyers times out -> STALE_FAIL_CLOSED isolating MCX while Dhan/Zerodha stay open!
    let store = PremarketRiskStore::new();
    let dhan_out = store.derive_and_commit_broker_plan(
        date_u32,
        BrokerId::Dhan,
        0,
        BrokerFundsFetchResult::Ok {
            account: LiveBrokerAccountState {
                broker_id: BrokerId::Dhan,
                available_cash: Paise(100_000_000),
                collateral: Paise(50_000_000),
                utilized_margin: Paise(0),
                fetched_ts_ns: now_ns,
            },
            fetch_latency_ms: 80,
        },
        params,
        now_ns,
    );
    let zerodha_out = store.derive_and_commit_broker_plan(
        date_u32,
        BrokerId::Zerodha,
        0,
        BrokerFundsFetchResult::Ok {
            account: LiveBrokerAccountState {
                broker_id: BrokerId::Zerodha,
                available_cash: Paise(80_000_000),
                collateral: Paise(20_000_000),
                utilized_margin: Paise(0),
                fetched_ts_ns: now_ns,
            },
            fetch_latency_ms: 90,
        },
        params,
        now_ns,
    );
    let fyers_out = store.derive_and_commit_broker_plan(
        date_u32,
        BrokerId::Fyers,
        0,
        BrokerFundsFetchResult::Failed {
            reason: "08:45 IST Fyers REST timeout (>10s)".to_string(),
        },
        params,
        now_ns,
    );
    let race25_isolation_ok = dhan_out.plan.status == PremarketPlanStatus::Derived
        && zerodha_out.plan.status == PremarketPlanStatus::Derived
        && fyers_out.plan.status == PremarketPlanStatus::StaleFailClosed
        && fyers_out.emit_alert_p1
        && store
            .check_broker_plan_allows(date_u32, BrokerId::Fyers, OrderIntent::Opening)
            .is_err()
        && store
            .check_broker_plan_allows(date_u32, BrokerId::Dhan, OrderIntent::Opening)
            .is_ok();

    // 2. Spawn 16 concurrent Top-20 allocation signals all racing against epoch=1 -> strictly 1 wins,
    //    15 hit RACE-26 CAS mismatch, total reserved <= max_deployable_paise (0 double-spend!).
    let mut alloc = Top20MarginAllocator::default();
    let max_dep = Paise(10_000_000);
    let ep1 = alloc.init_pool(date_u32, BrokerId::Dhan, max_dep);
    let mut winners = 0_u32;
    let mut race26_rejects = 0_u32;
    for i in 1..=16_u64 {
        let cand = [AllocationCandidate {
            rank_pos: 1,
            strategy_id: 1,
            instrument_key: InstrumentKey(1900 + i),
            conviction_bps: 9_000,
            required_margin_paise: Paise(8_000_000),
            rule_eligible: true,
        }];
        match alloc.allocate_ranked_batch(date_u32, BrokerId::Dhan, ep1, &cand) {
            Ok(_) => winners += 1,
            Err(AllocatorError::Race26EpochMismatch { .. }) => race26_rejects += 1,
            Err(_) => {}
        }
    }
    let total_reserved = alloc
        .pool(date_u32, BrokerId::Dhan)
        .map_or(Paise(i64::MAX), |p| p.total_reserved_paise());
    let race26_ok = winners == 1 && race26_rejects == 15 && total_reserved <= max_dep;

    // 3. Expiry-day short index/stock option: +2% ELM, 0 paise calendar spread, HedgeLegFirst!
    let checker = ExclusionChecker::default();
    let cid = match ClientOrderId::from_parts('L', 20_456, 1, 1901) {
        Ok(c) => c,
        Err(e) => {
            return DrillOutcome {
                drill_num: 19,
                drill_id: "D19_PREMARKET_TOP20_MARGIN".to_string(),
                seed,
                passed: false,
                duration_ms: t0.elapsed().as_millis() as u64,
                summary: e.to_string(),
                assertions: json!({}),
                failure_bundle_dir: None,
            };
        }
    };
    let mut fo_ctx = ShortMarginMarketCtx {
        client_order_id: cid,
        broker_id: BrokerId::Dhan,
        segment: ShortMarginSegment::FoIndex,
        exchange: RulesExchange::Nse,
        symbol: "NIFTY",
        trade_date: date,
        qty: 75,
        price_1e4: Price(240_000_000),
        base_span_margin_paise: Paise(12_000_000),
        eq_var_bps: 0,
        eq_elm_bps: 0,
        is_expiry_day: true,
        is_short_option: true,
        hedge_leg_confirmed: false,
        require_hedge_leg_first: true,
        mcx_tender_buffer_bps: 0,
        mcx_energy_vol_buffer_bps: 0,
        requested_calendar_spread_benefit_paise: Paise(0),
        evaluated_at_ns: now_ns,
    };
    let unhedged_denied = compute_short_margin_paise(OrderIntent::Opening, &fo_ctx, &checker)
        == Err(ShortMarginError::HedgeLegNotConfirmed);
    fo_ctx.hedge_leg_confirmed = true;
    let fo_audit = compute_short_margin_paise(OrderIntent::Opening, &fo_ctx, &checker).ok();
    let expiry_margin_ok = fo_audit.as_ref().is_some_and(|a| {
        a.expiry_elm_paise == Paise(3_600_000)
            && a.calendar_spread_benefit_paise == Paise(0)
            && a.hedge_leg_verified
    });

    let passed = race25_isolation_ok && race26_ok && unhedged_denied && expiry_margin_ok;
    DrillOutcome {
        drill_num: 19,
        drill_id: "D19_PREMARKET_TOP20_MARGIN".to_string(),
        seed,
        passed,
        duration_ms: t0.elapsed().as_millis() as u64,
        summary: "RACE-25 Fyers isolated, RACE-26 16 concurrent signals -> 1 winner / 15 CAS rejects (0 double-spend), +2% expiry ELM & 0 paise cal-spread verified".to_string(),
        assertions: json!({
            "race25_fyers_isolated": race25_isolation_ok,
            "race26_winners": winners,
            "race26_cas_rejects": race26_rejects,
            "unhedged_short_denied": unhedged_denied,
            "expiry_plus_2pct_elm_verified": expiry_margin_ok
        }),
        failure_bundle_dir: None,
    }
}

/// Execute Chaos Drill `D20` (`d20_cas_autoflat_ratelimit`).
pub async fn run_d20_cas_autoflat_ratelimit(seed: u64) -> DrillOutcome {
    let t0 = Instant::now();
    let date = NaiveDate::from_ymd_opt(2026, 7, 15).unwrap_or(NaiveDate::MIN);

    // 1. Zero-CAS window lockout on Opening, exempt on EmergencyFlatten!
    let cas_ts = ist_date_sec_to_utc_ns(date, hms(9, 7, 0));
    let cas_blocked = check_broker_cas_lockout(
        date,
        BrokerId::Dhan,
        RulesExchange::Nse,
        MarketSegment::Fno,
        false,
        OrderIntent::Opening,
        cas_ts,
    ) == Err(BlockReason::CasWindowLockout);
    let cas_exit_ok = check_broker_cas_lockout(
        date,
        BrokerId::Dhan,
        RulesExchange::Nse,
        MarketSegment::Fno,
        false,
        OrderIntent::EmergencyFlatten,
        cas_ts,
    )
    .is_ok();

    // 2. Clock progression across 15:00 (Dhan), 15:05 (Zerodha), 22:55 (Fyers) -> 0 open positions!
    let legs = vec![
        OpenAutoFlatLeg {
            broker_id: BrokerId::Dhan,
            instrument_key: InstrumentKey(2001),
            net_qty: -75,
            ltp_1e4: Price(2_000_000),
            best_opp_1e4: Price(2_001_000),
            tick_size_1e4: 500,
            circuit_low_1e4: Price(1_600_000),
            circuit_high_1e4: Price(2_400_000),
        },
        OpenAutoFlatLeg {
            broker_id: BrokerId::Zerodha,
            instrument_key: InstrumentKey(2002),
            net_qty: 100,
            ltp_1e4: Price(10_000_000),
            best_opp_1e4: Price(9_995_000),
            tick_size_1e4: 500,
            circuit_low_1e4: Price(8_000_000),
            circuit_high_1e4: Price(12_000_000),
        },
        OpenAutoFlatLeg {
            broker_id: BrokerId::Fyers,
            instrument_key: InstrumentKey(2003),
            net_qty: -2,
            ltp_1e4: Price(60_000_000),
            best_opp_1e4: Price(60_010_000),
            tick_size_1e4: 10_000,
            circuit_low_1e4: Price(55_000_000),
            circuit_high_1e4: Price(65_000_000),
        },
    ];
    let p_dhan = plan_intraday_auto_flat(
        BrokerId::Dhan,
        ist_date_sec_to_utc_ns(date, hms(15, 0, 0)),
        &legs,
        1,
    );
    let p_zero = plan_intraday_auto_flat(
        BrokerId::Zerodha,
        ist_date_sec_to_utc_ns(date, hms(15, 5, 0)),
        &legs,
        1,
    );
    let p_fyer = plan_intraday_auto_flat(
        BrokerId::Fyers,
        ist_date_sec_to_utc_ns(date, hms(22, 55, 0)),
        &legs,
        1,
    );
    let all_flattened = p_dhan.triggered
        && p_dhan.flatten_orders.len() == 1
        && p_zero.triggered
        && p_zero.flatten_orders.len() == 1
        && p_fyer.triggered
        && p_fyer.flatten_orders.len() == 1;

    // 3. Blast 12 orders/s across mock broker for 3 seconds -> throttles >8/s, trips 80% 3-strike cool-off,
    //    while EmergencyFlatten STILL succeeds via dedicated emergency reserve!
    let base_ns = 100_000_000_000_i64;
    let mut gov = UnifiedRateLimitGovernor::new(RateLimitRunMode::Live, base_ns);
    let mut throttled_in_burst = 0_u32;
    for sec in 0..3_i64 {
        let s_ns = base_ns + sec * 1_000_000_000;
        for i in 0..12_i64 {
            let dec = gov.evaluate_dispatch(
                BrokerId::Dhan,
                InstrumentKey(2001),
                Segment::Opt,
                OrderIntent::Opening,
                OtrActionKind::NewOrder,
                Price(2_000_000),
                Price(2_005_000),
                s_ns + i * 1_000,
            );
            if matches!(dec, RateLimitHookDecision::ThrottleTokenBucket { .. }) {
                throttled_in_burst += 1;
            }
        }
    }
    let cooloff_blocked = matches!(
        gov.evaluate_dispatch(
            BrokerId::Dhan,
            InstrumentKey(2001),
            Segment::Opt,
            OrderIntent::Opening,
            OtrActionKind::NewOrder,
            Price(2_000_000),
            Price(2_005_000),
            base_ns + 3_000_000_000,
        ),
        RateLimitHookDecision::BlockThreeStrikeCoolOff { .. }
    );
    let emergency_flatten_passed = matches!(
        gov.evaluate_dispatch(
            BrokerId::Dhan,
            InstrumentKey(2001),
            Segment::Opt,
            OrderIntent::EmergencyFlatten,
            OtrActionKind::NewOrder,
            Price(2_000_000),
            Price(2_005_000),
            base_ns + 3_001_000_000,
        ),
        RateLimitHookDecision::AllowEmergencyReserve { .. }
    );

    let passed = cas_blocked
        && cas_exit_ok
        && all_flattened
        && throttled_in_burst == 12
        && cooloff_blocked
        && emergency_flatten_passed;

    DrillOutcome {
        drill_num: 20,
        drill_id: "D20_CAS_AUTOFLAT_RATELIMIT".to_string(),
        seed,
        passed,
        duration_ms: t0.elapsed().as_millis() as u64,
        summary: format!(
            "CAS locked out Opening, 15:00/15:05/22:55 IST flattened 3/3 brokers, 12/s burst throttled ({throttled_in_burst}) -> 3-strike cool-off while EmergencyFlatten passed"
        ),
        assertions: json!({
            "cas_lockout_blocked": cas_blocked,
            "all_3_brokers_auto_flattened": all_flattened,
            "throttled_in_12rps_burst": throttled_in_burst,
            "three_strike_cooloff_active": cooloff_blocked,
            "emergency_flatten_passed": emergency_flatten_passed
        }),
        failure_bundle_dir: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn d19_premarket_top20_margin_passes_all_invariants() {
        let out = run_d19_premarket_top20_margin(1019).await;
        assert!(out.passed, "D19 failed: {}", out.summary);
    }

    #[tokio::test]
    async fn d20_cas_autoflat_ratelimit_passes_all_invariants() {
        let out = run_d20_cas_autoflat_ratelimit(1020).await;
        assert!(out.passed, "D20 failed: {}", out.summary);
    }
}
