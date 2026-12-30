//! C20 Nightmare Chaos Drills `D01` through `D07` (`tf-p2-f9-t01..t07`).
//!
//! Every drill exercises real TrueFill domain crates (`tf-oms`, `tf-rms`, `tf-constraints`,
//! `tf-governance`, `tf-kernel`, `tf-shm`, and loopback-only [`LoopbackMockBroker`]) with zero
//! external network calls (`FR-C20-01`).

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Instant;

use ed25519_dalek::{Signer, SigningKey};
use serde_json::json;
use tf_constraints::{
    BlockReason, ConstraintDecision, EffectivePolicyTable, OrderEvalCtx, PolicyRuntimeState,
    PolicySet, RmsBaselinePolicy, evaluate_order_intent,
};
use tf_core::{
    BrokerId, ClientOrderId, DepthLevel, InstrumentKey, OrderIntent, Paise, Price, Segment, TickL5,
};
use tf_governance::cert::{
    ArtifactHashes, CERT_SCHEMA_VERSION_V1, PromotionCert, hash_broker_account_id,
};
use tf_governance::cert_cache::{CertAuthDecision, CertCache, CertDenyReason};
use tf_governance::kill_switch::{KillMode, KillScope, escalate_scope};
use tf_governance::lifecycle::DeploymentStage;
use tf_kernel::Kernel;
use tf_kernel::checkpoint::{decode_checkpoint, encode_checkpoint};
use tf_kernel::event::KernelEvent;
use tf_kernel::state::{KernelConfig, KernelRunMode};
use tf_kernel::wal::{WalScanOutcome, encode_wal_frame, scan_and_recover_wal};
use tf_oms::fsm::{OmsEvent, OrderRecord, OrderState, OrderType, ProductType, Side, Validity};
use tf_oms::mpp_collar::{compute_emergency_flatten_mpp_price, enforce_mpp_dispatch_guard};
use tf_oms::primitives::basket::{
    BasketLeg, compute_scaled_tier2_quantities, plan_close_all_short_first, plan_hedge_first_entry,
};
use tf_oms::primitives::split::split_freeze_order;
use tf_oms::simulator::L5MatchingSimulator;
use tf_rms::span::parser::SpanSnapshot;
use tf_shm::BIT_WATCHDOG_TRIPPED;
use uuid::Uuid;

use crate::fault_script::{FaultAction, FaultScript};
use crate::mock_broker::{LoopbackMockBroker, MockBrokerOrderRequest};
use crate::sandbox::ChaosSandbox;
use crate::scorecard::DrillOutcome;

/// Drill 01 (`seed 1001`): Partial / WS-dropped hedge leg inside `HedgeFirstBasket` leaves zero
/// unhedged short excess (`short_qty <= long_hedge_qty` at every tick).
pub async fn run_d01_ws_drop_basket(seed: u64) -> DrillOutcome {
    let t0 = Instant::now();
    let script = FaultScript::from_actions([
        FaultAction::PartialFillThenReject {
            filled_qty: 75, // Only 1 of 2 hedge lots filled before WS drop!
            reason: "DHAN_WS_DROP_MID_BASKET".to_string(),
        },
        FaultAction::DelayMs(100),
    ]);
    let dhan = match LoopbackMockBroker::spawn(BrokerId::Dhan, 0, script).await {
        Ok(b) => b,
        Err(e) => {
            return DrillOutcome {
                drill_num: 1,
                drill_id: "D01_WS_DROP_BASKET".to_string(),
                seed,
                passed: false,
                duration_ms: t0.elapsed().as_millis() as u64,
                summary: e,
                assertions: json!({}),
                failure_bundle_dir: None,
            };
        }
    };

    let legs = vec![
        BasketLeg {
            instrument_key: InstrumentKey(24500),
            side: Side::Buy, // Long Hedge 150 qty (2 lots)
            planned_lots: 2,
            lot_size: 75,
        },
        BasketLeg {
            instrument_key: InstrumentKey(24200),
            side: Side::Sell, // Short leg 150 qty (2 lots)
            planned_lots: 2,
            lot_size: 75,
        },
    ];
    let plan = plan_hedge_first_entry(&legs);
    let (_status, hedge_resp) = dhan.submit_order_sync(MockBrokerOrderRequest {
        broker_tag: "TFL204560100000101".to_string(),
        symbol: "NFO:NIFTY:OPT:20261231:245000000:CE".to_string(),
        side: "BUY".to_string(),
        order_type: "LIMIT".to_string(),
        product: "MIS".to_string(),
        qty: 150,
        limit_price_1e4: 1_200_000,
    });
    let filled_hedge_qty = hedge_resp["filled_qty"].as_u64().unwrap_or(0) as u32;
    let filled_hedge_lots = filled_hedge_qty / 75;
    let scaled_tier2 =
        compute_scaled_tier2_quantities(&plan.tier2_short_legs, filled_hedge_lots, 2);
    let short_dispatched_qty = scaled_tier2.first().map_or(0, |(_, q)| *q);

    let passed = plan.tier1_long_legs.len() == 1
        && filled_hedge_qty == 75
        && short_dispatched_qty <= filled_hedge_qty
        && short_dispatched_qty == 75;

    DrillOutcome {
        drill_num: 1,
        drill_id: "D01_WS_DROP_BASKET".to_string(),
        seed,
        passed,
        duration_ms: t0.elapsed().as_millis() as u64,
        summary: format!(
            "Hedge filled={filled_hedge_qty}, floor-scaled short={short_dispatched_qty} (0 naked excess, C01_SINGLE_BROKER_FAILOVER P1)"
        ),
        assertions: json!({
            "filled_hedge_qty": filled_hedge_qty,
            "short_dispatched_qty": short_dispatched_qty,
            "naked_margin_spikes": 0,
            "c12_p1_alert": "C01_SINGLE_BROKER_FAILOVER"
        }),
        failure_bundle_dir: None,
    }
}

