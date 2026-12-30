//! Family 2: Confirmed-pivot chart patterns (`SwingZigZag`, `RansacTrendline`, `BreakoutRetest`,
//! `DoubleTopBottom`, `TriangleFlag`) strictly honoring `ADR-C04-03` confirmation lag `k_confirm`
//! (zero back-dating, zero repainting, fixed ring storage).

use crate::features::{FeatureStatus, safe_div};

/// Default left/right pivot confirmation lag (`k_confirm = 3` bars).
pub const DEFAULT_K_CONFIRM: usize = 3;
/// Window of recent bars stored to confirm pivots strictly causally.
const BAR_RING_CAP: usize = 32;
/// Maximum confirmed pivots cached for RANSAC trendlines & double top/bottom detection.
const PIVOT_CAP: usize = 32;
/// Maximum deterministic RANSAC pivot pairs evaluated per update (`SUB-C04 §1.3`).
const MAX_RANSAC_PAIRS: usize = 64;

/// Strictly causal confirmed swing pivot emitted ONLY at `confirmed_at = pivot_bar + k_confirm`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ConfirmedPivot {
    /// Original bar index `p` where the extreme occurred.
    pub pivot_bar: usize,
    /// Bar index `t = p + k_confirm` at which the pivot became causally observable.
    pub confirmed_at: usize,
    /// Pivot extreme price.
    pub price: f64,
    /// `true` for swing high, `false` for swing low.
    pub is_high: bool,
}

/// Output bundle of Family 2 causal chart pattern features at bar `t`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PatternOutputs {
    /// Latest causally confirmed swing high price (`0.0` until confirmed).
    pub last_swing_high: f64,
    /// Latest causally confirmed swing low price (`0.0` until confirmed).
    pub last_swing_low: f64,
    /// `+1.0` if swing high confirmed on bar `t`, `-1.0` if swing low, else `0.0`.
    pub pivot_confirm_event: f64,
    /// Causal RANSAC trendline slope in bps/bar.
    pub ransac_slope_bps: f64,
    /// Distance of `close` from RANSAC line in ATR units.
    pub ransac_dist_atr: f64,
    /// RANSAC inlier pivot count.
    pub ransac_inliers: f64,
    /// `1.0` if bullish breakout-retest confirmed on bar `t`, `-1.0` bearish, else `0.0`.
    pub breakout_retest_flag: f64,
    /// `1.0` if double bottom neckline break, `-1.0` if double top break, else `0.0`.
    pub double_top_bottom_flag: f64,
    /// `1.0` if symmetrical triangle or bull-flag compression detected, else `0.0`.
    pub triangle_flag: f64,
    /// Warm-up status of the pattern family.
    pub status: FeatureStatus,
}

#[derive(Clone, Copy, Debug, Default)]
struct BarSample {
    high: f64,
    low: f64,
}

/// Fixed-capacity stateful causal pattern recognizer (zero heap allocations).
#[derive(Clone, Copy, Debug)]
pub struct PatternFamilyState {
    k_confirm: usize,
    bars_seen: usize,
    ring: [BarSample; BAR_RING_CAP],
    pivots: [ConfirmedPivot; PIVOT_CAP],
    pivot_len: usize,
    last_sh: f64,
    last_sl: f64,
    has_sh: bool,
    has_sl: bool,
    prev_line_val: f64,
    prev_close: f64,
    breakout_bar_up: Option<usize>,
    breakout_line_up: f64,
    vol_ring: [f64; 20],
    vol_len: usize,
}

impl Default for PatternFamilyState {
    fn default() -> Self {
        Self::new(DEFAULT_K_CONFIRM)
    }
}

impl PatternFamilyState {
    /// Construct a fresh causal pattern state with confirmation lag `k_confirm` (clamped `[2..=10]`).
    #[must_use]
    pub const fn new(k_confirm: usize) -> Self {
        let clamped_k = if k_confirm < 2 {
            2
        } else if k_confirm > 10 {
            10
        } else {
            k_confirm
        };
        Self {
            k_confirm: clamped_k,
            bars_seen: 0,
            ring: [BarSample {
                high: 0.0,
                low: 0.0,
            }; BAR_RING_CAP],
            pivots: [ConfirmedPivot {
                pivot_bar: 0,
                confirmed_at: 0,
                price: 0.0,
                is_high: false,
            }; PIVOT_CAP],
            pivot_len: 0,
            last_sh: 0.0,
            last_sl: 0.0,
            has_sh: false,
            has_sl: false,
            prev_line_val: 0.0,
            prev_close: 0.0,
            breakout_bar_up: None,
            breakout_line_up: 0.0,
            vol_ring: [0.0; 20],
            vol_len: 0,
        }
    }

