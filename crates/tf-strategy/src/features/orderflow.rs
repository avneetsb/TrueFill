//! Family 4: Zero-allocation L5 Order Flow & Microstructure (`OBI_L1..L5`, `MicroPrice`,
//! `DepthDelta`, `CVD`, `SpreadZScore`, `AggressiveSweep`) operating directly on `TickL5`
//! (`SUB-C04 §1.5`, slots `[40..47]` of `state_vec`).

use tf_core::TickL5;

use crate::features::{FeatureStatus, safe_div};

/// Exponential depth decay weights `w_i = exp(-0.5 * (i - 1))` for L1..L5.
const DEPTH_WEIGHTS: [f64; 5] = [
    1.0,
    0.606_530_659_712_633_4,
    0.367_879_441_171_442_33,
    0.223_130_160_148_429_82,
    0.135_335_283_236_612_7,
];
const DEPTH_DELTA_WIN: usize = 20;
const SPREAD_WIN: usize = 60;
const LTQ_WIN: usize = 60;
const SWEEP_BURST_NS: i64 = 250_000_000;

/// Output bundle of Family 4 L5 order-flow features matching `state_vec[40..47]`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OrderFlowOutputs {
    /// Slot 40: Unweighted L1 order-book imbalance in `[-1, +1]`.
    pub obi_l1: f64,
    /// Slot 41: Exponentially decayed L1..L5 order-book imbalance in `[-1, +1]`.
    pub obi_l5: f64,
    /// Slot 42: Micro-price skew vs mid-price in basis points.
    pub micro_skew_bps: f64,
    /// Slot 43: Top-of-book bid-ask spread in basis points.
    pub spread_bps: f64,
    /// Slot 44: Rolling 60-tick spread z-score (`Warmup` until 60 ticks).
    pub z_spread: (f64, FeatureStatus),
    /// Slot 45: Rolling 20-tick signed L5 depth delta (`Warmup` until 20 ticks).
    pub depth_delta: (f64, FeatureStatus),
    /// Slot 46: Normalized session Cumulative Volume Delta (`CVD`).
    pub cvd_norm: f64,
    /// Slot 47: Aggressive sweep detector (`+1.0` buy, `-1.0` sell, `0.0` none).
    pub sweep_flag: (f64, FeatureStatus),
}

/// Zero-allocation causal L5 order-flow engine.
#[derive(Clone, Copy, Debug)]
pub struct OrderFlowFamilyState {
    ticks_seen: usize,
    prev_ltp: i64,
    prev_bid1_px: i64,
    prev_ask1_px: i64,
    prev_bid_sum: i64,
    prev_ask_sum: i64,
    depth_ring: [f64; DEPTH_DELTA_WIN],
    depth_head: usize,
    depth_len: usize,
    spread_ring: [f64; SPREAD_WIN],
    spread_head: usize,
    spread_len: usize,
    ltq_ring: [f64; LTQ_WIN],
    ltq_head: usize,
    ltq_len: usize,
    cvd: f64,
    session_vol: f64,
    last_burst_ts_ns: i64,
    burst_sign: i8,
    burst_qty: f64,
    burst_levels: u8,
}

impl Default for OrderFlowFamilyState {
    fn default() -> Self {
        Self::new()
    }
}