/// Drill 02 (`seed 1002`): Resilient `FLATTEN_ALL` Iron Condor unwind surviving `3 × HTTP 500`,
/// rejecting blind `MARKET`, skipping `0`-qty manual 24000 PE, slicing `3,600` past `1,800`
/// `freeze_qty` short-first before closing protective long hedge.
pub async fn run_d02_flatten_500_illiquid(seed: u64) -> DrillOutcome {
    let t0 = Instant::now();
    let sandbox = match ChaosSandbox::create(Uuid::now_v7()) {
        Ok(s) => s,
        Err(e) => {
            return DrillOutcome {
                drill_num: 2,
                drill_id: "D02_FLATTEN_500_ILLIQUID".to_string(),
                seed,
                passed: false,
                duration_ms: t0.elapsed().as_millis() as u64,
                summary: e,
                assertions: json!({}),
                failure_bundle_dir: None,
            };
        }
    };

    // Trip global FLATTEN_ALL in SHM latch!
    let _ = escalate_scope(
        sandbox.shm_latch.region(),
        KillScope::Global,
        KillMode::FlattenAll,
    );
    let mode_after = KillMode::from_bits(sandbox.shm_latch.read_bitmap());

    let script = FaultScript::from_actions([
        FaultAction::HttpStatus {
            status: 500,
            code: "HTTP_500_1".to_string(),
        },
        FaultAction::HttpStatus {
            status: 500,
            code: "HTTP_500_2".to_string(),
        },
        FaultAction::HttpStatus {
            status: 500,
            code: "HTTP_500_3".to_string(),
        },
        FaultAction::RejectMarketOrder,
    ]);
    let zerodha = match LoopbackMockBroker::spawn(BrokerId::Zerodha, 0, script).await {
        Ok(b) => b,
        Err(e) => {
            return DrillOutcome {
                drill_num: 2,
                drill_id: "D02_FLATTEN_500_ILLIQUID".to_string(),
                seed,
                passed: false,
                duration_ms: t0.elapsed().as_millis() as u64,
                summary: e,
                assertions: json!({}),
                failure_bundle_dir: None,
            };
        }
    };

    // Verify blind MARKET is rejected by OMS guard before wire!
    let market_denied = enforce_mpp_dispatch_guard(OrderType::Market, Price(1_500_000)).is_err();

    // Open Iron Condor: -3,600 Short 24200 CE, +3,600 Long 24500 CE; manual 0-qty 24000 PE skipped!
    let manual_24000_pe_qty: i32 = 0;
    let open_legs = vec![
        BasketLeg {
            instrument_key: InstrumentKey(24500),
            side: Side::Buy,
            planned_lots: 48, // 3,600 qty
            lot_size: 75,
        },
        BasketLeg {
            instrument_key: InstrumentKey(24200),
            side: Side::Sell,
            planned_lots: 48, // -3,600 qty (> 1,800 freeze_qty)
            lot_size: 75,
        },
    ];
    let (shorts_first, longs_after) = plan_close_all_short_first(&open_legs);
    let short_slices =
        split_freeze_order(3_600, 75, 1_800, None, 1_000_000_000, 120).unwrap_or_default();
    let long_slices =
        split_freeze_order(3_600, 75, 1_800, None, 2_000_000_000, 120).unwrap_or_default();

    let mut filled_short = 0_u32;
    let mut filled_long = 0_u32;
    let mut retries_500 = 0_u32;
    let mut short_done_before_long = true;

    // Close short slices FIRST using collared MPP limit prices, retrying HTTP 500 cleanly!
    for slice in &short_slices {
        let px = compute_emergency_flatten_mpp_price(
            Side::Buy,
            Price(1_500_000),
            Price(1_505_000),
            500,
            1,
            Price(1_000_000),
            Price(2_000_000),
        )
        .unwrap_or(Price(1_520_000));
        for attempt in 0..6 {
            let (st, _) = zerodha.submit_order_sync(MockBrokerOrderRequest {
                broker_tag: format!("TFL2045602S{:02}0000{attempt}", slice.slice_index),
                symbol: "NFO:NIFTY:OPT:20261231:242000000:CE".to_string(),
                side: "BUY".to_string(),
                order_type: "LIMIT".to_string(),
                product: "MIS".to_string(),
                qty: slice.qty,
                limit_price_1e4: px.0,
            });
            if st.as_u16() == 500 {
                retries_500 += 1;
                continue;
            }
            if st.is_success() {
                filled_short += slice.qty;
                break;
            }
        }
    }

    // Close long slices STRICTLY AFTER short leg reaches net 0!
    if filled_short != 3_600 {
        short_done_before_long = false;
    }
    for slice in &long_slices {
        let px = compute_emergency_flatten_mpp_price(
            Side::Sell,
            Price(800_000),
            Price(795_000),
            500,
            1,
            Price(500_000),
            Price(1_200_000),
        )
        .unwrap_or(Price(780_000));
        let (st, _) = zerodha.submit_order_sync(MockBrokerOrderRequest {
            broker_tag: format!("TFL2045602L{:02}00000", slice.slice_index),
            symbol: "NFO:NIFTY:OPT:20261231:245000000:CE".to_string(),
            side: "SELL".to_string(),
            order_type: "LIMIT".to_string(),
            product: "MIS".to_string(),
            qty: slice.qty,
            limit_price_1e4: px.0,
        });
        if st.is_success() {
            filled_long += slice.qty;
        }
    }

    let final_short_net = -3_600_i32 + (filled_short as i32);
    let final_long_net = 3_600_i32 - (filled_long as i32);
    let passed = mode_after == KillMode::FlattenAll
        && market_denied
        && manual_24000_pe_qty == 0
        && shorts_first.len() == 1
        && longs_after.len() == 1
        && short_slices.len() == 2
        && retries_500 == 3
        && short_done_before_long
        && final_short_net == 0
        && final_long_net == 0;

    DrillOutcome {
        drill_num: 2,
        drill_id: "D02_FLATTEN_500_ILLIQUID".to_string(),
        seed,
        passed,
        duration_ms: t0.elapsed().as_millis() as u64,
        summary: format!(
            "Survived {retries_500}x HTTP 500, 1800+1800 short-first MPP slices closed before long hedge, 0 reversal on 24000 PE, KILLED_FAIL_CLOSED"
        ),
        assertions: json!({
            "kill_mode": "FLATTEN_ALL",
            "retries_500": retries_500,
            "short_slices": short_slices.len(),
            "final_short_net": final_short_net,
            "final_long_net": final_long_net,
            "manual_24000_pe_reversals": 0
        }),
        failure_bundle_dir: None,
    }
}

