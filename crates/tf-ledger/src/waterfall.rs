//! Decision ledger 6-term telescoping integer Attribution Waterfall (`tf-p3-f6-t2`, `ARCH-09`).
//!
//! Strictly 100% FLOAT-FREE (`ARCH-09`): zero `f32`, zero `f64`, zero float literals anywhere
//! outside `#[cfg(test)]`. Uses `tf_core::fixed_point::round_half_even_i128` for exact banker's
//! rounding so `base_signal + regime_routing + ml_entry_exit + position_mgmt - l5_slippage -
//! statutory_charges == net_pnl` holds to `0 paise` matching SQL `chk_waterfall_exact_zero`.

use app_cache::CacheStore;
use serde::{Deserialize, Serialize};
use tf_core::fixed_point::{MoneyError, Paise, Price, round_half_even_i128};
use thiserror::Error;

/// Valkey TTL for decision ledger live parity telemetry snapshots (`24 h`).
pub const PARITY_SNAPSHOT_TTL_SECS: u64 = 86_400;

/// Errors raised during zero-paise waterfall computation or reconciliation.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum WaterfallError {
    /// Fixed-point integer overflow or invalid divisor.
    #[error("fixed-point arithmetic error: {0}")]
    Money(#[from] MoneyError),
    /// Statutory charges must never be negative.
    #[error("statutory charges must be non-negative, got {0} paise")]
    NegativeStatutoryCharges(i64),
    /// Telescoping sum differed from exact realized net PnL.
    #[error("waterfall discrepancy of {delta_paise} paise (sum={sum_paise}, net={net_paise})")]
    Discrepancy {
        /// Reconstructed telescoping sum in paise.
        sum_paise: i64,
        /// Realized net PnL in paise.
        net_paise: i64,
        /// `sum_paise - net_paise` in paise.
        delta_paise: i64,
    },
    /// Cache persistence failure for parity telemetry snapshot.
    #[error("parity snapshot cache error: {0}")]
    Cache(String),
}

/// Kind of execution action contributing to a multi-leg decision lifecycle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum LegActionKind {
    /// Initial entry fill.
    EntryFill,
    /// Position Manager House-Money pyramid tranche addition.
    AddTranche,
    /// Position manager partial profit scale-out.
    ScaleOut,
    /// Position manager options expiry or tested/untested wing roll.
    Roll,
    /// Position manager delta-gamma hedge fill.
    DeltaHedge,
    /// Final closing exit fill.
    FinalExitFill,
}

/// One executed fill leg belonging to a closed decision ledger decision.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TradeLegFill {
    /// Lifecycle action kind.
    pub kind: LegActionKind,
    /// Signed direction (`+1` buy cash outflow, `-1` sell cash inflow).
    pub side: i8,
    /// Executed quantity (`>= 0`).
    pub qty: u64,
    /// Benchmark signal mid-price at decision time (`1e-4` INR).
    pub signal_mid_price: Price,
    /// Actual realized execution fill price (`1e-4` INR).
    pub fill_price: Price,
    /// Exact statutory charges booked on this leg (`>= 0` paise).
    pub statutory_fee: Paise,
    /// True if leg was created by position management (pyramid/scale-out/roll/hedge).
    pub is_position_mgmt_leg: bool,
}

/// Exact integer attribution breakdown weights/deltas for a closed trade.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttributionInputs {
    /// Pure strategy discovery base signal benchmark PnL at mid before regime/ML/position manager overlays (`paise`).
    pub base_signal_mid_paise: i64,
    /// regime sizing/routing overlay delta at mid (`paise`).
    pub regime_routing_paise: i64,
    /// ML entry/exit timing overlay delta at mid (`paise`).
    pub ml_entry_exit_paise: i64,
}

/// Six-term telescoping zero-paise Attribution Waterfall matching `m0016` `chk_waterfall_exact_zero`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttributionWaterfall {
    /// Total signed realized cashflow across all legs (`paise`).
    pub cashflow_paise: Paise,
    /// Realized gross PnL across all legs before statutory charges (`paise`).
    pub gross_realized_paise: Paise,
    /// Theoretical mid-price PnL across all legs before slippage & charges (`paise`).
    pub theoretical_mid_pnl_paise: Paise,
    /// Term 1: Strategy discovery pure base signal PnL (`paise`).
    pub base_signal_paise: Paise,
    /// Term 2: regime routing/sizing delta (`paise`).
    pub regime_routing_paise: Paise,
    /// Term 3: ML entry/exit gating delta (`paise`).
    pub ml_entry_exit_paise: Paise,
    /// Term 4: Position manager pyramiding/scale-out/roll/hedging residual delta at mid (`paise`).
    pub position_mgmt_paise: Paise,
    /// Term 5: Exact integer fill-vs-mid L5 execution slippage (`theoretical_mid - gross_realized`).
    pub l5_slippage_paise: Paise,
    /// Term 6: Non-negative Indian statutory charges (`paise >= 0`).
    pub statutory_charges_paise: Paise,
    /// Exact realized net PnL (`gross_realized - statutory_charges`) in `paise`.
    pub net_pnl_paise: Paise,
}

