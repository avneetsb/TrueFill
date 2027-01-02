//! Kill switch deterministic 7-phase short-first hedge-safe `FLATTEN_ALL` coordinator (`tf-p2-f5-t4`,
//! , `ARCH-01` pure).
//!
//! Strictly executes:
//! 1. Latch `FlattenAll` (`0b11`) + `tf.kill.latch`
//! 2. Cancel working orders (`cancel_confirm_timeout_ms = 2_000`)
//! 3. Filter fresh broker REST positions skipping `net_qty == 0`
//! 4. Sort Bucket 1 (`Short Options`) -> Bucket 2 (`FUT`/`EQ`) -> Bucket 3 (`Long Option Hedges`, gated strictly on Bucket 1 fills)
//! 5. Slice past market rules `freeze_qty` aligned to `lot_size` via reserved `20%` emergency OPS lane
//! 6. `MARKET` + `500 ms` 4-stage tick-rounded step-limit fallback (`±1% -> ±2% -> ±5% -> circuit_band`)
//! 7. Verification loop (`250 ms..5_000 ms` exponential backoff, `12` attempts) + `30 s` P0 escalation.

use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, InstrumentKey, InstrumentKind, OrderIntent, Price};

/// Timeout waiting for broker cancel confirmation in Phase 2 (`2_000 ms`).
pub const CANCEL_CONFIRM_TIMEOUT_MS: u64 = 2_000;
/// Step-limit escalation cadence in Phase 6 (`500 ms`).
pub const STEP_LIMIT_CADENCE_MS: u64 = 500;
/// Maximum Phase 7 position re-query attempts (`12`).
pub const MAX_VERIFY_ATTEMPTS: u8 = 12;
/// P0 escalation cadence when positions remain open during Phase 7 (`30_000 ms`).
pub const P0_ESCALATION_INTERVAL_MS: u64 = 30_000;
/// 4-stage step-limit offsets in basis points (`±1%`, `±2%`, `±5%`, circuit band sentinel `10_000`).
pub const STEP_LIMIT_STAGE_BPS: [u16; 4] = [100, 200, 500, 10_000];

/// Unwind ordering bucket ensuring short options ALWAYS close before long protective hedges.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum FlattenBucket {
    /// Bucket 1: Short option legs (`net_qty < 0` on CE/PE) — MUST unwind first!
    ShortOptions = 1,
    /// Bucket 2: Futures and Cash Equities (`FUT`/`EQ`, long or short).
    FuturesAndEquities = 2,
    /// Bucket 3: Long protective option hedges (`net_qty > 0` on CE/PE) — strictly AFTER Bucket 1!
    LongOptionHedges = 3,
}

/// Live broker REST position fed into Phase 3–5 of the flatten planner.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveRestPosition {
    /// Broker venue.
    pub broker_id: BrokerId,
    /// Canonical instrument key.
    pub instrument_key: InstrumentKey,
    /// Contract kind (`Eq`, `Fut`, `Ce`, `Pe`).
    pub kind: InstrumentKind,
    /// Signed live net quantity (`0` skipped unconditionally!).
    pub net_qty: i32,
    /// Market rules contract lot size (`>= 1`).
    pub lot_size: u32,
    /// Market rules exchange freeze quantity (`>= lot_size`).
    pub freeze_qty: u32,
    /// Market rules minimum price tick in `1e-4` INR (`>= 1`).
    pub tick_size_1e4: i64,
    /// Reference LTP in `1e-4` INR.
    pub reference_ltp: Price,
    /// Exchange lower circuit limit in `1e-4` INR.
    pub lower_circuit: Price,
    /// Exchange upper circuit limit in `1e-4` INR.
    pub upper_circuit: Price,
}

/// Deterministic emergency unwind slice emitted for dispatch over the reserved 20% OPS lane.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlattenSliceOrder {
    /// Broker venue.
    pub broker_id: BrokerId,
    /// Target instrument key.
    pub instrument_key: InstrumentKey,
    /// Unwind bucket (`1`, `2`, or `3`).
    pub bucket: FlattenBucket,
    /// `true` to BUY back a short position; `false` to SELL a long position.
    pub is_buy_to_close: bool,
    /// Slice quantity (`<= freeze_qty`, aligned to `lot_size` when multiple of lot).
    pub qty: u32,
    /// Always [`OrderIntent::EmergencyFlatten`].
    pub intent: OrderIntent,
    /// Always `true` — routes exclusively to the reserved 20% emergency broker OPS bucket.
    pub use_emergency_ops_lane: bool,
}

/// Complete 7-phase flatten wave plan separating Bucket 1+2 from Bucket 3 (hedge-gated).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlattenPlan {
    /// Number of zero-quantity positions skipped in Phase 3 (prevents reversing manual mobile closes).
    pub skipped_zero_qty_count: usize,
    /// Wave 1 (Bucket 1 Short Options first, followed by Bucket 2 Futures/Equities).
    pub wave_1_short_and_linear: Vec<FlattenSliceOrder>,
    /// Wave 2 (Bucket 3 Long Option Hedges — strictly held until every Bucket 1 leg confirms filled!).
    pub wave_2_long_hedges: Vec<FlattenSliceOrder>,
}