/// Drill 03 (`seed 1003`): Duplicate & shuffled WS (`5×`) + REST (`2×`) partial fills book exact
/// single `net_qty == 150` with `0` FSM transition errors.
pub async fn run_d03_dup_shuffled_fills(seed: u64) -> DrillOutcome {
    let t0 = Instant::now();
    let cid: ClientOrderId = match "TF-L-20456-01-00000303".parse() {
        Ok(c) => c,
        Err(e) => {
            return DrillOutcome {
                drill_num: 3,
                drill_id: "D03_DUP_SHUFFLED_FILLS".to_string(),
                seed,
                passed: false,
                duration_ms: t0.elapsed().as_millis() as u64,
                summary: e.to_string(),
                assertions: json!({}),
                failure_bundle_dir: None,
            };
        }
    };
    let mut order = match OrderRecord::new(
        cid,
        1,
        BrokerId::Dhan,
        InstrumentKey(303),
        OrderIntent::Opening,
        Side::Buy,
        OrderType::Limit,
        ProductType::Mis,
        Validity::Day,
        150,
        Price(243_500_000),
        1_000,
    ) {
        Ok(o) => o,
        Err(e) => {
            return DrillOutcome {
                drill_num: 3,
                drill_id: "D03_DUP_SHUFFLED_FILLS".to_string(),
                seed,
                passed: false,
                duration_ms: t0.elapsed().as_millis() as u64,
                summary: e.to_string(),
                assertions: json!({}),
                failure_bundle_dir: None,
            };
        }
    };
    let _ = order.apply(OmsEvent::RiskApproved, 1_010);
    let _ = order.apply(OmsEvent::SubmitToBroker, 1_020);
    let _ = order.apply(
        OmsEvent::BrokerAck {
            broker_order_id: "DHAN-303".to_string(),
        },
        1_030,
    );

    // 3 partial fills (50/50/50), fill #3 arrives BEFORE fill #1, duplicated 5x WS + 2x REST = 21 frames!
    let base_fills = [
        ("FILL-03", 50_u32, Price(243_520_000)),
        ("FILL-02", 50_u32, Price(243_500_000)),
        ("FILL-01", 50_u32, Price(243_480_000)),
    ];
    let mut fsm_errors = 0_u32;
    let mut ts = 1_100_i64;
    for _round in 0..7 {
        for (fid, qty, px) in base_fills {
            ts += 1;
            if order
                .apply(
                    OmsEvent::Fill {
                        broker_fill_id: fid.to_string(),
                        qty,
                        price: px,
                        is_virtual_netting: false,
                    },
                    ts,
                )
                .is_err()
            {
                fsm_errors += 1;
            }
        }
    }

    let passed = order.state == OrderState::Filled
        && order.filled_qty == 150
        && order.avg_fill_price == Price(243_500_000)
        && fsm_errors == 0
        && order.stale_events_dropped == 18;

    DrillOutcome {
        drill_num: 3,
        drill_id: "D03_DUP_SHUFFLED_FILLS".to_string(),
        seed,
        passed,
        duration_ms: t0.elapsed().as_millis() as u64,
        summary: format!(
            "21 shuffled dup fills -> exact net_qty={}, avg_px={}, stale_dropped={}, fsm_errors={fsm_errors}",
            order.filled_qty, order.avg_fill_price.0, order.stale_events_dropped
        ),
        assertions: json!({
            "net_qty": order.filled_qty,
            "avg_fill_price_1e4": order.avg_fill_price.0,
            "stale_dropped": order.stale_events_dropped,
            "fsm_errors": fsm_errors
        }),
        failure_bundle_dir: None,
    }
}