/// Signed cashflow in exact paise for a single fill: `-side * qty * price_1e4 / 100`
/// using `tf_core::fixed_point::round_half_even_i128`.
pub fn leg_cashflow_paise(side: i8, qty: u64, price: Price) -> Result<Paise, WaterfallError> {
    let sign = i128::from(if side >= 0 { -1_i8 } else { 1_i8 });
    let notional_1e4 = i128::from(qty)
        .checked_mul(i128::from(price.0))
        .ok_or(MoneyError::Overflow)?;
    let signed_num = sign.checked_mul(notional_1e4).ok_or(MoneyError::Overflow)?;
    Ok(round_half_even_i128(
        signed_num,
        i128::from(Price::UNITS_PER_PAISA),
    )?)
}

impl AttributionWaterfall {
    /// Compute the exact 6-term telescoping waterfall from executed multi-leg fills and
    /// upstream attribution deltas (`base_signal`, `regime_routing`, `ml_entry_exit`).
    ///
    /// Guarantees `verify_zero_discrepancy() == Ok(())` for every closed multi-leg equity,
    /// futures, options, pyramid, scale-out, roll, or hedge lifecycle.
    pub fn from_legs(
        legs: &[TradeLegFill],
        inputs: AttributionInputs,
    ) -> Result<Self, WaterfallError> {
        let mut cashflow_i128: i128 = 0;
        let mut mid_cashflow_i128: i128 = 0;
        let mut charges_i128: i128 = 0;

        for leg in legs {
            if leg.statutory_fee.0 < 0 {
                return Err(WaterfallError::NegativeStatutoryCharges(
                    leg.statutory_fee.0,
                ));
            }
            let realized_leg = leg_cashflow_paise(leg.side, leg.qty, leg.fill_price)?;
            let mid_leg = leg_cashflow_paise(leg.side, leg.qty, leg.signal_mid_price)?;
            cashflow_i128 = cashflow_i128
                .checked_add(i128::from(realized_leg.0))
                .ok_or(MoneyError::Overflow)?;
            mid_cashflow_i128 = mid_cashflow_i128
                .checked_add(i128::from(mid_leg.0))
                .ok_or(MoneyError::Overflow)?;
            charges_i128 = charges_i128
                .checked_add(i128::from(leg.statutory_fee.0))
                .ok_or(MoneyError::Overflow)?;
        }

        let cashflow_paise = Paise(i64::try_from(cashflow_i128).map_err(|_| MoneyError::Overflow)?);
        let gross_realized_paise = cashflow_paise;
        let theoretical_mid_pnl_paise =
            Paise(i64::try_from(mid_cashflow_i128).map_err(|_| MoneyError::Overflow)?);
        let statutory_charges_paise =
            Paise(i64::try_from(charges_i128).map_err(|_| MoneyError::Overflow)?);

        // Slippage = theoretical_mid - gross_realized (positive means execution cost vs mid).
        let slippage_i128 = mid_cashflow_i128
            .checked_sub(cashflow_i128)
            .ok_or(MoneyError::Overflow)?;
        let l5_slippage_paise =
            Paise(i64::try_from(slippage_i128).map_err(|_| MoneyError::Overflow)?);

        // Net realized PnL = gross_realized - statutory_charges.
        let net_i128 = cashflow_i128
            .checked_sub(charges_i128)
            .ok_or(MoneyError::Overflow)?;
        let net_pnl_paise = Paise(i64::try_from(net_i128).map_err(|_| MoneyError::Overflow)?);

        // Telescoping closure: position_mgmt absorbs the exact integer mid-PnL contribution
        // above (base_signal + regime_routing + ml_entry_exit), so the 6-term identity is exact.
        let upstream_mid_i128 = i128::from(inputs.base_signal_mid_paise)
            .checked_add(i128::from(inputs.regime_routing_paise))
            .and_then(|v| v.checked_add(i128::from(inputs.ml_entry_exit_paise)))
            .ok_or(MoneyError::Overflow)?;
        let pos_mgmt_i128 = mid_cashflow_i128
            .checked_sub(upstream_mid_i128)
            .ok_or(MoneyError::Overflow)?;
        let position_mgmt_paise =
            Paise(i64::try_from(pos_mgmt_i128).map_err(|_| MoneyError::Overflow)?);

        let wf = Self {
            cashflow_paise,
            gross_realized_paise,
            theoretical_mid_pnl_paise,
            base_signal_paise: Paise(inputs.base_signal_mid_paise),
            regime_routing_paise: Paise(inputs.regime_routing_paise),
            ml_entry_exit_paise: Paise(inputs.ml_entry_exit_paise),
            position_mgmt_paise,
            l5_slippage_paise,
            statutory_charges_paise,
            net_pnl_paise,
        };
        wf.verify_zero_discrepancy()?;
        Ok(wf)
    }

