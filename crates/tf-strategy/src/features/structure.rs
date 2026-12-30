//! Family 3: Market structure (`BOS`/`CHoCH`, `FVG`, `LiquiditySweep`) and Indian session
//! reference levels (`ORB 09:15..09:30 IST`, `IB 09:15..10:15 IST`, split/bonus-adjusted
//! `PDH`/`PDL`/`PDC`, and `CPR` width bps) (`SUB-C04 §1.4`).

use crate::features::{FeatureStatus, safe_div};

/// Seconds since midnight IST for `09:15:00 IST`.
pub const IST_OPEN_SEC: u32 = 9 * 3600 + 15 * 60;
/// Seconds since midnight IST for `09:30:00 IST` (15m ORB completion).
pub const IST_ORB_END_SEC: u32 = 9 * 3600 + 30 * 60;
/// Seconds since midnight IST for `10:15:00 IST` (60m IB completion).
pub const IST_IB_END_SEC: u32 = 10 * 3600 + 15 * 60;

/// Session-level prior-day reference prices (corporate-action adjusted via C10).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PriorDayContext {
    /// Prior trading day High (divided by overnight corporate-action adjustment factor).
    pub pdh: f64,
    /// Prior trading day Low (adjusted).
    pub pdl: f64,
    /// Prior trading day Close (adjusted).
    pub pdc: f64,
    /// Overnight split/bonus adjustment factor (`1.0` normal, `2.0` on 1:1 bonus).
    pub corp_action_factor: f64,
    /// Total scheduled session minutes (`<= 60` disables ORB/IB on Muhurat sessions, `EC-C04-14`).
    pub session_duration_mins: u16,
    /// Instrument C10 tick size in INR (`0.05` or `0.01`).
    pub tick_size_inr: f64,
}

/// Output bundle of Family 3 causal market structure & Indian session features.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StructureOutputs {
    /// `+1.0` bullish BOS, `-1.0` bearish BOS, else `0.0`.
    pub bos_signal: f64,
    /// `+1.0` bullish CHoCH, `-1.0` bearish CHoCH, else `0.0`.
    pub choch_signal: f64,
    /// `+1.0` bullish Fair Value Gap, `-1.0` bearish FVG, else `0.0`.
    pub fvg_signal: f64,
    /// `+1.0` bullish liquidity sweep, `-1.0` bearish sweep, else `0.0`.
    pub liquidity_sweep: f64,
    /// Indian 15m ORB high (`Warmup` until `09:30:00 IST` or on `<= 60m` Muhurat sessions).
    pub orb_high: (f64, FeatureStatus),
    /// Indian 15m ORB low (`Warmup` until `09:30:00 IST` or on `<= 60m` Muhurat sessions).
    pub orb_low: (f64, FeatureStatus),
    /// Indian 60m IB high (`Warmup` until `10:15:00 IST` or on `<= 60m` special sessions).
    pub ib_high: (f64, FeatureStatus),
    /// Indian 60m IB low (`Warmup` until `10:15:00 IST` or on `<= 60m` special sessions).
    pub ib_low: (f64, FeatureStatus),
    /// Central Pivot Range (CPR) pivot price.
    pub cpr_pivot: (f64, FeatureStatus),
    /// CPR width in basis points (`< 25` narrow trend-day signal).
    pub cpr_width_bps: (f64, FeatureStatus),
}

/// Zero-allocation causal market structure & Indian session state tracker.
#[derive(Clone, Copy, Debug, Default)]
pub struct StructureFamilyState {
    bars_seen: usize,
    high_t1: f64,
    high_t2: f64,
    low_t1: f64,
    low_t2: f64,
    trend_dir: i8,
    orb_high: f64,
    orb_low: f64,
    orb_active: bool,
    ib_high: f64,
    ib_low: f64,
    ib_active: bool,
}