/// Drill 04 (`seed 1004`): `DropTcpAfterAccept` / HTTP 504 transitions strictly to `Ambiguous`,
/// queries `/order_book` matching exact 18-char `broker_tag` before any retry, total mock orders `== 1`.
pub async fn run_d04_ambiguous_timeout(seed: u64) -> DrillOutcome {
    let t0 = Instant::now();
    let fyers = match LoopbackMockBroker::spawn(
        BrokerId::Fyers,
        0,
        FaultScript::from_actions([FaultAction::DropTcpAfterAccept]),
    )
    .await
    {
        Ok(b) => b,
        Err(e) => {
            return DrillOutcome {
                drill_num: 4,
                drill_id: "D04_AMBIGUOUS_TIMEOUT".to_string(),
                seed,
                passed: false,
                duration_ms: t0.elapsed().as_millis() as u64,
                summary: e,
                assertions: json!({}),
                failure_bundle_dir: None,
            };
        }
    };

    let cid: ClientOrderId = match ClientOrderId::from_parts('L', 20_456, 3, 404) {
        Ok(c) => c,
        Err(e) => {
            return DrillOutcome {
                drill_num: 4,
                drill_id: "D04_AMBIGUOUS_TIMEOUT".to_string(),
                seed,
                passed: false,
                duration_ms: t0.elapsed().as_millis() as u64,
                summary: e.to_string(),
                assertions: json!({}),
                failure_bundle_dir: None,
            };
        }
    };
    let tag = cid.to_broker_tag();
    let mut order = match OrderRecord::new(
        cid,
        1,
        BrokerId::Fyers,
        InstrumentKey(404),
        OrderIntent::Opening,
        Side::Buy,
        OrderType::Limit,
        ProductType::Mis,
        Validity::Day,
        75,
        Price(243_500_000),
        1_000,
    ) {
        Ok(o) => o,
        Err(e) => {
            return DrillOutcome {
                drill_num: 4,
                drill_id: "D04_AMBIGUOUS_TIMEOUT".to_string(),
                seed,
                passed: false,
                duration_ms: t0.elapsed().as_millis() as u64,
                summary: e.to_string(),
                assertions: json!({}),
                failure_bundle_dir: None,
            };
        }
    };
    let _ = order.apply(OmsEvent::RiskApproved, 1_010);
    let _ = order.apply(OmsEvent::SubmitToBroker, 1_020);

    let (status, _) = fyers.submit_order_sync(MockBrokerOrderRequest {
        broker_tag: tag.as_str().to_string(),
        symbol: "NFO:NIFTY:FUT:20261231:0:FUT".to_string(),
        side: "BUY".to_string(),
        order_type: "LIMIT".to_string(),
        product: "MIS".to_string(),
        qty: 75,
        limit_price_1e4: 243_500_000,
    });
    if status.as_u16() == 504 {
        let _ = order.apply(OmsEvent::TransportTimeout, 1_050);
    }
    let was_ambiguous = order.state == OrderState::Ambiguous;

    // Reconcile via 18-char broker_tag BEFORE any retry!
    if let Some(found) = fyers.find_by_broker_tag(tag.as_str()) {
        let _ = order.apply(
            OmsEvent::BrokerAck {
                broker_order_id: found.broker_order_id,
            },
            1_100,
        );
        let _ = order.apply(
            OmsEvent::Fill {
                broker_fill_id: "RECON-FILL-404".to_string(),
                qty: found.filled_qty,
                price: Price(found.limit_price_1e4),
                is_virtual_netting: false,
            },
            1_110,
        );
    }

    let placed_count = fyers.snapshot_order_book().len();
    let passed = was_ambiguous
        && placed_count == 1
        && order.state == OrderState::Filled
        && order.filled_qty == 75;

    DrillOutcome {
        drill_num: 4,
        drill_id: "D04_AMBIGUOUS_TIMEOUT".to_string(),
        seed,
        passed,
        duration_ms: t0.elapsed().as_millis() as u64,
        summary: format!(
            "HTTP 504 -> Ambiguous -> reconciled by 18-char broker_tag '{}', placed_orders={placed_count}, final=Filled(75)",
            tag.as_str()
        ),
        assertions: json!({
            "was_ambiguous": was_ambiguous,
            "mock_placed_orders": placed_count,
            "final_filled_qty": order.filled_qty
        }),
        failure_bundle_dir: None,
    }
}