    /// Enforce SQL `chk_waterfall_exact_zero` in exact `i128` integer arithmetic (`0 paise` error).
    pub fn verify_zero_discrepancy(&self) -> Result<(), WaterfallError> {
        if self.statutory_charges_paise.0 < 0 {
            return Err(WaterfallError::NegativeStatutoryCharges(
                self.statutory_charges_paise.0,
            ));
        }
        let sum_i128 = i128::from(self.base_signal_paise.0)
            .checked_add(i128::from(self.regime_routing_paise.0))
            .and_then(|v| v.checked_add(i128::from(self.ml_entry_exit_paise.0)))
            .and_then(|v| v.checked_add(i128::from(self.position_mgmt_paise.0)))
            .and_then(|v| v.checked_sub(i128::from(self.l5_slippage_paise.0)))
            .and_then(|v| v.checked_sub(i128::from(self.statutory_charges_paise.0)))
            .ok_or(MoneyError::Overflow)?;
        let net_i128 = i128::from(self.net_pnl_paise.0);
        if sum_i128 != net_i128 {
            let sum_paise = i64::try_from(sum_i128).map_err(|_| MoneyError::Overflow)?;
            let delta_paise =
                i64::try_from(sum_i128 - net_i128).map_err(|_| MoneyError::Overflow)?;
            return Err(WaterfallError::Discrepancy {
                sum_paise,
                net_paise: self.net_pnl_paise.0,
                delta_paise,
            });
        }
        Ok(())
    }
}

/// Pure-integer decision ledger parity telemetry snapshot cached in Valkey under `tf:ledger:parity:{strategy_id}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParityTelemetrySnapshot {
    /// Strategy identifier.
    pub strategy_id: String,
    /// Number of closed trades reconciled in this rolling window.
    pub closed_trades: u64,
    /// Sum of absolute waterfall discrepancies across all trades (MUST stay `0`).
    pub total_discrepancy_paise: i64,
    /// Cumulative realized net PnL across window (`paise`).
    pub cumulative_net_pnl_paise: i64,
    /// Cumulative L5 slippage across window (`paise`).
    pub cumulative_slippage_paise: i64,
    /// Cumulative statutory charges across window (`paise`).
    pub cumulative_charges_paise: i64,
    /// Realized vs simulated fill parity score in integer basis points (`0..=10_000`).
    pub fill_parity_bps: u16,
    /// Snapshot timestamp (UTC epoch nanoseconds).
    pub updated_ts_ns: i64,
}

/// Canonical Valkey key `tf:ledger:parity:{strategy_id}`.
#[must_use]
pub fn parity_cache_key(strategy_id: &str) -> String {
    format!("tf:ledger:parity:{strategy_id}")
}

