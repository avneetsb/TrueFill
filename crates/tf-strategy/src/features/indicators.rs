//! Family 1: Strictly causal technical indicators (`EMA`, `RSI`, `ATR`, `SuperTrend`,
//! `AnchoredVWAP`, `Bollinger`, `Keltner`, `ADX`) with exact `W_min` warm-up masking and
//! zero-allocation fixed ring buffers (`SUB-C04 §1.2`).

use crate::features::{FeatureStatus, safe_div};

/// Maximum trailing window supported inside fixed-capacity ring buffers.
const MAX_BB_WINDOW: usize = 64;

/// Output bundle of all Family 1 causal technical indicators at bar `t`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct IndicatorOutputs {
    /// `EMA(20)` value and status (`W_min = 60`).
    pub ema_20: (f64, FeatureStatus),
    /// `EMA(50)` value and status (`W_min = 150`).
    pub ema_50: (f64, FeatureStatus),
    /// Wilder `RSI(14)` in `[0, 100]` (`W_min = 29`).
    pub rsi_14: (f64, FeatureStatus),
    /// Wilder `ATR(14)` (`W_min = 28`).
    pub atr_14: (f64, FeatureStatus),
    /// `SuperTrend(10, 3.0)` active band price (`W_min = 21`).
    pub supertrend_band: (f64, FeatureStatus),
    /// `SuperTrend(10, 3.0)` direction (`+1.0` bullish, `-1.0` bearish).
    pub supertrend_dir: (f64, FeatureStatus),
    /// Session-anchored VWAP (`W_min = 1`).
    pub anchored_vwap: (f64, FeatureStatus),
    /// Bollinger `%B` `(20, 2.0)` (`W_min = 20`).
    pub bb_pct_b: (f64, FeatureStatus),
    /// Bollinger bandwidth in basis points (`W_min = 20`).
    pub bb_width_bps: (f64, FeatureStatus),
    /// Keltner `(20, 14, 2.0)` upper band (`W_min = 60`).
    pub keltner_upper: (f64, FeatureStatus),
    /// Keltner `(20, 14, 2.0)` lower band (`W_min = 60`).
    pub keltner_lower: (f64, FeatureStatus),
    /// Wilder `ADX(14)` in `[0, 100]` (`W_min = 42`).
    pub adx_14: (f64, FeatureStatus),
}

/// Zero-allocation causal EMA recursion (`W_min = 3 * period`).
#[derive(Clone, Copy, Debug)]
struct EmaState {
    period: usize,
    count: usize,
    seed_sum: f64,
    value: f64,
}

impl EmaState {
    const fn new(period: usize) -> Self {
        Self {
            period,
            count: 0,
            seed_sum: 0.0,
            value: 0.0,
        }
    }

    fn update(&mut self, x: f64) -> (f64, FeatureStatus) {
        self.count = self.count.saturating_add(1);
        if self.count < self.period {
            self.seed_sum += x;
            self.value = self.seed_sum / (self.count as f64);
        } else if self.count == self.period {
            self.seed_sum += x;
            self.value = self.seed_sum / (self.period as f64);
        } else {
            let alpha = 2.0 / ((self.period + 1) as f64);
            self.value = alpha * x + (1.0 - alpha) * self.value;
        }
        let status = if self.count >= 3 * self.period {
            FeatureStatus::Ready
        } else {
            FeatureStatus::Warmup
        };
        (self.value, status)
    }
}

/// Fixed-capacity stateful causal Family 1 indicator engine (zero heap allocations).
#[derive(Clone, Copy, Debug)]
pub struct IndicatorFamilyState {
    bars_seen: usize,
    prev_high: f64,
    prev_low: f64,
    prev_close: f64,
    ema_20: EmaState,
    ema_50: EmaState,
    // Wilder RSI(14)
    rsi_avg_up: f64,
    rsi_avg_dn: f64,
    rsi_seed_up: f64,
    rsi_seed_dn: f64,
    // Wilder ATR(14) & ATR(10) for SuperTrend
    atr14_seed: f64,
    atr14_val: f64,
    atr10_seed: f64,
    atr10_val: f64,
    // SuperTrend(10, 3.0)
    st_upper: f64,
    st_lower: f64,
    st_dir: f64,
    // Anchored VWAP (session reset)
    vwap_pv: f64,
    vwap_vol: f64,
    // Bollinger(20, 2.0) ring
    bb_ring: [f64; MAX_BB_WINDOW],
    bb_head: usize,
    bb_len: usize,
    // ADX(14)
    dm_plus_smooth: f64,
    dm_minus_smooth: f64,
    dx_seed_sum: f64,
    dx_count: usize,
    adx_val: f64,
}

impl Default for IndicatorFamilyState {
    fn default() -> Self {
        Self::new()
    }
}

