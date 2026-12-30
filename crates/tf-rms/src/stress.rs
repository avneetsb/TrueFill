//! `7 × 3` Spot × IV Black-76 stress matrix (`tf-p2-f2-t5`) evaluating
//! `[-1000, -500, -200, 0, +200, +500, +1000]` bps spot × `[-2000, 0, +2000]` bps relative IV
//! shocks with strict `[0.01, 5.00]` IV clamping so `NaN` can never propagate.

use serde::{Deserialize, Serialize};
use tf_black76::pricing::black76_greeks;
use tf_core::Paise;

/// Seven canonical spot shock points in basis points.
pub const SPOT_SHOCKS_BPS: [i32; 7] = [-1_000, -500, -200, 0, 200, 500, 1_000];
/// Three canonical relative IV shock points in basis points (`-20%`, `0%`, `+20%`).
pub const IV_SHOCKS_BPS: [i32; 3] = [-2_000, 0, 2_000];
/// Minimum clamped shocked implied volatility (`1%`).
pub const MIN_SHOCKED_IV: f64 = 0.01;
/// Maximum clamped shocked implied volatility (`500%`).
pub const MAX_SHOCKED_IV: f64 = 5.00;

/// Single option or futures leg evaluated under the `7 × 3` stress matrix.
#[derive(Clone, Debug, PartialEq)]
pub struct StressPositionLeg {
    /// Signed quantity (`> 0` long, `< 0` short).
    pub signed_qty: i64,
    /// Current forward/spot price in rupees.
    pub forward_inr: f64,
    /// Option strike price in rupees (`0.0` for linear futures/equity).
    pub strike_inr: f64,
    /// Time to expiry in seconds (`ACT/365F`).
    pub dt_sec: f64,
    /// Risk-free rate (e.g. `0.065`).
    pub rate: f64,
    /// Current implied volatility (`None` or non-finite falls back to `atm_iv` with `stale_iv_flag`).
    pub iv: Option<f64>,
    /// ATM fallback implied volatility.
    pub atm_fallback_iv: f64,
    /// `Some(true)` = Call, `Some(false)` = Put, `None` = linear futures/equity leg.
    pub option_is_call: Option<bool>,
}

/// Aggregated portfolio risk result of the `7 × 3` Spot × IV stress sweep.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StressMatrixReport {
    /// 21 scenario P&L values in exact integer paise (indexed `[spot_idx][iv_idx]`).
    pub grid_pnl_paise: [[Paise; 3]; 7],
    /// Worst-case tail loss across all 21 cells (`>= 0` in paise).
    pub worst_tail_loss: Paise,
    /// Aggregated portfolio Rupee Delta (`paise` per 1% spot move).
    pub net_delta_paise: Paise,
    /// Aggregated portfolio Rupee Gamma (`paise`).
    pub net_gamma_paise: Paise,
    /// Aggregated portfolio Rupee Vega (`paise` per +1% IV move).
    pub net_vega_paise: Paise,
    /// Aggregated portfolio daily Theta (`paise / day`).
    pub net_theta_paise: Paise,
    /// `true` if any leg fell back to ATM IV due to missing/non-finite IV.
    pub stale_iv_flag: bool,
}

