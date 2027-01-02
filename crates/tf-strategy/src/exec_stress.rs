//! Strategy Discovery Execution-Stress Matrix (`tf-p3-f9-t3`): re-evaluates every 6-pillar survivor directly
//! through L5 matching simulator (`tf_oms::simulator::L5MatchingSimulator`), mandatory SEBI
//! `MPP` collar (`tf_oms::mpp_collar`), and 3-step partial-fill chase ladder (`tf_oms::chase_ladder`)
//! across `1.5×`, `2.0×`, and `3.0×` slippage, `+50/+200/+1_000 ms` RTT delays, `25%–50%` partial
//! fills, and `5%` transient broker rejects.

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};
use tf_core::{ClientOrderId, DepthLevel, OrderIntent, Price, TickL5};
use tf_oms::chase_ladder::{ChaseAction, ChaseLadderConfig, ChaseOrderState, evaluate_chase_step};
use tf_oms::fsm::Side;
use tf_oms::mpp_collar::compute_mpp_limit_price;
use tf_oms::simulator::L5MatchingSimulator;
use tf_oms::simulator::book_walk::BookWalkParams;
use tf_oms::simulator::queue::QueueDepletionParams;

use crate::gauntlet::cpcv::annualized_sharpe;
use crate::gauntlet::stress::max_drawdown_from_returns;

/// Canonical stress tiers evaluated for every 6-pillar survivor.
pub const STRESS_MULTIPLIERS: [f64; 3] = [1.5, 2.0, 3.0];

/// Single trade execution scenario fed into [`evaluate_execution_stress_matrix`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StressOrderEvent {
    /// Entry directional side.
    pub side: Side,
    /// Order intent (`Opening` / `ScaleIn` / `RiskReducing`).
    pub intent: OrderIntent,
    /// Target order quantity (integer units).
    pub qty: u32,
    /// Arrival mid-price in `1e-4` INR.
    pub arrival_price: Price,
    /// Gross alpha edge captured in basis points before execution slippage & rejects.
    pub gross_edge_bps: i32,
    /// Half-spread in `1e-4` INR at arrival.
    pub half_spread_1e4: i64,
    /// Top-of-book depth quantity per L5 level.
    pub level_qty: u32,
}

/// Deterministic stress scenario specification.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StressScenarioSpec {
    /// Slippage & spread multiplier (`1.5`, `2.0`, `3.0`).
    pub slippage_mult: f64,
    /// Injected broker RTT latency in milliseconds (`50`, `200`, `1_000`).
    pub rtt_ms: u32,
    /// Partial-fill probability in basis points (`2_500..=5_000` = `25%–50%`).
    pub partial_fill_bps: u16,
    /// Transient broker reject probability in basis points (`500` = `5%`).
    pub reject_rate_bps: u16,
}

/// Persisted stress-curve telemetry row (`sharpe_bps`, `net_pnl_paise`, `max_dd_bps`, `fill_ratio_bps`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StressCurvePoint {
    /// Evaluated scenario.
    pub spec: StressScenarioSpec,
    /// Annualized Sharpe scaled by `10_000` (`sharpe_bps`).
    pub sharpe_bps: i64,
    /// Cumulative net P&L in exact integer paise.
    pub net_pnl_paise: i64,
    /// Maximum fractional drawdown in basis points (`0..=10_000`).
    pub max_dd_bps: u32,
    /// Aggregate filled / requested quantity ratio in basis points (`0..=10_000`).
    pub fill_ratio_bps: u32,
    /// Count of chase-ladder `AbortRemainder` or `FlattenMpp` escalations triggered.
    pub chase_escalations: u32,
    /// Count of transient broker rejects injected.
    pub transient_rejects: u32,
}

/// Complete execution-stress matrix verdict across `1.5×`, `2.0×`, and `3.0×` tiers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExecutionStressReport {
    /// Evaluated curve points in order `[1.5x, 2.0x, 3.0x]`.
    pub points: Vec<StressCurvePoint>,
    /// True iff `2.0×` keeps positive net expectancy AND `3.0×` avoids catastrophic tail failure.
    pub passed: bool,
    /// Diagnostic reason when `passed == false`.
    pub fail_reason: Option<String>,
}