impl IndicatorFamilyState {
    /// Construct a fresh zeroed causal indicator engine.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bars_seen: 0,
            prev_high: 0.0,
            prev_low: 0.0,
            prev_close: 0.0,
            ema_20: EmaState::new(20),
            ema_50: EmaState::new(50),
            rsi_avg_up: 0.0,
            rsi_avg_dn: 0.0,
            rsi_seed_up: 0.0,
            rsi_seed_dn: 0.0,
            atr14_seed: 0.0,
            atr14_val: 0.0,
            atr10_seed: 0.0,
            atr10_val: 0.0,
            st_upper: 0.0,
            st_lower: 0.0,
            st_dir: 1.0,
            vwap_pv: 0.0,
            vwap_vol: 0.0,
            bb_ring: [0.0; MAX_BB_WINDOW],
            bb_head: 0,
            bb_len: 0,
            dm_plus_smooth: 0.0,
            dm_minus_smooth: 0.0,
            dx_seed_sum: 0.0,
            dx_count: 0,
            adx_val: 0.0,
        }
    }

    /// Reset session-anchored VWAP accumulators at Indian market session open.
    pub const fn reset_session_vwap(&mut self) {
        self.vwap_pv = 0.0;
        self.vwap_vol = 0.0;
    }

    /// Advance all Family 1 indicators strictly causally by one bar `(high, low, close, volume)`.
    pub fn update(&mut self, high: f64, low: f64, close: f64, volume: f64) -> IndicatorOutputs {
        let h = high.max(low).max(close);
        let l = low.min(high).min(close);
        let v = volume.max(0.0);

        let ema_20 = self.ema_20.update(close);
        let ema_50 = self.ema_50.update(close);

        // True Range, RSI deltas, and Directional Movement (requires prev bar)
        let (tr, up_move, dn_move, dm_p, dm_m) = if self.bars_seen == 0 {
            (h - l, 0.0, 0.0, 0.0, 0.0)
        } else {
            let tr_val = (h - l)
                .max((h - self.prev_close).abs())
                .max((l - self.prev_close).abs());
            let delta_c = close - self.prev_close;
            let u = delta_c.max(0.0);
            let d = (-delta_c).max(0.0);
            let dh = h - self.prev_high;
            let dl = self.prev_low - l;
            let plus = if dh > dl && dh > 0.0 { dh } else { 0.0 };
            let minus = if dl > dh && dl > 0.0 { dl } else { 0.0 };
            (tr_val, u, d, plus, minus)
        };

        self.bars_seen = self.bars_seen.saturating_add(1);

        // RSI(14): W_min = 2 * 14 + 1 = 29
        let rsi_n = 14usize;
        if self.bars_seen > 1 {
            let diff_idx = self.bars_seen - 1;
            if diff_idx < rsi_n {
                self.rsi_seed_up += up_move;
                self.rsi_seed_dn += dn_move;
                self.rsi_avg_up = self.rsi_seed_up / (diff_idx as f64);
                self.rsi_avg_dn = self.rsi_seed_dn / (diff_idx as f64);
            } else if diff_idx == rsi_n {
                self.rsi_seed_up += up_move;
                self.rsi_seed_dn += dn_move;
                self.rsi_avg_up = self.rsi_seed_up / (rsi_n as f64);
                self.rsi_avg_dn = self.rsi_seed_dn / (rsi_n as f64);
            } else {
                self.rsi_avg_up =
                    ((rsi_n as f64 - 1.0) * self.rsi_avg_up + up_move) / (rsi_n as f64);
                self.rsi_avg_dn =
                    ((rsi_n as f64 - 1.0) * self.rsi_avg_dn + dn_move) / (rsi_n as f64);
            }
        }
        let rsi_val = if self.rsi_avg_up <= 1e-12 && self.rsi_avg_dn <= 1e-12 {
            50.0
        } else {
            let rs = safe_div(self.rsi_avg_up, self.rsi_avg_dn);
            (100.0 - 100.0 / (1.0 + rs)).clamp(0.0, 100.0)
        };
        let rsi_status = if self.bars_seen > 2 * rsi_n {
            FeatureStatus::Ready
        } else {
            FeatureStatus::Warmup
        };

        // ATR(14): W_min = 28
        if self.bars_seen <= 14 {
            self.atr14_seed += tr;
            self.atr14_val = self.atr14_seed / (self.bars_seen as f64);
            self.dm_plus_smooth += dm_p;
            self.dm_minus_smooth += dm_m;
            if self.bars_seen == 14 {
                self.dm_plus_smooth /= 14.0;
                self.dm_minus_smooth /= 14.0;
            }
        } else {
            self.atr14_val = (13.0 * self.atr14_val + tr) / 14.0;
            self.dm_plus_smooth = (13.0 * self.dm_plus_smooth + dm_p) / 14.0;
            self.dm_minus_smooth = (13.0 * self.dm_minus_smooth + dm_m) / 14.0;
        }
        let atr14_status = if self.bars_seen >= 28 {
            FeatureStatus::Ready
        } else {
            FeatureStatus::Warmup
        };

        // ATR(10) + SuperTrend(10, 3.0): W_min = 21
        if self.bars_seen <= 10 {
            self.atr10_seed += tr;
            self.atr10_val = self.atr10_seed / (self.bars_seen as f64);
        } else {
            self.atr10_val = (9.0 * self.atr10_val + tr) / 10.0;
        }
        let hl2 = 0.5 * (h + l);
        let ub_raw = hl2 + 3.0 * self.atr10_val;
        let lb_raw = hl2 - 3.0 * self.atr10_val;
        if self.bars_seen == 1 {
            self.st_upper = ub_raw;
            self.st_lower = lb_raw;
            self.st_dir = 1.0;
        } else {
            let prev_ub = self.st_upper;
            let prev_lb = self.st_lower;
            self.st_upper = if ub_raw < prev_ub || self.prev_close > prev_ub {
                ub_raw
            } else {
                prev_ub
            };
            self.st_lower = if lb_raw > prev_lb || self.prev_close < prev_lb {
                lb_raw
            } else {
                prev_lb
            };
            if close > prev_ub {
                self.st_dir = 1.0;
            } else if close < prev_lb {
                self.st_dir = -1.0;
            }
        }
        let st_band = if self.st_dir > 0.0 {
            self.st_lower
        } else {
            self.st_upper
        };
        let st_status = if self.bars_seen >= 21 {
            FeatureStatus::Ready
        } else {
            FeatureStatus::Warmup
        };

        // Anchored VWAP: W_min = 1
        let typical = (h + l + close) / 3.0;
        self.vwap_pv += typical * v;
        self.vwap_vol += v;
        let avwap = if self.vwap_vol > 0.0 {
            self.vwap_pv / self.vwap_vol
        } else {
            typical
        };

        // Bollinger(20, 2.0): W_min = 20
        let bb_n = 20usize;
        self.bb_ring[self.bb_head] = close;
        self.bb_head = (self.bb_head + 1) % bb_n;
        if self.bb_len < bb_n {
            self.bb_len += 1;
        }
        let sum: f64 = self.bb_ring.iter().take(self.bb_len).sum();
        let mean = sum / (self.bb_len as f64);
        let mut var_sum = 0.0;
        for &val in self.bb_ring.iter().take(self.bb_len) {
            let diff = val - mean;
            var_sum += diff * diff;
        }
        let std = libm::sqrt((var_sum / (self.bb_len as f64)).max(0.0));
        let band_span = 4.0 * std;
        let bb_pct_b = if band_span <= 1e-12 {
            0.5
        } else {
            (close - (mean - 2.0 * std)) / band_span
        };
        let bb_width_bps = safe_div(band_span, mean) * 10_000.0;
        let bb_status = if self.bb_len >= bb_n {
            FeatureStatus::Ready
        } else {
            FeatureStatus::Warmup
        };

        // Keltner(20, 14, 2.0): W_min = max(3*20, 2*14) = 60
        let keltner_upper = ema_20.0 + 2.0 * self.atr14_val;
        let keltner_lower = ema_20.0 - 2.0 * self.atr14_val;
        let keltner_status =
            if ema_20.1 == FeatureStatus::Ready && atr14_status == FeatureStatus::Ready {
                FeatureStatus::Ready
            } else {
                FeatureStatus::Warmup
            };

        // ADX(14): W_min = 3 * 14 = 42
        if self.bars_seen >= 14 {
            let di_p = 100.0 * safe_div(self.dm_plus_smooth, self.atr14_val);
            let di_m = 100.0 * safe_div(self.dm_minus_smooth, self.atr14_val);
            let dx = if (di_p + di_m) <= 1e-12 {
                0.0
            } else {
                100.0 * (di_p - di_m).abs() / (di_p + di_m)
            };
            self.dx_count = self.dx_count.saturating_add(1);
            if self.dx_count <= 14 {
                self.dx_seed_sum += dx;
                self.adx_val = self.dx_seed_sum / (self.dx_count as f64);
            } else {
                self.adx_val = (13.0 * self.adx_val + dx) / 14.0;
            }
        }
        let adx_status = if self.bars_seen >= 42 {
            FeatureStatus::Ready
        } else {
            FeatureStatus::Warmup
        };

        self.prev_high = h;
        self.prev_low = l;
        self.prev_close = close;

        IndicatorOutputs {
            ema_20,
            ema_50,
            rsi_14: (rsi_val, rsi_status),
            atr_14: (self.atr14_val, atr14_status),
            supertrend_band: (st_band, st_status),
            supertrend_dir: (self.st_dir, st_status),
            anchored_vwap: (avwap, FeatureStatus::Ready),
            bb_pct_b: (bb_pct_b, bb_status),
            bb_width_bps: (bb_width_bps, bb_status),
            keltner_upper: (keltner_upper, keltner_status),
            keltner_lower: (keltner_lower, keltner_status),
            adx_14: (self.adx_val.clamp(0.0, 100.0), adx_status),
        }
    }
}
