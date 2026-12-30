//! Deterministic 3-Step Partial-Fill Chase Ladder (`tf-p2-f12-t4`, `ARCH-01` pure deterministic).
//!
//! Driven strictly by injectable `now_ns: i64` kernel timestamps (zero `std::time::Instant`):
//! - `+1_500 ms` (Step 1): re-price remaining qty if drift vs anchor `<= max_chase_bps / 2`
//! - `+3_000 ms` (Step 2): re-price remaining qty within full `max_chase_bps` (DPR-clamped via `mpp_collar`),
//!   skipped for entries when `allow_speculative_step2 == false` (e.g. `OTR >= 25:1`)
//! - `> +3_000 ms` (or `max_chase_bps` breached): entries emit `AbortRemainder`; risk-reducing
//!   exits escalate cleanly to `FlattenMpp`. Every wire action signals an OTR counter increment.

use serde::{Deserialize, Serialize};
use tf_core::{ClientOrderId, OrderIntent, Price};

use crate::fsm::{OmsError, Side};
use crate::mpp_collar::{compute_emergency_flatten_mpp_price, compute_mpp_limit_price};

/// Step 1 chase delay (`1.5 s = 1_500_000_000 ns`).
pub const CHASE_STEP1_DELAY_NS: i64 = 1_500_000_000;
/// Step 2 chase delay (`3.0 s = 3_000_000_000 ns`).
pub const CHASE_STEP2_DELAY_NS: i64 = 3_000_000_000;
/// Step 3 hard timeout beyond Step 2 (`4.5 s = 4_500_000_000 ns`).
pub const CHASE_STEP3_TIMEOUT_NS: i64 = 4_500_000_000;

/// Configuration for the 3-step partial-fill chase ladder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChaseLadderConfig {
    /// Step 1 delay in nanoseconds (default `1_500 ms`).
    pub step1_delay_ns: i64,
    /// Step 2 delay in nanoseconds (default `3_000 ms`).
    pub step2_delay_ns: i64,
    /// Step 3 deadline in nanoseconds (default `4_500 ms`).
    pub step3_timeout_ns: i64,
    /// Hard maximum adverse chase drift from original arrival anchor in basis points.
    pub max_chase_bps: u32,
    /// Collar bps applied inside `mpp_collar.rs` at Step 1.
    pub step1_collar_bps: u32,
    /// Collar bps applied inside `mpp_collar.rs` at Step 2.
    pub step2_collar_bps: u32,
}

impl Default for ChaseLadderConfig {
    fn default() -> Self {
        Self {
            step1_delay_ns: CHASE_STEP1_DELAY_NS,
            step2_delay_ns: CHASE_STEP2_DELAY_NS,
            step3_timeout_ns: CHASE_STEP3_TIMEOUT_NS,
            max_chase_bps: 40,
            step1_collar_bps: 15,
            step2_collar_bps: 30,
        }
    }
}

/// Mutable state of a working order tracked by the chase ladder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChaseOrderState {
    /// Working order client ID.
    pub client_order_id: ClientOrderId,
    /// Order side.
    pub side: Side,
    /// Order intent (distinguishes `AbortRemainder` entries vs `FlattenMpp` exits).
    pub intent: OrderIntent,
    /// Total requested quantity.
    pub total_qty: u32,
    /// Cumulative filled quantity.
    pub filled_qty: u32,
    /// Arrival anchor price (`1e-4` INR) used to measure cumulative adverse chase drift.
    pub anchor_price: Price,
    /// Current working limit price (`1e-4` INR).
    pub current_limit: Price,
    /// Order dispatch timestamp (deterministic UTC ns).
    pub created_ts_ns: i64,
    /// Highest completed chase step (`0`, `1`, `2`, `3`).
    pub current_step: u8,
    /// True once terminal (`filled`, `aborted`, or `flattened`).
    pub finished: bool,
}

impl ChaseOrderState {
    /// Remaining unfilled quantity.
    #[must_use]
    pub const fn remaining_qty(&self) -> u32 {
        self.total_qty.saturating_sub(self.filled_qty)
    }
}