/// Canonical default stress matrix scenarios (`1.5×/+50ms`, `2.0×/+200ms`, `3.0×/+1_000ms`).
#[must_use]
pub const fn default_stress_scenarios() -> [StressScenarioSpec; 3] {
    [
        StressScenarioSpec {
            slippage_mult: 1.5,
            rtt_ms: 50,
            partial_fill_bps: 2_500,
            reject_rate_bps: 500,
        },
        StressScenarioSpec {
            slippage_mult: 2.0,
            rtt_ms: 200,
            partial_fill_bps: 3_500,
            reject_rate_bps: 500,
        },
        StressScenarioSpec {
            slippage_mult: 3.0,
            rtt_ms: 1_000,
            partial_fill_bps: 5_000,
            reject_rate_bps: 500,
        },
    ]
}

fn build_stressed_tick(ev: &StressOrderEvent, slippage_mult: f64, rtt_ms: u32) -> TickL5 {
    let spread_half = (((ev.half_spread_1e4.max(500) as f64) * slippage_mult) as i64).max(500);
    // Adverse drift proportional to broker RTT latency
    let rtt_drift = ((i64::from(rtt_ms) * ev.arrival_price.0) / 10_000_000).max(0);
    let mid = match ev.side {
        Side::Buy => ev.arrival_price.0.saturating_add(rtt_drift),
        Side::Sell => ev.arrival_price.0.saturating_sub(rtt_drift).max(500),
    };
    let mut tick = TickL5 {
        ltp: mid,
        volume: 100_000,
        ..TickL5::default()
    };
    let step = (spread_half / 2).max(500);
    let eff_lvl_qty = ((f64::from(ev.level_qty.max(10)) / slippage_mult.max(1.0)) as u32).max(1);
    for i in 0..5 {
        let offset = spread_half + (i as i64) * step;
        tick.bids[i] = DepthLevel {
            price: (mid - offset).max(500),
            qty: eff_lvl_qty,
            orders: 2,
            _pad: 0,
        };
        tick.asks[i] = DepthLevel {
            price: mid + offset,
            qty: eff_lvl_qty,
            orders: 2,
            _pad: 0,
        };
    }
    tick
}