impl OrderFlowFamilyState {
    /// Construct a fresh zero-allocation L5 order-flow state.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            ticks_seen: 0,
            prev_ltp: 0,
            prev_bid1_px: 0,
            prev_ask1_px: 0,
            prev_bid_sum: 0,
            prev_ask_sum: 0,
            depth_ring: [0.0; DEPTH_DELTA_WIN],
            depth_head: 0,
            depth_len: 0,
            spread_ring: [0.0; SPREAD_WIN],
            spread_head: 0,
            spread_len: 0,
            ltq_ring: [0.0; LTQ_WIN],
            ltq_head: 0,
            ltq_len: 0,
            cvd: 0.0,
            session_vol: 0.0,
            last_burst_ts_ns: 0,
            burst_sign: 0,
            burst_qty: 0.0,
            burst_levels: 0,
        }
    }

    /// Reset session CVD accumulator at daily session open.
    pub const fn reset_session(&mut self) {
        self.cvd = 0.0;
        self.session_vol = 0.0;
    }

    /// Advance L5 order-flow features strictly causally from one [`TickL5`].
    pub fn update(&mut self, tick: &TickL5) -> OrderFlowOutputs {
        let b1_px = tick.bids[0].price;
        let a1_px = tick.asks[0].price;
        let b1_q = f64::from(tick.bids[0].qty);
        let a1_q = f64::from(tick.asks[0].qty);

        let obi_l1 = if (b1_q + a1_q) <= 0.0 {
            0.0
        } else {
            ((b1_q - a1_q) / (b1_q + a1_q)).clamp(-1.0, 1.0)
        };

        let mut w_bid = 0.0;
        let mut w_ask = 0.0;
        let mut bid_sum = 0_i64;
        let mut ask_sum = 0_i64;
        for i in 0..5 {
            let bq = f64::from(tick.bids[i].qty);
            let aq = f64::from(tick.asks[i].qty);
            w_bid += DEPTH_WEIGHTS[i] * bq;
            w_ask += DEPTH_WEIGHTS[i] * aq;
            bid_sum += i64::from(tick.bids[i].qty);
            ask_sum += i64::from(tick.asks[i].qty);
        }
        let obi_l5 = if (w_bid + w_ask) <= 0.0 {
            0.0
        } else {
            ((w_bid - w_ask) / (w_bid + w_ask)).clamp(-1.0, 1.0)
        };

        let mid = if b1_px > 0 && a1_px > 0 {
            0.5 * ((b1_px + a1_px) as f64)
        } else {
            (tick.ltp.max(1)) as f64
        };
        let micro_px = if (b1_q + a1_q) > 0.0 && b1_px > 0 && a1_px > 0 {
            ((b1_px as f64) * a1_q + (a1_px as f64) * b1_q) / (b1_q + a1_q)
        } else {
            mid
        };
        let micro_skew_bps = safe_div(micro_px - mid, mid) * 10_000.0;
        let spread_bps = if b1_px > 0 && a1_px >= b1_px {
            safe_div((a1_px - b1_px) as f64, mid) * 10_000.0
        } else {
            0.0
        };

        // Rolling DepthDelta (W_d = 20 ticks)
        let dd_step = if self.ticks_seen == 0 {
            0.0
        } else {
            ((bid_sum - self.prev_bid_sum) - (ask_sum - self.prev_ask_sum)) as f64
        };
        self.depth_ring[self.depth_head] = dd_step;
        self.depth_head = (self.depth_head + 1) % DEPTH_DELTA_WIN;
        if self.depth_len < DEPTH_DELTA_WIN {
            self.depth_len += 1;
        }
        let depth_delta: f64 = self.depth_ring.iter().take(self.depth_len).sum();
        let depth_status = if self.depth_len >= DEPTH_DELTA_WIN {
            FeatureStatus::Ready
        } else {
            FeatureStatus::Warmup
        };

        // Quote-rule CVD
        let trade_sign: i8 =
            if self.ticks_seen > 0 && self.prev_ask1_px > 0 && tick.ltp >= self.prev_ask1_px {
                1
            } else if self.ticks_seen > 0 && self.prev_bid1_px > 0 && tick.ltp <= self.prev_bid1_px
            {
                -1
            } else if tick.ltp > self.prev_ltp {
                1
            } else if tick.ltp < self.prev_ltp {
                -1
            } else {
                0
            };
        let ltq = f64::from(tick.ltq);
        self.cvd += f64::from(trade_sign) * ltq;
        self.session_vol += ltq;
        let cvd_norm = if self.session_vol > 0.0 {
            (self.cvd / self.session_vol).clamp(-1.0, 1.0)
        } else {
            0.0
        };

        // SpreadZScore (W_s = 60 ticks)
        self.spread_ring[self.spread_head] = spread_bps;
        self.spread_head = (self.spread_head + 1) % SPREAD_WIN;
        if self.spread_len < SPREAD_WIN {
            self.spread_len += 1;
        }
        let sp_sum: f64 = self.spread_ring.iter().take(self.spread_len).sum();
        let sp_mean = sp_sum / (self.spread_len as f64);
        let mut sp_var = 0.0;
        for &sp in self.spread_ring.iter().take(self.spread_len) {
            let d = sp - sp_mean;
            sp_var += d * d;
        }
        let sp_std = libm::sqrt((sp_var / (self.spread_len as f64)).max(0.0));
        let z_spread = if sp_std <= 1e-6 {
            0.0
        } else {
            (spread_bps - sp_mean) / sp_std
        };
        let spread_status = if self.spread_len >= SPREAD_WIN {
            FeatureStatus::Ready
        } else {
            FeatureStatus::Warmup
        };

        // AggressiveSweep (<= 250 ms burst clearing >= 2 L5 levels, burst_qty >= 3.0 * SMA(ltq, 60))
        self.ltq_ring[self.ltq_head] = ltq;
        self.ltq_head = (self.ltq_head + 1) % LTQ_WIN;
        if self.ltq_len < LTQ_WIN {
            self.ltq_len += 1;
        }
        let ltq_sum: f64 = self.ltq_ring.iter().take(self.ltq_len).sum();
        let ltq_sma = ltq_sum / (self.ltq_len as f64);

        let ts_ns = if tick.exchange_ts_ns > 0 {
            tick.exchange_ts_ns
        } else {
            tick.recv_ts_ns
        };
        let mut sweep_flag = 0.0;
        if trade_sign != 0 {
            if ts_ns.saturating_sub(self.last_burst_ts_ns) <= SWEEP_BURST_NS
                && self.burst_sign == trade_sign
            {
                self.burst_qty += ltq;
                if (trade_sign > 0 && a1_px > self.prev_ask1_px && self.prev_ask1_px > 0)
                    || (trade_sign < 0 && b1_px < self.prev_bid1_px && self.prev_bid1_px > 0)
                {
                    self.burst_levels = self.burst_levels.saturating_add(1);
                }
            } else {
                self.last_burst_ts_ns = ts_ns;
                self.burst_sign = trade_sign;
                self.burst_qty = ltq;
                self.burst_levels = 1;
            }
            if self.ltq_len >= LTQ_WIN
                && self.burst_levels >= 2
                && ltq_sma > 0.0
                && self.burst_qty >= 3.0 * ltq_sma
            {
                sweep_flag = f64::from(trade_sign);
            }
        }
        let sweep_status = if self.ltq_len >= LTQ_WIN {
            FeatureStatus::Ready
        } else {
            FeatureStatus::Warmup
        };

        self.ticks_seen = self.ticks_seen.saturating_add(1);
        self.prev_ltp = tick.ltp;
        self.prev_bid1_px = b1_px;
        self.prev_ask1_px = a1_px;
        self.prev_bid_sum = bid_sum;
        self.prev_ask_sum = ask_sum;

        OrderFlowOutputs {
            obi_l1,
            obi_l5,
            micro_skew_bps,
            spread_bps,
            z_spread: (z_spread, spread_status),
            depth_delta: (depth_delta, depth_status),
            cvd_norm,
            sweep_flag: (sweep_flag, sweep_status),
        }
    }
}