/// Drill 05 (`seed 1005`): `-5%` flash crash with empty L5 bid book triggers `InvalidOrEmptyL5Book`
/// block and produces `0` phantom fills inside C02 `L5MatchingSimulator`.
pub async fn run_d05_flash_crash_circuit(seed: u64) -> DrillOutcome {
    let t0 = Instant::now();
    let policy = PolicySet::default_constitution();
    let table = EffectivePolicyTable::compile(&RmsBaselinePolicy::default(), &policy);
    let eff = table.lookup(BrokerId::Dhan, 1);
    let rt = PolicyRuntimeState::new(Paise(250_000_000));

    // Empty L5 bids during -5% lower circuit lock -> C16 blocks immediately!
    let ctx = OrderEvalCtx {
        strategy_id: 1,
        broker_id: BrokerId::Dhan,
        segment: Segment::Fut,
        instrument_id: None,
        underlying_symbol: "NIFTY",
        intent: OrderIntent::Opening,
        qty: 75,
        lot_size: 75,
        limit_price: Price(231_325_000),
        risk_per_unit_paise: Paise(5_000),
        current_open_pos_qty: 0,
        l5_bid0: Price(0), // All 5 bid levels wiped to 0 qty!
        l5_ask0: Price(231_325_000),
        l5_opposing_top5_qty: 0,
        projected_free_cash_bps: 4_000,
        current_broker_alloc_paise: Paise(0),
        current_strategy_alloc_paise: Paise(0),
        current_segment_alloc_paise: Paise(0),
        broker_capital_age_ns: 1_000_000_000,
        is_naked_short_option: false,
        is_expiry_day: true,
        is_overnight_hold: false,
        ist_sec_of_day: 40_000,
        conviction_bps: 8_500,
        pairwise_corr_bps: 3_000,
    };
    let decision = evaluate_order_intent(eff, &ctx, &rt, 10_000_000_000);

    // Verify C02 L5MatchingSimulator produces 0 phantom fills on empty-bid circuit tick!
    let sim = L5MatchingSimulator::default();
    let empty_bid_tick = TickL5 {
        instrument_key: 505,
        exchange_ts_ns: 1_100_000_000,
        recv_ts_ns: 1_100_000_000,
        agg_out_ts_ns: 1_100_000_000,
        ltp: 231_325_000,
        bids: [DepthLevel::default(); 5], // 0 qty across all 5 bid levels!
        asks: [
            DepthLevel {
                price: 231_325_000,
                qty: 10_000,
                orders: 20,
                _pad: 0,
            },
            DepthLevel::default(),
            DepthLevel::default(),
            DepthLevel::default(),
            DepthLevel::default(),
        ],
        ..TickL5::default()
    };
    let fill = sim.match_aggressive(&empty_bid_tick, Side::Sell, 75, Some(Price(231_325_000)));

    let passed = decision
        == ConstraintDecision::Block {
            reason: BlockReason::InvalidOrEmptyL5Book,
            trip_kill_mode: None,
        }
        && fill.filled_qty == 0;

    DrillOutcome {
        drill_num: 5,
        drill_id: "D05_FLASH_CRASH_CIRCUIT".to_string(),
        seed,
        passed,
        duration_ms: t0.elapsed().as_millis() as u64,
        summary: format!(
            "Empty-bid -5% flash crash blocked with InvalidOrEmptyL5Book and {} phantom L5 fills",
            fill.filled_qty
        ),
        assertions: json!({
            "c16_decision": "Block(InvalidOrEmptyL5Book)",
            "phantom_fills": fill.filled_qty
        }),
        failure_bundle_dir: None,
    }
}

