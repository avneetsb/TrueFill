//! Zero-tuning diagnostic `edge_probe` (`tf-p1-f10-t3`): fixed parameterless integer signal
//! clarity score strictly isolated from the C14 research trial registry (`ARCH-13`).

use serde::{Deserialize, Serialize};

/// Pure-integer bar series summary consumed by the zero-tuning diagnostic probe.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EdgeProbeInput {
    /// Recent integer closing prices (`1e-4` INR) ordered chronologically.
    pub closes_1e4: Vec<i64>,
    /// Recent integer high-low ranges (`1e-4` INR) matching `closes_1e4`.
    pub ranges_1e4: Vec<i64>,
}

/// Output of the zero-tuning diagnostic `edge_probe`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EdgeProbeResult {
    /// Signal-to-noise clarity score clamped to `0..=10_000` integer bps.
    pub signal_clarity_bps: i32,
    /// Guaranteed `0`: zero parameter grid sweeps performed.
    pub parameter_grid_size: u32,
    /// Guaranteed `0`: zero external research registry writes performed.
    pub registry_writes: u32,
}

/// Execute the fixed, parameterless integer diagnostic probe over recent bars:
/// computes net directional efficiency `|C_last - C_first| * 10_000 / sum(|ΔC| + range/2)`
/// clamped to `0..=10_000` bps using `i128` intermediates and zero floating-point math.
#[must_use]
pub fn run_zero_tuning_edge_probe(input: &EdgeProbeInput) -> EdgeProbeResult {
    if input.closes_1e4.len() < 2 {
        return EdgeProbeResult {
            signal_clarity_bps: 0,
            parameter_grid_size: 0,
            registry_writes: 0,
        };
    }
    let first = i128::from(input.closes_1e4[0]);
    let last = i128::from(input.closes_1e4[input.closes_1e4.len() - 1]);
    let net_move = (last - first).abs();

    let mut path_len: i128 = 0;
    for pair in input.closes_1e4.windows(2) {
        path_len += (i128::from(pair[1]) - i128::from(pair[0])).abs();
    }
    let range_noise: i128 = input
        .ranges_1e4
        .iter()
        .map(|&r| i128::from(r.max(0)) / 2)
        .sum();
    let denom = path_len + range_noise;
    let bps = if denom <= 0 {
        0
    } else {
        ((net_move * 10_000) / denom).clamp(0, 10_000) as i32
    };

    EdgeProbeResult {
        signal_clarity_bps: bps,
        parameter_grid_size: 0,
        registry_writes: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_tuning_probe_is_deterministic_integer_and_isolated() {
        let trending = EdgeProbeInput {
            closes_1e4: vec![1_000_000, 1_010_000, 1_020_000, 1_030_000, 1_040_000],
            ranges_1e4: vec![2_000, 2_000, 2_000, 2_000, 2_000],
        };
        let choppy = EdgeProbeInput {
            closes_1e4: vec![1_000_000, 1_020_000, 1_000_000, 1_020_000, 1_000_000],
            ranges_1e4: vec![20_000, 20_000, 20_000, 20_000, 20_000],
        };

        let r_trend = run_zero_tuning_edge_probe(&trending);
        let r_chop = run_zero_tuning_edge_probe(&choppy);
        assert_eq!(r_trend.parameter_grid_size, 0);
        assert_eq!(r_trend.registry_writes, 0);
        assert!(r_trend.signal_clarity_bps > 8_000);
        assert_eq!(r_chop.signal_clarity_bps, 0);
        assert_eq!(r_trend, run_zero_tuning_edge_probe(&trending));
    }
}
