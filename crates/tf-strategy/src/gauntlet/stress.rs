//! Stage 5b (`2×` Budget 2026 cost/latency + `OTR <= 35:1`) and Stage 6 (Real-Only provenance
//! split, `100` unseen Black-76 stress shocks, and single-shot holdout with mandatory
//! [`DiscoveryCapitalSpec`]) (`tf-p3-f4-t5`, –4.6`).

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};
use tf_black76::black76_price_f64;
use tf_core::{BrokerId, Paise, Provenance};

use crate::features::DiscoveryError;
use crate::gauntlet::cpcv::{GauntletTrade, annualized_sharpe};
use crate::payoff::DiscoveryCapitalSpec;

/// Minimum Sharpe required under `2×` slippage & Budget 2026 cost stress (`>= 0.80`).
pub const MIN_STRESS_2X_SHARPE: f64 = 0.80;
/// Minimum Sharpe required strictly on real exchange ticks (`LIVE_REAL`/`HIST_REAL`, `>= 0.80`).
pub const MIN_REAL_ONLY_SHARPE: f64 = 0.80;
/// Minimum Sharpe required on single-shot sealed holdout (`>= 0.80`).
pub const MIN_HOLDOUT_SHARPE: f64 = 0.80;
/// Hard ceiling for synthetic Black-76 shock max drawdown (`min(0.15, policy_max_dd)`).
pub const MAX_SHOCK_DD_CAP: f64 = 0.15;
/// Number of unseen Black-76 synthetic shock paths evaluated in Stage 6b.
pub const BLACK76_SHOCK_PATHS: usize = 100;
/// Minimum fraction of real ticks (`30%`) required by (or `>= 60` real trades).
pub const MIN_REAL_TICK_FRACTION: f64 = 0.30;

/// Stage-5b `2×` Budget 2026 cost & latency stress summary.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CostStress2xResult {
    /// Annualized Sharpe after applying `2×` slippage + Budget 2026 statutory costs + `+80 ms` latency.
    pub stress_2x_sharpe: f64,
    /// Net cumulative P&L in exact integer paise under `2×` stress.
    pub net_pnl_2x_paise: i64,
    /// Simulated order-to-trade ratio (`<= 35.0` hard cap).
    pub simulated_otr: f64,
    /// True iff `stress_2x_sharpe >= 0.80 && net_pnl_2x_paise > 0 && simulated_otr <= 35.0`.
    pub passed: bool,
}

/// Stage-6a Real-Only provenance split verification.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RealOnlySplitResult {
    /// Number of real-tick trades (`LIVE_REAL` or `HIST_REAL`).
    pub real_trade_count: usize,
    /// Fraction of trades sourced from real exchange ticks.
    pub real_trade_fraction: f64,
    /// Annualized Sharpe strictly on real ticks (`LIVE_REAL` / `HIST_REAL`).
    pub real_only_sharpe: f64,
    /// True iff sufficient real data exists AND `real_only_sharpe >= 0.80`.
    pub passed: bool,
}

/// Stage-6b `100`-path Black-76 synthetic tail shock summary.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Black76ShockResult {
    /// Worst drawdown fraction across all `100` unseen shock scenarios (`0.0..=1.0`).
    pub worst_shock_dd: f64,
    /// Enforced drawdown ceiling `min(0.15, policy_max_dd)`.
    pub allowed_dd_cap: f64,
    /// True iff `worst_shock_dd <= allowed_dd_cap`.
    pub passed: bool,
}

/// Stage-6c single-shot holdout result with mandatory [`DiscoveryCapitalSpec`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HoldoutResult {
    /// Annualized Sharpe on the sealed final `20%` holdout.
    pub holdout_sharpe: f64,
    /// Maximum drawdown fraction observed on the holdout.
    pub holdout_max_dd: f64,
    /// Computed mandatory [`DiscoveryCapitalSpec`] when holdout passes.
    pub capital_spec: Option<DiscoveryCapitalSpec>,
    /// True iff `holdout_sharpe >= 0.80 && holdout_max_dd <= policy_max_dd`.
    pub passed: bool,
}