/// Compute the complete `7 × 3` Spot × IV Black-76 stress matrix with zero `NaN` propagation.
#[must_use]
pub fn evaluate_7x3_stress_matrix(legs: &[StressPositionLeg]) -> StressMatrixReport {
    let mut grid = [[0_i128; 3]; 7];
    let mut net_delta = 0.0_f64;
    let mut net_gamma = 0.0_f64;
    let mut net_vega = 0.0_f64;
    let mut net_theta = 0.0_f64;
    let mut stale_iv_flag = false;

    for leg in legs {
        if leg.signed_qty == 0 || !leg.forward_inr.is_finite() || leg.forward_inr <= 0.0 {
            continue;
        }
        let qty_f = leg.signed_qty as f64;
        let base_iv = match leg.iv {
            Some(v) if v.is_finite() && v >= MIN_SHOCKED_IV => {
                v.clamp(MIN_SHOCKED_IV, MAX_SHOCKED_IV)
            }
            _ => {
                stale_iv_flag = true;
                leg.atm_fallback_iv.clamp(MIN_SHOCKED_IV, MAX_SHOCKED_IV)
            }
        };

        if let Some(is_call) = leg.option_is_call {
            let base_g = black76_greeks(
                leg.forward_inr,
                leg.strike_inr.max(0.01),
                leg.dt_sec.max(1.0),
                leg.rate,
                base_iv,
                is_call,
            );
            let base_price = match base_g {
                Ok(g) => {
                    net_delta += g.delta * qty_f * leg.forward_inr * 0.01;
                    net_gamma += g.gamma * qty_f * leg.forward_inr * leg.forward_inr * 0.0001;
                    net_vega += (g.vega / 100.0) * qty_f;
                    net_theta += g.theta_per_day * qty_f;
                    g.price
                }
                Err(_) => {
                    stale_iv_flag = true;
                    0.0
                }
            };

            for (si, &spot_bps) in SPOT_SHOCKS_BPS.iter().enumerate() {
                let shocked_fwd =
                    (leg.forward_inr * (1.0 + f64::from(spot_bps) / 10_000.0)).max(0.01);
                for (vi, &iv_bps) in IV_SHOCKS_BPS.iter().enumerate() {
                    let shocked_iv = (base_iv * (1.0 + f64::from(iv_bps) / 10_000.0))
                        .clamp(MIN_SHOCKED_IV, MAX_SHOCKED_IV);
                    let shocked_px = black76_greeks(
                        shocked_fwd,
                        leg.strike_inr.max(0.01),
                        leg.dt_sec.max(1.0),
                        leg.rate,
                        shocked_iv,
                        is_call,
                    )
                    .map_or(base_price, |g| g.price);
                    let pnl_paise = ((shocked_px - base_price) * qty_f * 100.0).round() as i128;
                    grid[si][vi] += pnl_paise;
                }
            }
        } else {
            // Linear futures/equity leg.
            net_delta += qty_f * leg.forward_inr * 0.01;
            for (si, &spot_bps) in SPOT_SHOCKS_BPS.iter().enumerate() {
                let d_fwd = leg.forward_inr * (f64::from(spot_bps) / 10_000.0);
                let pnl_paise = (d_fwd * qty_f * 100.0).round() as i128;
                for cell in &mut grid[si] {
                    *cell += pnl_paise;
                }
            }
        }
    }

    let mut grid_paise = [[Paise(0); 3]; 7];
    let mut worst_loss = 0_i128;
    for si in 0..7 {
        for vi in 0..3 {
            let v = grid[si][vi];
            grid_paise[si][vi] = Paise(v as i64);
            if v < 0 && -v > worst_loss {
                worst_loss = -v;
            }
        }
    }

    StressMatrixReport {
        grid_pnl_paise: grid_paise,
        worst_tail_loss: Paise(worst_loss as i64),
        net_delta_paise: Paise((net_delta * 100.0).round() as i64),
        net_gamma_paise: Paise((net_gamma * 100.0).round() as i64),
        net_vega_paise: Paise((net_vega * 100.0).round() as i64),
        net_theta_paise: Paise((net_theta * 100.0).round() as i64),
        stale_iv_flag,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stress_matrix_computes_tail_loss_and_clamps_missing_iv_without_nan() {
        let legs = vec![StressPositionLeg {
            signed_qty: -75,
            forward_inr: 24_500.0,
            strike_inr: 24_500.0,
            dt_sec: 5.0 * 86_400.0,
            rate: 0.065,
            iv: None, // forces ATM fallback + stale_iv_flag
            atm_fallback_iv: 0.16,
            option_is_call: Some(true),
        }];
        let rep = evaluate_7x3_stress_matrix(&legs);
        assert!(rep.stale_iv_flag);
        // Short call loses heavily on +10% spot +20% IV shock (row 6, col 2).
        assert!(rep.grid_pnl_paise[6][2].0 < 0);
        assert!(rep.worst_tail_loss.0 > 0);
        assert_eq!(rep.grid_pnl_paise[3][1], Paise(0));
    }
}