/// Action emitted by [`evaluate_chase_step`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChaseAction {
    /// No timer threshold reached yet; continue resting on book.
    Hold,
    /// Order already completely filled or finished.
    Done,
    /// Step 1 (`+1.5 s`): re-price remaining qty (`drift <= max_chase_bps / 2`); increments OTR modify.
    RepriceStep1 {
        /// Unfilled remainder qty.
        remaining_qty: u32,
        /// Tick-snapped, DPR-clamped new limit price.
        new_limit_price: Price,
        /// Always `true` — caller MUST increment OTR modify counter before sending.
        increment_otr_modify: bool,
    },
    /// Step 2 (`+3.0 s`): wider MPP re-price (`drift <= max_chase_bps`); increments OTR modify.
    RepriceStep2 {
        /// Unfilled remainder qty.
        remaining_qty: u32,
        /// Tick-snapped, DPR-clamped new limit price.
        new_limit_price: Price,
        /// Always `true` — caller MUST increment OTR modify counter before sending.
        increment_otr_modify: bool,
    },
    /// Step 3 for risk-opening entries: cancel unfilled remainder (`ABORT_REMAINDER`).
    AbortRemainder {
        /// Unfilled remainder qty to cancel.
        remaining_qty: u32,
        /// Always `true` — caller MUST increment OTR cancel counter before sending.
        increment_otr_cancel: bool,
    },
    /// Step 3 for risk-reducing / emergency exits: escalate to DPR-clamped `FLATTEN_MPP`.
    FlattenMpp {
        /// Unfilled remainder qty to flatten.
        remaining_qty: u32,
        /// Tick-snapped, DPR-clamped emergency MPP limit price.
        limit_price: Price,
        /// Always `true` — caller MUST increment OTR modify counter before sending.
        increment_otr_modify: bool,
    },
}

/// Adverse price drift in integer basis points relative to `anchor_price`.
///
/// Returns `0` when market moved favorably (cheaper for Buy, higher for Sell).
#[must_use]
pub const fn adverse_drift_bps(side: Side, anchor: Price, candidate: Price) -> u32 {
    if anchor.0 <= 0 {
        return u32::MAX;
    }
    let adverse = match side {
        Side::Buy => candidate.0 - anchor.0,
        Side::Sell => anchor.0 - candidate.0,
    };
    if adverse <= 0 {
        return 0;
    }
    let bps = (adverse as i128 * 10_000) / (anchor.0 as i128);
    if bps > u32::MAX as i128 {
        u32::MAX
    } else {
        bps as u32
    }
}