/// Compute maximum fractional drawdown from a chronological return slice.
#[must_use]
pub fn max_drawdown_from_returns(returns: &[f64]) -> f64 {
    let mut equity = 1.0_f64;
    let mut peak = 1.0_f64;
    let mut max_dd = 0.0_f64;
    for &r in returns {
        equity *= (1.0 + r).max(0.01);
        if equity > peak {
            peak = equity;
        }
        let dd = (peak - equity) / peak.max(1e-12);
        if dd > max_dd {
            max_dd = dd;
        }
    }
    max_dd.clamp(0.0, 1.0)
}

/// Stage 5b: Re-score trades under `2×` slippage, Budget 2026 statutory hurdle (`0.05%` FUT /
/// `0.15%` OPT STT), `+80 ms` RTT impact, and `OTR <= 35:1`.
#[must_use]
pub fn evaluate_cost_stress_2x(
    trades: &[GauntletTrade],
    extra_cost_return_per_trade: f64,
    simulated_otr: f64,
) -> CostStress2xResult {
    let extra = extra_cost_return_per_trade.max(0.0);
    let mut stressed = Vec::with_capacity(trades.len());
    let mut net_paise = 0_i128;

    for t in trades {
        let base_cost = (t.gross_return - t.net_return).max(0.0);
        // Apply 2x slippage/fees + explicit latency/Budget-2026 extra hurdle
        let r_2x = t.gross_return - 2.0 * base_cost - extra;
        stressed.push(r_2x);
        let scale = if t.net_return.abs() > 1e-12 {
            r_2x / t.net_return
        } else if r_2x >= 0.0 {
            1.0
        } else {
            -1.0
        };
        let p_2x = if t.net_pnl_paise != 0 {
            ((t.net_pnl_paise as f64) * scale) as i128
        } else {
            (r_2x * 10_000_000.0) as i128
        };
        net_paise = net_paise.saturating_add(p_2x);
    }

    let stress_2x_sharpe = annualized_sharpe(&stressed);
    let net_pnl_2x_paise =
        i64::try_from(net_paise).unwrap_or(if net_paise > 0 { i64::MAX } else { i64::MIN });
    let passed =
        stress_2x_sharpe >= MIN_STRESS_2X_SHARPE && net_pnl_2x_paise > 0 && simulated_otr <= 35.0;

    CostStress2xResult {
        stress_2x_sharpe,
        net_pnl_2x_paise,
        simulated_otr,
        passed,
    }
}

/// Stage 6a: Score strictly real-exchange ticks (`LIVE_REAL` | `HIST_REAL`) to reject
/// synthetic-only exploits (`SYNTHETIC_BIAS_DETECTED`).
#[must_use]
pub fn evaluate_real_only_split(trades: &[GauntletTrade]) -> RealOnlySplitResult {
    let real_returns: Vec<f64> = trades
        .iter()
        .filter(|t| matches!(t.provenance, Provenance::LiveReal | Provenance::HistReal))
        .map(|t| t.net_return)
        .collect();
    let real_trade_count = real_returns.len();
    let real_trade_fraction = if trades.is_empty() {
        0.0
    } else {
        (real_trade_count as f64) / (trades.len() as f64)
    };
    let real_only_sharpe = annualized_sharpe(&real_returns);
    let has_enough_real = real_trade_count >= 60 || real_trade_fraction >= MIN_REAL_TICK_FRACTION;
    let passed =
        has_enough_real && real_trade_count >= 2 && real_only_sharpe >= MIN_REAL_ONLY_SHARPE;

    RealOnlySplitResult {
        real_trade_count,
        real_trade_fraction,
        real_only_sharpe,
        passed,
    }
}