/// Classify a non-zero position into its mandatory unwind bucket.
#[must_use]
pub const fn classify_bucket(kind: InstrumentKind, net_qty: i32) -> FlattenBucket {
    match kind {
        InstrumentKind::Ce | InstrumentKind::Pe => {
            if net_qty < 0 {
                FlattenBucket::ShortOptions
            } else {
                FlattenBucket::LongOptionHedges
            }
        }
        InstrumentKind::Fut | InstrumentKind::Eq => FlattenBucket::FuturesAndEquities,
    }
}

/// Build the deterministic Phase 3–5 flatten plan from live broker REST positions.
///
/// Guarantees:
/// - `net_qty == 0` legs are skipped unconditionally.
/// - Bucket 1 (`ShortOptions`) precedes Bucket 2 (`FuturesAndEquities`) in Wave 1.
/// - Bucket 3 (`LongOptionHedges`) is isolated into Wave 2 so protective hedges are NEVER closed
///   while short option exposure remains open.
/// - Every slice respects `<= (freeze_qty / lot_size) * lot_size`.
#[must_use]
pub fn build_flatten_plan(positions: &[LiveRestPosition]) -> FlattenPlan {
    let mut skipped_zero = 0_usize;
    let mut active: Vec<&LiveRestPosition> = Vec::new();
    for pos in positions {
        if pos.net_qty == 0 {
            skipped_zero += 1;
        } else {
            active.push(pos);
        }
    }

    // Deterministic canonical sort: Bucket ascending, then broker_id, then instrument_key.
    active.sort_by_key(|p| {
        (
            classify_bucket(p.kind, p.net_qty),
            p.broker_id as u8,
            p.instrument_key.0,
        )
    });

    let mut wave_1 = Vec::new();
    let mut wave_2 = Vec::new();

    for pos in active {
        let bucket = classify_bucket(pos.kind, pos.net_qty);
        let is_buy_to_close = pos.net_qty < 0;
        let lot = pos.lot_size.max(1);
        let max_slice = ((pos.freeze_qty.max(lot) / lot) * lot).max(lot);
        let mut remaining = pos.net_qty.unsigned_abs();

        while remaining > 0 {
            let slice_qty = remaining.min(max_slice);
            remaining -= slice_qty;
            let order = FlattenSliceOrder {
                broker_id: pos.broker_id,
                instrument_key: pos.instrument_key,
                bucket,
                is_buy_to_close,
                qty: slice_qty,
                intent: OrderIntent::EmergencyFlatten,
                use_emergency_ops_lane: true,
            };
            match bucket {
                FlattenBucket::ShortOptions | FlattenBucket::FuturesAndEquities => {
                    wave_1.push(order);
                }
                FlattenBucket::LongOptionHedges => {
                    wave_2.push(order);
                }
            }
        }
    }

    FlattenPlan {
        skipped_zero_qty_count: skipped_zero,
        wave_1_short_and_linear: wave_1,
        wave_2_long_hedges: wave_2,
    }
}

/// Compute Phase 6 tick-rounded step-limit fallback price for stage `0..=3`
/// (`±1% -> ±2% -> ±5% -> circuit_band`), strictly clamped inside `[lower_circuit, upper_circuit]`.
#[must_use]
pub fn compute_step_limit_price(
    reference_ltp: Price,
    is_buy_to_close: bool,
    stage: usize,
    tick_size_1e4: i64,
    lower_circuit: Price,
    upper_circuit: Price,
) -> Price {
    let tick = tick_size_1e4.max(1);
    let clamped_stage = stage.min(3);
    let raw_target = if clamped_stage == 3 {
        if is_buy_to_close {
            upper_circuit.0
        } else {
            lower_circuit.0
        }
    } else {
        let bps = i128::from(STEP_LIMIT_STAGE_BPS[clamped_stage]);
        let delta = (i128::from(reference_ltp.0.max(0)) * bps + 5_000) / 10_000;
        let signed = if is_buy_to_close {
            i128::from(reference_ltp.0) + delta
        } else {
            i128::from(reference_ltp.0) - delta
        };
        i64::try_from(signed.clamp(i128::from(lower_circuit.0), i128::from(upper_circuit.0)))
            .unwrap_or(reference_ltp.0)
    };

    // Round aggressively toward execution side on valid exchange tick grid while staying within circuit.
    let bounded = raw_target.clamp(lower_circuit.0, upper_circuit.0);
    let rounded = if is_buy_to_close {
        let up = ((bounded + tick - 1) / tick) * tick;
        if up <= upper_circuit.0 {
            up
        } else {
            (upper_circuit.0 / tick) * tick
        }
    } else {
        let down = (bounded / tick) * tick;
        if down >= lower_circuit.0 {
            down
        } else {
            ((lower_circuit.0 + tick - 1) / tick) * tick
        }
    };
    Price(rounded.max(tick))
}