/// Evaluate the deterministic 3-step chase ladder at `now_ns`.
#[allow(clippy::too_many_arguments)]
pub fn evaluate_chase_step(
    state: &mut ChaseOrderState,
    cfg: &ChaseLadderConfig,
    now_ns: i64,
    ltp_1e4: Price,
    best_opp_1e4: Price,
    tick_size_1e4: i64,
    circuit_low_1e4: Price,
    circuit_high_1e4: Price,
    allow_speculative_step2: bool,
) -> Result<ChaseAction, OmsError> {
    let rem = state.remaining_qty();
    if state.finished || rem == 0 {
        state.finished = true;
        return Ok(ChaseAction::Done);
    }

    let elapsed_ns = now_ns.saturating_sub(state.created_ts_ns);
    if elapsed_ns < cfg.step1_delay_ns {
        return Ok(ChaseAction::Hold);
    }

    let is_exit = !state.intent.increases_risk();

    // Helper for terminal Step 3 resolution (entries abort, exits flatten via MPP).
    let resolve_step3 = |st: &mut ChaseOrderState| -> Result<ChaseAction, OmsError> {
        st.current_step = 3;
        st.finished = true;
        if is_exit {
            let flatten_px = compute_emergency_flatten_mpp_price(
                st.side,
                ltp_1e4,
                best_opp_1e4,
                tick_size_1e4,
                2,
                circuit_low_1e4,
                circuit_high_1e4,
            )?;
            st.current_limit = flatten_px;
            Ok(ChaseAction::FlattenMpp {
                remaining_qty: rem,
                limit_price: flatten_px,
                increment_otr_modify: true,
            })
        } else {
            Ok(ChaseAction::AbortRemainder {
                remaining_qty: rem,
                increment_otr_cancel: true,
            })
        }
    };

    // Beyond Step 3 deadline (or already past Step 2 and elapsed > step2_delay_ns).
    if elapsed_ns >= cfg.step3_timeout_ns
        || (state.current_step >= 2 && elapsed_ns > cfg.step2_delay_ns)
    {
        return resolve_step3(state);
    }

    // Step 1: at +1_500 ms (and < +3_000 ms), reprice if drift <= max_chase_bps / 2.
    if state.current_step == 0 && elapsed_ns < cfg.step2_delay_ns {
        let candidate = compute_mpp_limit_price(
            state.side,
            ltp_1e4,
            best_opp_1e4,
            tick_size_1e4,
            cfg.step1_collar_bps,
            circuit_low_1e4,
            circuit_high_1e4,
        )?;
        let drift = adverse_drift_bps(state.side, state.anchor_price, candidate);
        if drift > cfg.max_chase_bps {
            return resolve_step3(state);
        }
        if drift <= cfg.max_chase_bps / 2 {
            state.current_step = 1;
            state.current_limit = candidate;
            return Ok(ChaseAction::RepriceStep1 {
                remaining_qty: rem,
                new_limit_price: candidate,
                increment_otr_modify: true,
            });
        }
        return Ok(ChaseAction::Hold);
    }

    // Step 2: at +3_000 ms, reprice within full max_chase_bps unless disabled for entries by OTR >= 25:1.
    if elapsed_ns >= cfg.step2_delay_ns && state.current_step < 2 {
        if !is_exit && !allow_speculative_step2 {
            return resolve_step3(state);
        }
        let candidate = compute_mpp_limit_price(
            state.side,
            ltp_1e4,
            best_opp_1e4,
            tick_size_1e4,
            cfg.step2_collar_bps,
            circuit_low_1e4,
            circuit_high_1e4,
        )?;
        let drift = adverse_drift_bps(state.side, state.anchor_price, candidate);
        if drift > cfg.max_chase_bps {
            return resolve_step3(state);
        }
        state.current_step = 2;
        state.current_limit = candidate;
        return Ok(ChaseAction::RepriceStep2 {
            remaining_qty: rem,
            new_limit_price: candidate,
            increment_otr_modify: true,
        });
    }

    Ok(ChaseAction::Hold)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_state(intent: OrderIntent, side: Side) -> ChaseOrderState {
        let cid: ClientOrderId = "TF-L-20456-01-00000011".parse().expect("cid");
        ChaseOrderState {
            client_order_id: cid,
            side,
            intent,
            total_qty: 150,
            filled_qty: 75,
            anchor_price: Price(2_000_000), // ₹200.00
            current_limit: Price(2_000_000),
            created_ts_ns: 10_000_000_000,
            current_step: 0,
            finished: false,
        }
    }

    #[test]
    fn executes_step1_step2_and_distinguishes_entry_abort_from_exit_flatten_mpp() {
        let cfg = ChaseLadderConfig {
            max_chase_bps: 60,
            step1_collar_bps: 10,
            step2_collar_bps: 25,
            ..ChaseLadderConfig::default()
        };
        let low = Price(1_800_000);
        let high = Price(2_200_000);

        // Opening Buy: Hold at +1s -> Step 1 at +1.5s -> Step 2 at +3.0s -> AbortRemainder at +4.5s.
        let mut entry = make_state(OrderIntent::Opening, Side::Buy);
        assert_eq!(
            evaluate_chase_step(
                &mut entry,
                &cfg,
                11_000_000_000,
                Price(2_002_000),
                Price(2_003_000),
                500,
                low,
                high,
                true,
            )
            .expect("hold"),
            ChaseAction::Hold
        );

        let s1 = evaluate_chase_step(
            &mut entry,
            &cfg,
            11_500_000_000,
            Price(2_002_000),
            Price(2_003_000),
            500,
            low,
            high,
            true,
        )
        .expect("step1");
        assert!(matches!(
            s1,
            ChaseAction::RepriceStep1 {
                remaining_qty: 75,
                increment_otr_modify: true,
                ..
            }
        ));

        let s2 = evaluate_chase_step(
            &mut entry,
            &cfg,
            13_000_000_000,
            Price(2_004_000),
            Price(2_005_000),
            500,
            low,
            high,
            true,
        )
        .expect("step2");
        assert!(matches!(
            s2,
            ChaseAction::RepriceStep2 {
                remaining_qty: 75,
                increment_otr_modify: true,
                ..
            }
        ));

        let s3 = evaluate_chase_step(
            &mut entry,
            &cfg,
            14_500_000_000,
            Price(2_006_000),
            Price(2_007_000),
            500,
            low,
            high,
            true,
        )
        .expect("step3");
        assert_eq!(
            s3,
            ChaseAction::AbortRemainder {
                remaining_qty: 75,
                increment_otr_cancel: true,
            }
        );

        // RiskReducing Sell breaching max_chase_bps escalates immediately to DPR-clamped FlattenMpp!
        let mut exit = make_state(OrderIntent::RiskReducing, Side::Sell);
        let flat = evaluate_chase_step(
            &mut exit,
            &cfg,
            11_500_000_000,
            Price(1_950_000), // 250 bps adverse > 60 bps max_chase_bps
            Price(1_948_000),
            500,
            low,
            high,
            false,
        )
        .expect("flatten");
        assert!(matches!(
            flat,
            ChaseAction::FlattenMpp {
                remaining_qty: 75,
                increment_otr_modify: true,
                limit_price,
            } if limit_price >= low && limit_price <= high && limit_price.0 % 500 == 0
        ));

        // OTR >= 25:1 disables speculative Step 2 for entries -> AbortRemainder at +3.0s.
        let mut entry_otr = make_state(OrderIntent::Opening, Side::Buy);
        entry_otr.current_step = 1;
        let otr_abort = evaluate_chase_step(
            &mut entry_otr,
            &cfg,
            13_000_000_000,
            Price(2_003_000),
            Price(2_004_000),
            500,
            low,
            high,
            false,
        )
        .expect("otr abort");
        assert_eq!(
            otr_abort,
            ChaseAction::AbortRemainder {
                remaining_qty: 75,
                increment_otr_cancel: true,
            }
        );
    }
}