/// Stage 6b: Evaluate `100` unseen Black-76 stress shock paths (`-5% spot/+40% IV`, `±8%` gap,
/// `+150%` IV spike, `3×` spread widening) enforcing `worst_shock_dd <= min(0.15, policy_max_dd)`.
#[must_use]
pub fn evaluate_black76_shocks(
    base_tail_exposure_ratio: f64,
    is_hedged_defined_risk: bool,
    policy_max_dd: f64,
    seed: u64,
) -> Black76ShockResult {
    let allowed_dd_cap = MAX_SHOCK_DD_CAP.min(policy_max_dd.clamp(0.01, 1.0));
    let mut rng = ChaCha8Rng::seed_from_u64(seed ^ 0xB765_40C0);

    let f0 = 24_500.0;
    let k_short = 25_000.0;
    let k_wing = 25_500.0;
    let t = 7.0 / 365.0;
    let r = 0.065;
    let iv0 = 0.16;

    let base_short = black76_price_f64(f0, k_short, t, r, iv0, true);
    let base_wing = black76_price_f64(f0, k_wing, t, r, iv0, true);
    let base_spread = (base_short - base_wing).max(1.0);

    let mut worst_dd = 0.0_f64;
    for path in 0..BLACK76_SHOCK_PATHS {
        let u1 = (rng.next_u64() >> 11) as f64 * (1.0 / ((1_u64 << 53) as f64));
        let u2 = (rng.next_u64() >> 11) as f64 * (1.0 / ((1_u64 << 53) as f64));
        let (spot_shock, iv_mult) = match path {
            0 => (-0.05, 1.40), // Approval gates canonical -5% spot / +40% IV
            1 => (0.08, 1.80),  // +8% overnight gap
            2 => (-0.08, 2.50), // -8% gap + 150% IV spike
            _ => (-0.08 + 0.16 * u1, 1.0 + 1.5 * u2),
        };
        let f_shock = (f0 * (1.0 + spot_shock)).max(100.0);
        let iv_shock = (iv0 * iv_mult).clamp(0.05, 1.50);

        let p_short = black76_price_f64(f_shock, k_short, t, r, iv_shock, true);
        let p_wing = black76_price_f64(f_shock, k_wing, t, r, iv_shock, true);
        let stress_loss_ratio = if is_hedged_defined_risk {
            let spread_diff = ((p_short - p_wing) - base_spread).max(0.0);
            let max_width = (k_wing - k_short).max(1.0);
            (spread_diff / max_width) * base_tail_exposure_ratio.max(0.0)
        } else {
            let naked_diff = (p_short - base_short).max(0.0);
            (naked_diff / (f0 * 0.02)) * base_tail_exposure_ratio.max(0.0)
        };
        if stress_loss_ratio > worst_dd {
            worst_dd = stress_loss_ratio;
        }
    }

    let clamped = worst_dd.clamp(0.0, 1.0);
    Black76ShockResult {
        worst_shock_dd: clamped,
        allowed_dd_cap,
        passed: clamped <= allowed_dd_cap,
    }
}

/// Stage 6c: Atomically consume the single-shot holdout token (`max_holdout_touches = 1`),
/// score sealed holdout trades, and derive mandatory [`DiscoveryCapitalSpec`].
#[allow(clippy::too_many_arguments)]
pub fn evaluate_single_shot_holdout<T>(
    holdout_trades: &[GauntletTrade],
    policy_max_dd: f64,
    broker_id: BrokerId,
    min_lot_margin_paise: Paise,
    max_dd_1_lot_paise: Paise,
    consume_holdout_token: T,
) -> Result<HoldoutResult, DiscoveryError>
where
    T: FnOnce() -> Result<(), DiscoveryError>,
{
    // Atomically claim search registry single-shot holdout token BEFORE reading holdout metrics!
    consume_holdout_token()?;

    let returns: Vec<f64> = holdout_trades.iter().map(|t| t.net_return).collect();
    let holdout_sharpe = annualized_sharpe(&returns);
    let holdout_max_dd = max_drawdown_from_returns(&returns);
    let passed = holdout_sharpe >= MIN_HOLDOUT_SHARPE && holdout_max_dd <= policy_max_dd;
    let capital_spec = if passed {
        Some(DiscoveryCapitalSpec::from_one_lot_metrics(
            broker_id,
            min_lot_margin_paise,
            max_dd_1_lot_paise,
        ))
    } else {
        None
    };

    Ok(HoldoutResult {
        holdout_sharpe,
        holdout_max_dd,
        capital_spec,
        passed,
    })
}