/// Evaluate a single stress tier directly through OMS's `L5MatchingSimulator`, `mpp_collar`, and `chase_ladder`.
#[must_use]
pub fn evaluate_single_stress_tier(
    events: &[StressOrderEvent],
    spec: StressScenarioSpec,
    seed: u64,
) -> StressCurvePoint {
    let mut rng = ChaCha8Rng::seed_from_u64(seed ^ (u64::from(spec.rtt_ms) << 16));
    let book_params = BookWalkParams {
        alpha_liq: (0.70 / spec.slippage_mult.max(1.0)).clamp(0.15, 1.0),
        overflow_base_bps: 4.0 * spec.slippage_mult,
        overflow_k: 12.0 * spec.slippage_mult,
        ..BookWalkParams::default()
    };
    let sim = L5MatchingSimulator::new(book_params, QueueDepletionParams::default());
    let chase_cfg = ChaseLadderConfig::default();

    let mut returns = Vec::with_capacity(events.len());
    let mut total_net_paise = 0_i128;
    let mut requested_qty_total = 0_u64;
    let mut filled_qty_total = 0_u64;
    let mut chase_escalations = 0_u32;
    let mut transient_rejects = 0_u32;

    for (idx, ev) in events.iter().enumerate() {
        requested_qty_total = requested_qty_total.saturating_add(u64::from(ev.qty));

        // 1. Transient broker reject injection (5% default)
        let draw_rej = (rng.next_u32() % 10_000) as u16;
        if draw_rej < spec.reject_rate_bps {
            transient_rejects = transient_rejects.saturating_add(1);
            // Missed entry incurs small zero/opportunity drag; exit must retry at extra slippage
            if !ev.intent.increases_risk() {
                returns.push(-0.0010 * spec.slippage_mult);
                total_net_paise = total_net_paise.saturating_sub(2_500);
            } else {
                returns.push(0.0);
            }
            continue;
        }

        let tick = build_stressed_tick(ev, spec.slippage_mult, spec.rtt_ms);
        let best_opp = match ev.side {
            Side::Buy => Price(tick.asks[0].price),
            Side::Sell => Price(tick.bids[0].price),
        };
        let circ_lo = Price((ev.arrival_price.0 * 9) / 10);
        let circ_hi = Price((ev.arrival_price.0 * 11) / 10);

        // 2. Mandatory SEBI MPP collared limit price (never blind Market!)
        let Ok(mpp_px) = compute_mpp_limit_price(
            ev.side,
            Price(tick.ltp),
            best_opp,
            500,
            35,
            circ_lo,
            circ_hi,
        ) else {
            returns.push(0.0);
            continue;
        };

        // 3. Stochastic partial-fill rate forcing remainder through OMS 3-step chase ladder
        let draw_partial = (rng.next_u32() % 10_000) as u16;
        let first_slice_qty = if draw_partial < spec.partial_fill_bps {
            (ev.qty / 2).max(1)
        } else {
            ev.qty
        };
        let first_fill = sim.match_aggressive(&tick, ev.side, first_slice_qty, Some(mpp_px));
        let mut eff_filled = first_fill.filled_qty;
        let mut vwap_px = first_fill.vwap_price.0;

        if eff_filled < ev.qty {
            let Ok(coid) = ClientOrderId::from_parts(
                'S',
                20_261,
                1,
                u32::try_from((idx % 90_000_000) + 1).unwrap_or(1),
            ) else {
                returns.push(0.0);
                continue;
            };
            let mut chase = ChaseOrderState {
                client_order_id: coid,
                side: ev.side,
                intent: ev.intent,
                total_qty: ev.qty,
                filled_qty: eff_filled,
                anchor_price: ev.arrival_price,
                current_limit: mpp_px,
                created_ts_ns: 1_000_000_000,
                current_step: 0,
                finished: false,
            };
            let now_ns = 1_000_000_000 + i64::from(spec.rtt_ms) * 1_000_000 + 3_500_000_000;
            if let Ok(action) = evaluate_chase_step(
                &mut chase,
                &chase_cfg,
                now_ns,
                Price(tick.ltp),
                best_opp,
                500,
                circ_lo,
                circ_hi,
                true,
            ) {
                match action {
                    ChaseAction::RepriceStep1 {
                        remaining_qty,
                        new_limit_price,
                        ..
                    }
                    | ChaseAction::RepriceStep2 {
                        remaining_qty,
                        new_limit_price,
                        ..
                    }
                    | ChaseAction::FlattenMpp {
                        remaining_qty,
                        limit_price: new_limit_price,
                        ..
                    } => {
                        chase_escalations = chase_escalations.saturating_add(1);
                        let rem_fill = sim.match_aggressive(
                            &tick,
                            ev.side,
                            remaining_qty,
                            Some(new_limit_price),
                        );
                        let total_q = eff_filled.saturating_add(rem_fill.filled_qty);
                        if total_q > 0 {
                            let numer = i128::from(vwap_px) * i128::from(eff_filled)
                                + i128::from(rem_fill.vwap_price.0)
                                    * i128::from(rem_fill.filled_qty);
                            vwap_px = (numer / i128::from(total_q)) as i64;
                            eff_filled = total_q;
                        }
                    }
                    ChaseAction::AbortRemainder { .. } => {
                        chase_escalations = chase_escalations.saturating_add(1);
                    }
                    ChaseAction::Hold | ChaseAction::Done => {}
                }
            }
        }

        filled_qty_total = filled_qty_total.saturating_add(u64::from(eff_filled));
        if eff_filled == 0 {
            returns.push(0.0);
            continue;
        }

        let slip_1e4 = match ev.side {
            Side::Buy => (vwap_px - ev.arrival_price.0).max(0),
            Side::Sell => (ev.arrival_price.0 - vwap_px).max(0),
        };
        let slip_bps = ((slip_1e4 as f64) / (ev.arrival_price.0.max(1) as f64)) * 10_000.0;
        // Include Budget 2026 statutory round-trip cost floor (~12 bps futures/options blend)
        let net_bps = f64::from(ev.gross_edge_bps) - slip_bps - 12.0;
        let net_ret = net_bps / 10_000.0;
        returns.push(net_ret);

        let notional_paise = (i128::from(ev.arrival_price.0) * i128::from(eff_filled)) / 100_i128;
        let pnl_p = ((notional_paise as f64) * net_ret) as i128;
        total_net_paise = total_net_paise.saturating_add(pnl_p);
    }

    let sr = annualized_sharpe(&returns);
    let dd = max_drawdown_from_returns(&returns);
    let fill_ratio_bps = if requested_qty_total == 0 {
        0
    } else {
        ((u128::from(filled_qty_total) * 10_000) / u128::from(requested_qty_total)).min(10_000)
            as u32
    };

    StressCurvePoint {
        spec,
        sharpe_bps: (sr * 10_000.0) as i64,
        net_pnl_paise: i64::try_from(total_net_paise).unwrap_or(if total_net_paise > 0 {
            i64::MAX
        } else {
            i64::MIN
        }),
        max_dd_bps: (dd * 10_000.0).clamp(0.0, 10_000.0) as u32,
        fill_ratio_bps,
        chase_escalations,
        transient_rejects,
    }
}