/// Deterministic Phase 7 exponential verification backoff (`250 ms` doubling up to `5_000 ms`) for
/// `attempt` (`0..12`).
#[must_use]
pub fn phase7_verify_backoff_ms(attempt: u8) -> u64 {
    let shift = u32::from(attempt.min(6));
    250_u64.saturating_mul(1_u64 << shift).min(5_000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seven_phase_plan_skips_zero_orders_shorts_first_slices_freeze_and_rounds_step_limits() {
        let positions = vec![
            // Long hedge (Bucket 3) — MUST go to Wave 2!
            LiveRestPosition {
                broker_id: BrokerId::Dhan,
                instrument_key: InstrumentKey(10),
                kind: InstrumentKind::Ce,
                net_qty: 150,
                lot_size: 75,
                freeze_qty: 1_800,
                tick_size_1e4: 500,
                reference_ltp: Price(500_000),
                lower_circuit: Price(500),
                upper_circuit: Price(2_000_000),
            },
            // Already closed manually on mobile (`net_qty == 0`) — MUST be skipped!
            LiveRestPosition {
                broker_id: BrokerId::Dhan,
                instrument_key: InstrumentKey(20),
                kind: InstrumentKind::Pe,
                net_qty: 0,
                lot_size: 75,
                freeze_qty: 1_800,
                tick_size_1e4: 500,
                reference_ltp: Price(1_000_000),
                lower_circuit: Price(500),
                upper_circuit: Price(2_000_000),
            },
            // Short option exceeding freeze_qty (`2_250` > `1_800`) — MUST be Bucket 1 sliced into 1800 + 450!
            LiveRestPosition {
                broker_id: BrokerId::Dhan,
                instrument_key: InstrumentKey(30),
                kind: InstrumentKind::Ce,
                net_qty: -2_250,
                lot_size: 75,
                freeze_qty: 1_800,
                tick_size_1e4: 500,
                reference_ltp: Price(1_000_000),
                lower_circuit: Price(500),
                upper_circuit: Price(2_000_000),
            },
            // Futures linear leg (Bucket 2) — follows Bucket 1 in Wave 1.
            LiveRestPosition {
                broker_id: BrokerId::Fyers,
                instrument_key: InstrumentKey(40),
                kind: InstrumentKind::Fut,
                net_qty: 100,
                lot_size: 50,
                freeze_qty: 500,
                tick_size_1e4: 1_000,
                reference_ltp: Price(60_000_000),
                lower_circuit: Price(54_000_000),
                upper_circuit: Price(66_000_000),
            },
        ];

        let plan = build_flatten_plan(&positions);
        assert_eq!(plan.skipped_zero_qty_count, 1);
        assert_eq!(plan.wave_1_short_and_linear.len(), 3);
        assert_eq!(
            plan.wave_1_short_and_linear[0].bucket,
            FlattenBucket::ShortOptions
        );
        assert_eq!(plan.wave_1_short_and_linear[0].qty, 1_800);
        assert!(plan.wave_1_short_and_linear[0].is_buy_to_close);
        assert_eq!(plan.wave_1_short_and_linear[1].qty, 450);
        assert_eq!(
            plan.wave_1_short_and_linear[2].bucket,
            FlattenBucket::FuturesAndEquities
        );
        assert_eq!(plan.wave_2_long_hedges.len(), 1);
        assert_eq!(
            plan.wave_2_long_hedges[0].bucket,
            FlattenBucket::LongOptionHedges
        );
        assert!(!plan.wave_2_long_hedges[0].is_buy_to_close);

        // 4-stage tick-rounded step-limit fallback (`±1% -> ±2% -> ±5% -> circuit`).
        let s0 =
            compute_step_limit_price(Price(1_000_000), true, 0, 500, Price(500), Price(1_200_000));
        let s1 =
            compute_step_limit_price(Price(1_000_000), true, 1, 500, Price(500), Price(1_200_000));
        let s2 =
            compute_step_limit_price(Price(1_000_000), true, 2, 500, Price(500), Price(1_200_000));
        let s3 =
            compute_step_limit_price(Price(1_000_000), true, 3, 500, Price(500), Price(1_200_000));
        assert_eq!(s0, Price(1_010_000));
        assert_eq!(s1, Price(1_020_000));
        assert_eq!(s2, Price(1_050_000));
        assert_eq!(s3, Price(1_200_000));
        assert_eq!(s0.0 % 500, 0);

        // Phase 7 backoff progression capped at 5_000 ms.
        assert_eq!(phase7_verify_backoff_ms(0), 250);
        assert_eq!(phase7_verify_backoff_ms(1), 500);
        assert_eq!(phase7_verify_backoff_ms(4), 4_000);
        assert_eq!(phase7_verify_backoff_ms(5), 5_000);
        assert_eq!(phase7_verify_backoff_ms(11), 5_000);
    }
}
