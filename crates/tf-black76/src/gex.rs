//! Net Dealer Gamma Exposure (`GEX`) per strike and zero-gamma flip interpolation.

use serde::{Deserialize, Serialize};

/// Input contract metrics for a single strike and option side (`CE` or `PE`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StrikeGexInput {
    /// Option strike price `K` in INR.
    pub strike: f64,
    /// `true` for Call (`CE`, `+1` dealer gamma sign), `false` for Put (`PE`, `-1` dealer sign).
    pub is_call: bool,
    /// Black-76 analytical gamma (`d^2V / dF^2 >= 0`).
    pub gamma: f64,
    /// Open interest in contracts / shares (pre-multiplied or multiplied by `lot_size`).
    pub open_interest: u64,
    /// Contract lot size multiplier (`1` if `open_interest` is already in quantity units).
    pub lot_size: u32,
}

/// Aggregated net Dealer GEX at a single strike `K`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StrikeGexPoint {
    /// Option strike `K`.
    pub strike: f64,
    /// Call-side positive Dealer GEX contribution (INR per 1% spot move).
    pub call_gex: f64,
    /// Put-side negative Dealer GEX contribution (INR per 1% spot move).
    pub put_gex: f64,
    /// Net Dealer GEX (`call_gex + put_gex`).
    pub net_gex: f64,
}

/// Chain-level Dealer GEX summary consumed by C06 regime engine and UI option-chain overlay.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ChainGexSummary {
    /// Underlying futures/forward reference price `F`.
    pub forward: f64,
    /// Per-strike GEX sorted strictly ascending by `strike`.
    pub strikes: Vec<StrikeGexPoint>,
    /// Total net Dealer GEX across the chain.
    pub total_net_gex: f64,
    /// Linearly interpolated strike where cumulative or strike-level net GEX crosses zero.
    pub zero_gamma_flip_strike: Option<f64>,
    /// Strike holding the largest positive call gamma wall.
    pub call_wall_strike: Option<f64>,
    /// Strike holding the largest magnitude negative put gamma wall.
    pub put_wall_strike: Option<f64>,
}

/// Computes per-strike Dealer `GEX(K) = sign * gamma * OI * lot_size * F^2 * 0.01`,
/// chain total net GEX, call/put gamma walls, and linear zero-gamma flip strike.
#[must_use]
pub fn compute_chain_gex(forward: f64, inputs: &[StrikeGexInput]) -> ChainGexSummary {
    if !forward.is_finite() || forward <= 0.0 || inputs.is_empty() {
        return ChainGexSummary {
            forward,
            strikes: Vec::new(),
            total_net_gex: 0.0,
            zero_gamma_flip_strike: None,
            call_wall_strike: None,
            put_wall_strike: None,
        };
    }

    let mut sorted: Vec<StrikeGexInput> = inputs
        .iter()
        .copied()
        .filter(|x| x.strike.is_finite() && x.gamma.is_finite() && x.gamma >= 0.0)
        .collect();
    sorted.sort_by(|a, b| a.strike.total_cmp(&b.strike));

    let f2_scale = forward * forward * 0.01;
    let mut strikes: Vec<StrikeGexPoint> = Vec::new();
    for item in sorted {
        let magnitude =
            item.gamma * (item.open_interest as f64) * f64::from(item.lot_size) * f2_scale;
        let signed = if item.is_call { magnitude } else { -magnitude };
        if let Some(last) = strikes.last_mut()
            && (last.strike - item.strike).abs() <= 1e-6
        {
            if item.is_call {
                last.call_gex += signed;
            } else {
                last.put_gex += signed;
            }
            last.net_gex = last.call_gex + last.put_gex;
        } else {
            strikes.push(StrikeGexPoint {
                strike: item.strike,
                call_gex: if item.is_call { signed } else { 0.0 },
                put_gex: if item.is_call { 0.0 } else { signed },
                net_gex: signed,
            });
        }
    }

    let total_net_gex: f64 = strikes.iter().map(|p| p.net_gex).sum();

    let call_wall_strike = strikes
        .iter()
        .max_by(|a, b| a.call_gex.total_cmp(&b.call_gex))
        .filter(|p| p.call_gex > 0.0)
        .map(|p| p.strike);

    let put_wall_strike = strikes
        .iter()
        .min_by(|a, b| a.put_gex.total_cmp(&b.put_gex))
        .filter(|p| p.put_gex < 0.0)
        .map(|p| p.strike);

    // Find zero-gamma flip closest to current forward where strike net_gex crosses 0.
    let mut best_flip: Option<(f64, f64)> = None;
    for pair in strikes.windows(2) {
        let a = pair[0];
        let b = pair[1];
        if (a.net_gex <= 0.0 && b.net_gex >= 0.0) || (a.net_gex >= 0.0 && b.net_gex <= 0.0) {
            let denom = b.net_gex - a.net_gex;
            if denom.abs() > 1e-12 {
                let frac = (-a.net_gex) / denom;
                let flip = a.strike + frac * (b.strike - a.strike);
                let dist = (flip - forward).abs();
                if best_flip.is_none_or(|(_, d)| dist < d) {
                    best_flip = Some((flip, dist));
                }
            }
        }
    }

    ChainGexSummary {
        forward,
        strikes,
        total_net_gex,
        zero_gamma_flip_strike: best_flip.map(|(k, _)| k),
        call_wall_strike,
        put_wall_strike,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_dealer_gex_walls_and_zero_gamma_flip() {
        let forward = 24_500.0;
        let inputs = [
            StrikeGexInput {
                strike: 24_400.0,
                is_call: false,
                gamma: 0.0012,
                open_interest: 100_000,
                lot_size: 65,
            },
            StrikeGexInput {
                strike: 24_500.0,
                is_call: false,
                gamma: 0.0015,
                open_interest: 40_000,
                lot_size: 65,
            },
            StrikeGexInput {
                strike: 24_500.0,
                is_call: true,
                gamma: 0.0015,
                open_interest: 40_000,
                lot_size: 65,
            },
            StrikeGexInput {
                strike: 24_600.0,
                is_call: true,
                gamma: 0.0012,
                open_interest: 120_000,
                lot_size: 65,
            },
        ];

        let summary = compute_chain_gex(forward, &inputs);
        assert_eq!(summary.strikes.len(), 3);
        assert_eq!(summary.call_wall_strike, Some(24_600.0));
        assert_eq!(summary.put_wall_strike, Some(24_400.0));
        assert!(summary.total_net_gex > 0.0);
        let flip = summary.zero_gamma_flip_strike.expect("flip strike");
        assert!(
            (flip - 24_500.0).abs() < 1e-6,
            "expected 24500 flip, got {flip}"
        );
    }
}