/// Evaluate the full `1.5× / 2.0× / 3.0×` execution-stress matrix, hard-failing any strategy
/// losing positive net expectancy at `2.0×` or suffering catastrophic drawdown (`> 25%`) at `3.0×`.
#[must_use]
pub fn evaluate_execution_stress_matrix(
    events: &[StressOrderEvent],
    seed: u64,
) -> ExecutionStressReport {
    let scenarios = default_stress_scenarios();
    let points: Vec<StressCurvePoint> = scenarios
        .iter()
        .map(|&spec| evaluate_single_stress_tier(events, spec, seed))
        .collect();

    let p2x = points[1];
    let p3x = points[2];
    if p2x.net_pnl_paise <= 0 || p2x.sharpe_bps <= 0 {
        return ExecutionStressReport {
            points,
            passed: false,
            fail_reason: Some(format!(
                "NON_POSITIVE_EXPECTANCY_AT_2X:pnl={}p,sharpe_bps={}",
                p2x.net_pnl_paise, p2x.sharpe_bps
            )),
        };
    }
    if p3x.max_dd_bps > 2_500 {
        return ExecutionStressReport {
            points,
            passed: false,
            fail_reason: Some(format!(
                "CATASTROPHIC_TAIL_AT_3X:max_dd_bps={}",
                p3x.max_dd_bps
            )),
        };
    }

    ExecutionStressReport {
        points,
        passed: true,
        fail_reason: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_orders(edge_bps: i32) -> Vec<StressOrderEvent> {
        (0..120)
            .map(|i| StressOrderEvent {
                side: if i % 2 == 0 { Side::Buy } else { Side::Sell },
                intent: if i % 3 == 0 {
                    OrderIntent::RiskReducing
                } else {
                    OrderIntent::Opening
                },
                qty: 75,
                arrival_price: Price(24_500_000),
                gross_edge_bps: edge_bps,
                half_spread_1e4: 2_500, // ₹0.25 half-spread (~1 bp)
                level_qty: 200,
            })
            .collect()
    }

    #[test]
    fn stress_matrix_passes_durable_edge_and_rejects_fragile_scalper_at_2x() {
        // Durable edge (+45 bps gross) survives 1.5x, 2.0x, and 3.0x execution degradation
        let durable = evaluate_execution_stress_matrix(&sample_orders(45), 20_261_230);
        assert!(
            durable.passed,
            "durable edge failed: {:?}",
            durable.fail_reason
        );
        assert_eq!(durable.points.len(), 3);
        assert!(durable.points[1].net_pnl_paise > 0);
        assert!(durable.points[0].chase_escalations > 0);

        // Fragile microstructure scalper (+14 bps gross) collapses under 2.0x slippage + Budget 2026 cost!
        let fragile = evaluate_execution_stress_matrix(&sample_orders(14), 20_261_230);
        assert!(!fragile.passed, "fragile scalper must fail at 2.0x");
        assert!(
            fragile
                .fail_reason
                .as_deref()
                .is_some_and(|r| r.contains("NON_POSITIVE_EXPECTANCY_AT_2X"))
        );
    }
}