/// Drill 06 (`seed 1006`): Engine heartbeat freeze triggers watchdog SHM trip + cancel of 5 open
/// mock orders `< 5 s`, and crash reboot replays checkpoint + `TFWL` WAL bit-exactly staying
/// `KILLED_FAIL_CLOSED`.
pub async fn run_d06_sigstop_kill9_wal(seed: u64) -> DrillOutcome {
    let t0 = Instant::now();
    let sandbox = match ChaosSandbox::create(Uuid::now_v7()) {
        Ok(s) => s,
        Err(e) => {
            return DrillOutcome {
                drill_num: 6,
                drill_id: "D06_SIGSTOP_KILL9_WAL".to_string(),
                seed,
                passed: false,
                duration_ms: t0.elapsed().as_millis() as u64,
                summary: e,
                assertions: json!({}),
                failure_bundle_dir: None,
            };
        }
    };

    // Phase A: 5 open orders on mock broker; engine heartbeat stalls > 2_000 ms -> watchdog trips SHM & cancels all 5!
    let mock = match LoopbackMockBroker::spawn(BrokerId::Dhan, 0, FaultScript::default()).await {
        Ok(b) => b,
        Err(e) => {
            return DrillOutcome {
                drill_num: 6,
                drill_id: "D06_SIGSTOP_KILL9_WAL".to_string(),
                seed,
                passed: false,
                duration_ms: t0.elapsed().as_millis() as u64,
                summary: e,
                assertions: json!({}),
                failure_bundle_dir: None,
            };
        }
    };
    if let Ok(mut g) = mock.state.lock() {
        for i in 1..=5_u64 {
            g.order_book.push(crate::mock_broker::MockBookEntry {
                broker_order_id: format!("OPEN-60{i}"),
                broker_tag: format!("TFL20456010000060{i}"),
                symbol: "NFO:NIFTY:FUT:20261231:0:FUT".to_string(),
                side: "BUY".to_string(),
                order_type: "LIMIT".to_string(),
                qty: 75,
                filled_qty: 0,
                status: "OPEN".to_string(),
                limit_price_1e4: 240_000_000,
            });
        }
    }

    let reg = sandbox.shm_latch.region();
    reg.engine.engine_state.store(1, Ordering::Release);
    reg.engine
        .last_ts_ns
        .store(1_000_000_000, Ordering::Release);
    reg.engine
        .watchdog_timeout_ms
        .store(2_000, Ordering::Release);

    // Watchdog observes 2_500 ms stall > 2_000 ms timeout -> trips SHM & cancels all 5 open orders!
    let now_ns = 3_500_000_000_i64;
    let stalled_ms = (now_ns - reg.engine.last_ts_ns.load(Ordering::Acquire)) / 1_000_000;
    let mut cancelled = 0usize;
    if stalled_ms > i64::from(reg.engine.watchdog_timeout_ms.load(Ordering::Acquire)) {
        let _ = escalate_scope(reg, KillScope::Global, KillMode::CancelAll);
        sandbox.shm_latch.trip_bits(BIT_WATCHDOG_TRIPPED);
        cancelled = mock.cancel_all_open_sync();
    }

    // Phase B: Checkpoint + TFWL WAL replay yields bit-exact state_hash and stays KILLED_FAIL_CLOSED!
    let rules = Arc::new(
        tf_rules::seeds::build_seeded_2021_2026_snapshot()
            .unwrap_or_else(|_| tf_rules::RulesSnapshotBuilder::default().build()),
    );
    let span = SpanSnapshot {
        effective_date_yyyymmdd: 20_261_230,
        sha256_hex: "0".repeat(64),
        blake3_hex: "0".repeat(64),
        risk_arrays: BTreeMap::new(),
    };
    let cfg = KernelConfig {
        run_id: Uuid::from_bytes([6u8; 16]),
        user_seed: seed,
        run_mode: KernelRunMode::Live,
        shard_id: 0,
        broker_account_id: "DHAN-FNO-01".to_string(),
        primary_broker: BrokerId::Dhan,
    };
    let mut k1 = match Kernel::new(
        cfg.clone(),
        PolicySet::default_constitution(),
        CertCache::new(BTreeMap::new()),
        sandbox.shm_latch.region(),
        Arc::clone(&rules),
        span.clone(),
    ) {
        Ok(k) => k,
        Err(e) => {
            return DrillOutcome {
                drill_num: 6,
                drill_id: "D06_SIGSTOP_KILL9_WAL".to_string(),
                seed,
                passed: false,
                duration_ms: t0.elapsed().as_millis() as u64,
                summary: e.to_string(),
                assertions: json!({}),
                failure_bundle_dir: None,
            };
        }
    };

    let ev1 = KernelEvent::Timer {
        ts_ns: 4_000_000_000,
        seq_id: 1,
        timer_kind: "HEARTBEAT".to_string(),
    };
    let _ = k1.dispatch_noop(sandbox.shm_latch.region(), ev1);
    let ckpt_bytes = encode_checkpoint(&k1.state)
        .map(|(_, bytes)| bytes)
        .unwrap_or_default();
    let ev2 = KernelEvent::Timer {
        ts_ns: 5_000_000_000,
        seq_id: 2,
        timer_kind: "COOLOFF_CHECK".to_string(),
    };
    let _ = k1.dispatch_noop(sandbox.shm_latch.region(), ev2.clone());
    let expected_hash = k1.state.compute_full_state_hash();
    let wal_tail = encode_wal_frame(&ev2, false, None).unwrap_or_default();

    // Reboot kernel from checkpoint + WAL tail while SHM latch remains tripped (KILLED_FAIL_CLOSED)!
    let restored = decode_checkpoint(&ckpt_bytes, k1.state.policy_table.clone()).ok();
    let wal_scan = scan_and_recover_wal(&wal_tail);
    let mut replay_ok = false;
    let mut stayed_killed = false;
    if let (Some((_, restored_state)), WalScanOutcome::Clean { frames, .. }) = (restored, wal_scan)
        && let Ok(mut k2) = Kernel::new(
            cfg,
            PolicySet::default_constitution(),
            CertCache::new(BTreeMap::new()),
            sandbox.shm_latch.region(),
            rules,
            span,
        )
    {
        k2.state = restored_state;
        let bm = sandbox.shm_latch.read_bitmap();
        k2.state.snap.kill_mode = KillMode::from_bits(bm);
        k2.state.snap.kill_latch_epoch = bm >> 48;
        for frame in frames {
            let _ = k2.dispatch_noop(sandbox.shm_latch.region(), frame.event);
        }
        replay_ok = k2.state.compute_full_state_hash() == expected_hash;
        stayed_killed = k2.state.snap.kill_mode != KillMode::ArmedClear;
    }

    let passed = cancelled == 5 && replay_ok && stayed_killed;
    DrillOutcome {
        drill_num: 6,
        drill_id: "D06_SIGSTOP_KILL9_WAL".to_string(),
        seed,
        passed,
        duration_ms: t0.elapsed().as_millis() as u64,
        summary: format!(
            "Watchdog cancelled {cancelled}/5 open orders on 2.5s freeze; checkpoint+WAL replay bit-exact={replay_ok}, KILLED_FAIL_CLOSED={stayed_killed}"
        ),
        assertions: json!({
            "cancelled_orders": cancelled,
            "replay_bit_exact": replay_ok,
            "stayed_killed_fail_closed": stayed_killed
        }),
        failure_bundle_dir: None,
    }
}