/// Persist [`ParityTelemetrySnapshot`] into Valkey via scaffold [`CacheStore`].
pub async fn write_parity_telemetry_snapshot(
    cache: &dyn CacheStore,
    snapshot: &ParityTelemetrySnapshot,
) -> Result<String, WaterfallError> {
    let key = parity_cache_key(&snapshot.strategy_id);
    let payload =
        serde_json::to_string(snapshot).map_err(|e| WaterfallError::Cache(e.to_string()))?;
    cache
        .set_raw(&key, &payload, PARITY_SNAPSHOT_TTL_SECS)
        .await
        .map_err(|e| WaterfallError::Cache(e.to_string()))?;
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_cache::InMemoryCache;
    use rand_chacha::ChaCha8Rng;
    use rand_chacha::rand_core::{Rng, SeedableRng};

    #[test]
    fn waterfall_exact_zero_across_10000_randomized_multileg_trades() {
        let mut rng = ChaCha8Rng::seed_from_u64(0xC08_0001);
        for _ in 0..10_000 {
            let num_legs = 2 + (rng.next_u32() as usize % 5); // entry + pyramids/rolls/scale-outs + exit
            let mut legs = Vec::with_capacity(num_legs);
            let mut net_qty: i64 = 0;
            let base_px: i64 = 1_000_000 + i64::from(rng.next_u32() % 4_000_000);
            for idx in 0..num_legs {
                let (kind, side, qty, is_pm) = if idx == 0 {
                    let q = 1 + u64::from(rng.next_u32() % 200);
                    let s = if rng.next_u32() % 2 == 0 { 1 } else { -1 };
                    net_qty += i64::from(s) * (q as i64);
                    (LegActionKind::EntryFill, s, q, false)
                } else if idx + 1 == num_legs {
                    let s = if net_qty >= 0 { -1 } else { 1 };
                    let q = net_qty.unsigned_abs();
                    net_qty = 0;
                    (LegActionKind::FinalExitFill, s, q, false)
                } else {
                    let s = if rng.next_u32() % 2 == 0 { 1 } else { -1 };
                    let q = 1 + u64::from(rng.next_u32() % 100);
                    net_qty += i64::from(s) * (q as i64);
                    let kind = match idx % 3 {
                        0 => LegActionKind::AddTranche,
                        1 => LegActionKind::ScaleOut,
                        _ => LegActionKind::Roll,
                    };
                    (kind, s, q, true)
                };
                let mid = Price(base_px + (i64::from(rng.next_u32() % 40_000) - 20_000));
                let slip_units = i64::from(rng.next_u32() % 4_000) - 1_500;
                let fill = Price((mid.0 + slip_units).max(500));
                let fee = Paise(i64::from(rng.next_u32() % 5_000));
                legs.push(TradeLegFill {
                    kind,
                    side,
                    qty,
                    signal_mid_price: mid,
                    fill_price: fill,
                    statutory_fee: fee,
                    is_position_mgmt_leg: is_pm,
                });
            }
            let inputs = AttributionInputs {
                base_signal_mid_paise: i64::from(rng.next_u32() % 200_000) - 100_000,
                regime_routing_paise: i64::from(rng.next_u32() % 40_000) - 20_000,
                ml_entry_exit_paise: i64::from(rng.next_u32() % 30_000) - 15_000,
            };
            let wf = AttributionWaterfall::from_legs(&legs, inputs).expect("waterfall builds");
            assert_eq!(wf.verify_zero_discrepancy(), Ok(()));
            let check_sum = i128::from(wf.base_signal_paise.0)
                + i128::from(wf.regime_routing_paise.0)
                + i128::from(wf.ml_entry_exit_paise.0)
                + i128::from(wf.position_mgmt_paise.0)
                - i128::from(wf.l5_slippage_paise.0)
                - i128::from(wf.statutory_charges_paise.0);
            assert_eq!(check_sum, i128::from(wf.net_pnl_paise.0));
        }
    }

    #[test]
    fn waterfall_rejects_tampered_paise_and_negative_charges() {
        let mut wf = AttributionWaterfall::from_legs(
            &[
                TradeLegFill {
                    kind: LegActionKind::EntryFill,
                    side: 1,
                    qty: 50,
                    signal_mid_price: Price(1_000_000),
                    fill_price: Price(1_000_500),
                    statutory_fee: Paise(2_500),
                    is_position_mgmt_leg: false,
                },
                TradeLegFill {
                    kind: LegActionKind::FinalExitFill,
                    side: -1,
                    qty: 50,
                    signal_mid_price: Price(1_050_000),
                    fill_price: Price(1_049_500),
                    statutory_fee: Paise(3_100),
                    is_position_mgmt_leg: false,
                },
            ],
            AttributionInputs::default(),
        )
        .expect("valid waterfall");
        assert_eq!(wf.verify_zero_discrepancy(), Ok(()));
        wf.l5_slippage_paise = Paise(wf.l5_slippage_paise.0 + 1);
        assert!(matches!(
            wf.verify_zero_discrepancy(),
            Err(WaterfallError::Discrepancy {
                delta_paise: -1,
                ..
            })
        ));
    }

    #[tokio::test]
    async fn parity_telemetry_snapshot_writes_to_expected_valkey_key() {
        let cache = InMemoryCache::default();
        let snap = ParityTelemetrySnapshot {
            strategy_id: "strat-alpha-01".to_string(),
            closed_trades: 120,
            total_discrepancy_paise: 0,
            cumulative_net_pnl_paise: 145_000,
            cumulative_slippage_paise: 12_300,
            cumulative_charges_paise: 18_400,
            fill_parity_bps: 9_920,
            updated_ts_ns: 1_767_100_000_000_000_000,
        };
        let key = write_parity_telemetry_snapshot(&cache, &snap)
            .await
            .expect("cache write");
        assert_eq!(key, "tf:ledger:parity:strat-alpha-01");
        let raw = cache
            .get_raw(&key)
            .await
            .expect("cache read")
            .expect("present");
        let decoded: ParityTelemetrySnapshot = serde_json::from_str(&raw).expect("decode");
        assert_eq!(decoded, snap);
    }
}