impl StructureFamilyState {
    /// Construct a fresh causal market structure tracker.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bars_seen: 0,
            high_t1: 0.0,
            high_t2: 0.0,
            low_t1: 0.0,
            low_t2: 0.0,
            trend_dir: 0,
            orb_high: 0.0,
            orb_low: 0.0,
            orb_active: false,
            ib_high: 0.0,
            ib_low: 0.0,
            ib_active: false,
        }
    }

    /// Reset intraday ORB/IB accumulators at the start of a new Indian trading session.
    pub const fn reset_session(&mut self) {
        self.orb_high = 0.0;
        self.orb_low = 0.0;
        self.orb_active = false;
        self.ib_high = 0.0;
        self.ib_low = 0.0;
        self.ib_active = false;
    }

    /// Advance market structure & Indian session reference levels causally at bar `t`.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        high: f64,
        low: f64,
        close: f64,
        atr: f64,
        last_confirmed_sh: Option<f64>,
        last_confirmed_sl: Option<f64>,
        ist_sec_of_day: u32,
        prior: &PriorDayContext,
    ) -> StructureOutputs {
        self.bars_seen = self.bars_seen.saturating_add(1);

        // BOS / CHoCH strictly on confirmed pivots
        let mut bos_signal = 0.0;
        let mut choch_signal = 0.0;
        if let (Some(sh), Some(sl)) = (last_confirmed_sh, last_confirmed_sl) {
            if close > sh {
                if self.trend_dir < 0 {
                    choch_signal = 1.0;
                } else {
                    bos_signal = 1.0;
                }
                self.trend_dir = 1;
            } else if close < sl {
                if self.trend_dir > 0 {
                    choch_signal = -1.0;
                } else {
                    bos_signal = -1.0;
                }
                self.trend_dir = -1;
            }
        }

        // Fair Value Gap (FVG) evaluated strictly at bar t using H_{t-2} and L_{t-2}
        let fvg_signal = if self.bars_seen >= 3 {
            let min_gap = 0.25 * atr.max(0.0);
            if (low - self.high_t2) >= min_gap && (low - self.high_t2) > 0.0 {
                1.0
            } else if (self.low_t2 - high) >= min_gap && (self.low_t2 - high) > 0.0 {
                -1.0
            } else {
                0.0
            }
        } else {
            0.0
        };

        // Liquidity sweep using exact C10 tick size
        let tick_sz = if prior.tick_size_inr > 0.0 {
            prior.tick_size_inr
        } else {
            0.05
        };
        let liquidity_sweep = if let Some(sl) = last_confirmed_sl
            && low < sl - tick_sz
            && close > sl
        {
            1.0
        } else if let Some(sh) = last_confirmed_sh
            && high > sh + tick_sz
            && close < sh
        {
            -1.0
        } else {
            0.0
        };

        // Indian ORB (09:15..09:30 IST) and IB (09:15..10:15 IST); masked on <= 60m Muhurat sessions
        let special_short_session =
            prior.session_duration_mins > 0 && prior.session_duration_mins <= 60;
        if !special_short_session {
            if (IST_OPEN_SEC..IST_ORB_END_SEC).contains(&ist_sec_of_day) {
                if !self.orb_active {
                    self.orb_high = high;
                    self.orb_low = low;
                    self.orb_active = true;
                } else {
                    self.orb_high = self.orb_high.max(high);
                    self.orb_low = self.orb_low.min(low);
                }
            }
            if (IST_OPEN_SEC..IST_IB_END_SEC).contains(&ist_sec_of_day) {
                if !self.ib_active {
                    self.ib_high = high;
                    self.ib_low = low;
                    self.ib_active = true;
                } else {
                    self.ib_high = self.ib_high.max(high);
                    self.ib_low = self.ib_low.min(low);
                }
            }
        }

        let orb_status =
            if !special_short_session && self.orb_active && ist_sec_of_day >= IST_ORB_END_SEC {
                FeatureStatus::Ready
            } else {
                FeatureStatus::Warmup
            };
        let ib_status =
            if !special_short_session && self.ib_active && ist_sec_of_day >= IST_IB_END_SEC {
                FeatureStatus::Ready
            } else {
                FeatureStatus::Warmup
            };

        // Corporate-action adjusted PDH/PDL/PDC & CPR
        let factor = if prior.corp_action_factor > 0.0 {
            prior.corp_action_factor
        } else {
            1.0
        };
        let (cpr_pivot, cpr_width_bps, cpr_status) =
            if prior.pdh > 0.0 && prior.pdl > 0.0 && prior.pdc > 0.0 {
                let pdh = prior.pdh / factor;
                let pdl = prior.pdl / factor;
                let pdc = prior.pdc / factor;
                let pivot = (pdh + pdl + pdc) / 3.0;
                let bc = 0.5 * (pdh + pdl);
                let tc = 2.0 * pivot - bc;
                let width_bps = safe_div((tc - bc).abs(), pivot) * 10_000.0;
                (pivot, width_bps, FeatureStatus::Ready)
            } else {
                (0.0, 0.0, FeatureStatus::Warmup)
            };

        self.high_t2 = self.high_t1;
        self.high_t1 = high;
        self.low_t2 = self.low_t1;
        self.low_t1 = low;

        StructureOutputs {
            bos_signal,
            choch_signal,
            fvg_signal,
            liquidity_sweep,
            orb_high: (self.orb_high, orb_status),
            orb_low: (self.orb_low, orb_status),
            ib_high: (self.ib_high, ib_status),
            ib_low: (self.ib_low, ib_status),
            cpr_pivot: (cpr_pivot, cpr_status),
            cpr_width_bps: (cpr_width_bps, cpr_status),
        }
    }
}