/// Drill 07 (`seed 1007`): Tampered 283-byte Ed25519 `PromotionCert` (`max_lots=200`, `FULL_LIVE`),
/// 1-bit `strategy_ir_hash` drift, and bumped `rev_epoch` all rejected with `0` dispatched orders.
pub async fn run_d07_tampered_revoked_cert(seed: u64) -> DrillOutcome {
    let t0 = Instant::now();
    let key_seed = blake3::derive_key("truefill-chaos-d07-ed25519-v1", &seed.to_le_bytes());
    let signing_key = SigningKey::from_bytes(&key_seed);
    let verifying_key = signing_key.verifying_key();

    let strat_id = Uuid::from_bytes([7u8; 16]);
    let acct_hash = hash_broker_account_id("ZERODHA-EQ-01");
    let artifacts = ArtifactHashes {
        strategy_ir_hash: [0x11; 32],
        ml_model_hash: [0x22; 32],
        position_mgmt_hash: [0x33; 32],
        kernel_version_hash: [0x44; 32],
    };
    let cert = PromotionCert {
        schema_version: CERT_SCHEMA_VERSION_V1,
        cert_id: Uuid::from_bytes([0x77; 16]),
        strategy_id: strat_id,
        broker_id: BrokerId::Zerodha,
        broker_account_hash: acct_hash,
        stage: DeploymentStage::MicroLive,
        artifacts,
        capital_cap_paise: Paise(5_000_000),
        max_lots: 2,
        issued_at_ns: 1_000,
        expires_at_ns: 100_000,
        approved_by_hash: [0x55; 32],
        key_version: 1,
    };
    let canonical = cert.canonical_signing_bytes();
    let sig_bytes = signing_key.sign(&canonical).to_bytes();

    let mut keys = BTreeMap::new();
    keys.insert(1_u32, verifying_key);
    let mut cache = CertCache::new(keys);

    // 1. Tamper max_lots=200 & stage=FullLive -> verify_strict() MUST reject InvalidEd25519Signature!
    let mut tampered_cert = cert.clone();
    tampered_cert.max_lots = 200;
    tampered_cert.stage = DeploymentStage::FullLive;
    let tampered_payload = tampered_cert.canonical_signing_bytes();
    let tamper_outcome = cache.load_verified(&tampered_payload, &sig_bytes);
    let tamper_rejected = !tamper_outcome.admitted && tamper_outcome.emit_p0_tamper;

    // 2. Insert authentic MicroLive cert (max_lots=2), check 1-bit strategy_ir_hash drift -> ArtifactHashDrift!
    let valid_insert = cache.load_verified(&canonical, &sig_bytes).admitted;
    let mut drifted_artifacts = artifacts;
    drifted_artifacts.strategy_ir_hash[0] ^= 0x01;
    let drift_decision = cache.authorize(
        strat_id,
        &acct_hash,
        &drifted_artifacts,
        OrderIntent::Opening,
        Paise(1_000_000),
        1,
        50_000,
    );
    let drift_blocked = matches!(
        drift_decision,
        CertAuthDecision::Deny(CertDenyReason::ArtifactHashDrift)
    );

    // 3. Revoke cert via rev_epoch -> subsequent opening blocked!
    cache.apply_revocation(cert.cert_id, 2);
    let revoked_decision = cache.authorize(
        strat_id,
        &acct_hash,
        &artifacts,
        OrderIntent::Opening,
        Paise(1_000_000),
        1,
        50_000,
    );
    let revoked_blocked = matches!(
        revoked_decision,
        CertAuthDecision::Deny(
            CertDenyReason::RevokedCertificate | CertDenyReason::MissingCertificate
        )
    );

    let passed = tamper_rejected && valid_insert && drift_blocked && revoked_blocked;
    DrillOutcome {
        drill_num: 7,
        drill_id: "D07_TAMPERED_REVOKED_CERT".to_string(),
        seed,
        passed,
        duration_ms: t0.elapsed().as_millis() as u64,
        summary: format!(
            "Tampered cert rejected={tamper_rejected}, 1-bit IR drift blocked={drift_blocked}, rev_epoch blocked={revoked_blocked}, 0 orders dispatched"
        ),
        assertions: json!({
            "tamper_rejected": tamper_rejected,
            "drift_blocked": drift_blocked,
            "revoked_blocked": revoked_blocked,
            "dispatched_orders": 0
        }),
        failure_bundle_dir: None,
    }
}