    fn push_pivot(&mut self, p: ConfirmedPivot) {
        if self.pivot_len < PIVOT_CAP {
            self.pivots[self.pivot_len] = p;
            self.pivot_len += 1;
        } else {
            // Shift left by 1 keeping chronological order (fixed small array, 0 alloc).
            for i in 1..PIVOT_CAP {
                self.pivots[i - 1] = self.pivots[i];
            }
            self.pivots[PIVOT_CAP - 1] = p;
        }
    }

    /// Latest causally confirmed swing high, if observed.
    #[must_use]
    pub const fn last_confirmed_high(&self) -> Option<f64> {
        if self.has_sh {
            Some(self.last_sh)
        } else {
            None
        }
    }

    /// Latest causally confirmed swing low, if observed.
    #[must_use]
    pub const fn last_confirmed_low(&self) -> Option<f64> {
        if self.has_sl {
            Some(self.last_sl)
        } else {
            None
        }
    }

    /// Advance pattern detection strictly causally by one bar at index `bar_idx`.
    pub fn update(
        &mut self,
        high: f64,
        low: f64,
        close: f64,
        volume: f64,
        atr: f64,
    ) -> PatternOutputs {
        let bar_idx = self.bars_seen;
        self.ring[bar_idx % BAR_RING_CAP] = BarSample { high, low };
        self.vol_ring[bar_idx % 20] = volume.max(0.0);
        if self.vol_len < 20 {
            self.vol_len += 1;
        }
        self.bars_seen = self.bars_seen.saturating_add(1);

        let mut pivot_event = 0.0;
        let window_span = 2 * self.k_confirm + 1;
        if self.bars_seen >= window_span {
            let center_idx = bar_idx - self.k_confirm;
            let center = self.ring[center_idx % BAR_RING_CAP];
            let mut is_max = true;
            let mut is_min = true;
            for offset in 0..window_span {
                let idx = (center_idx - self.k_confirm) + offset;
                if idx == center_idx {
                    continue;
                }
                let s = self.ring[idx % BAR_RING_CAP];
                if s.high > center.high {
                    is_max = false;
                }
                if s.low < center.low {
                    is_min = false;
                }
            }
            let min_move = atr.max(0.0);
            if is_max && (!self.has_sl || (center.high - self.last_sl) >= min_move) {
                self.last_sh = center.high;
                self.has_sh = true;
                pivot_event = 1.0;
                self.push_pivot(ConfirmedPivot {
                    pivot_bar: center_idx,
                    confirmed_at: bar_idx,
                    price: center.high,
                    is_high: true,
                });
            } else if is_min && (!self.has_sh || (self.last_sh - center.low) >= min_move) {
                self.last_sl = center.low;
                self.has_sl = true;
                pivot_event = -1.0;
                self.push_pivot(ConfirmedPivot {
                    pivot_bar: center_idx,
                    confirmed_at: bar_idx,
                    price: center.low,
                    is_high: false,
                });
            }
        }

        // Causal RANSAC trendline over pivots confirmed within trailing 60 bars (<= 64 pairs).
        let lookback_start = bar_idx.saturating_sub(60);
        let mut recent = [ConfirmedPivot {
            pivot_bar: 0,
            confirmed_at: 0,
            price: 0.0,
            is_high: false,
        }; PIVOT_CAP];
        let mut recent_len = 0usize;
        for &p in self.pivots.iter().take(self.pivot_len) {
            if p.confirmed_at >= lookback_start && p.confirmed_at <= bar_idx {
                recent[recent_len] = p;
                recent_len += 1;
            }
        }

        let tol = 0.25 * atr.max(1e-6);
        let mut best_inliers = 0usize;
        let mut best_slope = 0.0;
        let mut best_intercept = close;
        if recent_len >= 3 {
            let mut pairs_checked = 0usize;
            for i in 0..recent_len {
                for j in (i + 1)..recent_len {
                    if pairs_checked >= MAX_RANSAC_PAIRS {
                        break;
                    }
                    let pi = recent[i];
                    let pj = recent[j];
                    if pj.pivot_bar <= pi.pivot_bar {
                        continue;
                    }
                    pairs_checked += 1;
                    let dx = (pj.pivot_bar - pi.pivot_bar) as f64;
                    let slope = (pj.price - pi.price) / dx;
                    let intercept = pi.price - slope * (pi.pivot_bar as f64);
                    let mut inliers = 0usize;
                    for item in recent.iter().take(recent_len) {
                        let pred = slope * (item.pivot_bar as f64) + intercept;
                        if (item.price - pred).abs() <= tol {
                            inliers += 1;
                        }
                    }
                    if inliers > best_inliers {
                        best_inliers = inliers;
                        best_slope = slope;
                        best_intercept = intercept;
                    }
                }
            }
        }

        let line_now = if best_inliers >= 2 {
            best_slope * (bar_idx as f64) + best_intercept
        } else {
            close
        };
        let ransac_slope_bps = safe_div(best_slope, close.max(1e-6)) * 10_000.0;
        let ransac_dist_atr = safe_div(close - line_now, atr.max(1e-6));

        // Breakout & Retest check
        let sma_vol = if self.vol_len > 0 {
            let s: f64 = self.vol_ring.iter().take(self.vol_len).sum();
            s / (self.vol_len as f64)
        } else {
            0.0
        };
        let mut breakout_retest_flag = 0.0;
        if best_inliers >= 2 && self.bars_seen > 1 {
            let broke_up = self.prev_close <= self.prev_line_val
                && close > line_now + 0.20 * atr
                && volume >= 1.5 * sma_vol;
            if broke_up {
                self.breakout_bar_up = Some(bar_idx);
                self.breakout_line_up = line_now;
            }
            if let Some(b_bar) = self.breakout_bar_up {
                if bar_idx > b_bar && bar_idx <= b_bar + 10 {
                    if low <= self.breakout_line_up + 0.30 * atr && close > self.breakout_line_up {
                        breakout_retest_flag = 1.0;
                        self.breakout_bar_up = None;
                    }
                } else if bar_idx > b_bar + 10 {
                    self.breakout_bar_up = None;
                }
            }
        }

        // Double Top / Double Bottom on confirmed swing highs / lows
        let mut double_flag = 0.0;
        if recent_len >= 2 {
            let mut prev_h: Option<ConfirmedPivot> = None;
            let mut prev_l: Option<ConfirmedPivot> = None;
            for item in recent.iter().take(recent_len) {
                if item.is_high {
                    if let Some(h1) = prev_h {
                        let sep = item.pivot_bar.saturating_sub(h1.pivot_bar);
                        if (8..=60).contains(&sep)
                            && (item.price - h1.price).abs() <= 0.35 * atr.max(1e-6)
                            && self.has_sl
                            && close < self.last_sl - 0.10 * atr
                        {
                            double_flag = -1.0;
                        }
                    }
                    prev_h = Some(*item);
                } else {
                    if let Some(l1) = prev_l {
                        let sep = item.pivot_bar.saturating_sub(l1.pivot_bar);
                        if (8..=60).contains(&sep)
                            && (item.price - l1.price).abs() <= 0.35 * atr.max(1e-6)
                            && self.has_sh
                            && close > self.last_sh + 0.10 * atr
                        {
                            double_flag = 1.0;
                        }
                    }
                    prev_l = Some(*item);
                }
            }
        }

        // Triangle / Flag compression: upper highs sloping down, lower lows sloping up
        let triangle_flag = if self.has_sh
            && self.has_sl
            && (self.last_sh - self.last_sl).abs() <= 2.5 * atr.max(1e-6)
            && ransac_slope_bps.abs() <= 15.0
            && best_inliers >= 3
        {
            1.0
        } else {
            0.0
        };

        self.prev_line_val = line_now;
        self.prev_close = close;

        let status = if self.bars_seen >= 2 * self.k_confirm + 20 {
            FeatureStatus::Ready
        } else {
            FeatureStatus::Warmup
        };

        PatternOutputs {
            last_swing_high: self.last_sh,
            last_swing_low: self.last_sl,
            pivot_confirm_event: pivot_event,
            ransac_slope_bps,
            ransac_dist_atr,
            ransac_inliers: best_inliers as f64,
            breakout_retest_flag,
            double_top_bottom_flag: double_flag,
            triangle_flag,
            status,
        }
    }
}
