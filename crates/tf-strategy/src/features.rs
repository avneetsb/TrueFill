//! Single shared pure-Rust causal feature pipeline (`tf-p3-f4-t2`, `tf-p3-f9-t1`, `ARCH-01`).
//!
//! Both offline batch research (`FeatureEngine::compute_batch`) and live online kernel
//! streaming (`FeatureEngine::step_tick`) execute the EXACT same fixed-state transition kernel,
//! making train/serve feature skew mathematically impossible (`max_abs_diff <= 1e-12`).
//!
//! Canonical 64-dimensional `state_vec: [f32; 64]` layout:
//! - `[0..31]`: Strategy Discovery Families 1–3 & 7 (technical indicators, confirmed-pivot patterns, market structure, PIT fundamentals)
//! - `[32..39]`: Reserved `0.0` for downstream Regime Engine `RegimeVector`
//! - `[40..47]`: Family 4 L5 order-flow microstructure
//! - `[48..55]`: Family 5 Black-76 Greeks & volatility microstructure
//! - `[56..63]`: Reserved `0.0` for downstream position manager/RMS/kernel live state

use serde::{Deserialize, Serialize};
use tf_core::TickL5;
use thiserror::Error;

/// Family 7 strictly point-in-time fundamentals, FII/DII flows & calendar event tags.
pub mod fundamentals;
/// Family 5 Black-76 volatility, Greeks & Dealer GEX microstructure.
pub mod greeks;
/// Family 1 strictly causal technical indicator recursions.
pub mod indicators;
/// Family 4 zero-allocation L5 order-flow & microstructure features.
pub mod orderflow;
/// Family 2 confirmed-pivot chart patterns (lag) & causal RANSAC trendlines.
pub mod patterns;
/// Family 3 market structure (`BOS`/`CHoCH`/`FVG`/`LiquiditySweep`) & Indian ORB/IB/CPR levels.
pub mod structure;

use self::fundamentals::{PitFundamentalSnapshot, evaluate_pit_fundamentals};
use self::greeks::{GreeksFamilyState, OptionChainContext};
use self::indicators::IndicatorFamilyState;
use self::orderflow::OrderFlowFamilyState;
use self::patterns::PatternFamilyState;
use self::structure::{PriorDayContext, StructureFamilyState};

/// Safe division denominator floor (`1e-12`) preventing `NaN`/`Inf` on flat or zero-volume bars.
pub const SAFE_DENOM_EPS: f64 = 1e-12;

/// Zero-NaN division helper.
#[inline]
#[must_use]
pub fn safe_div(num: f64, den: f64) -> f64 {
    if !num.is_finite() || !den.is_finite() || den.abs() < SAFE_DENOM_EPS {
        0.0
    } else {
        let q = num / den;
        if q.is_finite() { q } else { 0.0 }
    }
}

/// Causal warm-up / degradation state attached to every feature slot.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[repr(u8)]
pub enum FeatureStatus {
    /// Minimum warm-up bars `W_min` not yet elapsed; predicates MUST NOT fire.
    #[default]
    Warmup = 0,
    /// Strictly causal finite feature ready for `StrategyIr` evaluation.
    Ready = 1,
    /// Auxiliary input incomplete (e.g. `< 12` valid strikes for `DealerGEX`).
    Degraded = 2,
}

/// Typed errors emitted by feature extraction, discovery, and gauntlet enforcement.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum DiscoveryError {
    /// Future-stamped record (`available_at_ts_ns > event_ts_ns`) detected!
    #[error(
        "PIT violation: record available_at_ts_ns ({available_at_ts_ns}) > event_ts_ns ({event_ts_ns})"
    )]
    PitViolation {
        /// Timestamp when the record became observable.
        available_at_ts_ns: i64,
        /// Tick/decision timestamp being evaluated.
        event_ts_ns: i64,
    },
    /// global trial counter unavailable or zero (fail-closed).
    #[error("registry unavailable or cumulative_unique_trials_n == 0")]
    RegistryUnavailable,
    /// Single-shot holdout budget (`max_holdout_touches = 1`) already exhausted.
    #[error("Search registry single-shot holdout budget exhausted")]
    HoldoutBudgetExhausted,
    /// Batch slice lengths mismatched between ticks and contexts.
    #[error("ticks length ({ticks}) does not match contexts length ({ctxs})")]
    BatchLengthMismatch {
        /// Number of `TickL5` inputs.
        ticks: usize,
        /// Number of `MarketCtx` inputs.
        ctxs: usize,
    },
}

/// Contextual non-tick inputs supplied synchronously alongside each [`TickL5`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MarketCtx {
    /// Bar high in INR (if `<= 0.0`, derived from `tick.ltp / 1e4`).
    pub bar_high: f64,
    /// Bar low in INR (if `<= 0.0`, derived from `tick.ltp / 1e4`).
    pub bar_low: f64,
    /// Bar close in INR (if `<= 0.0`, derived from `tick.ltp / 1e4`).
    pub bar_close: f64,
    /// Bar volume (if `<= 0.0`, derived from `tick.ltq`).
    pub bar_volume: f64,
    /// Seconds elapsed since `00:00:00 IST` (`09:15 IST = 33_300`).
    pub ist_sec_of_day: u32,
    /// True on the first tick of a new Indian trading session (resets AVWAP/ORB/IB/CVD).
    pub is_new_session: bool,
    /// Prior trading day reference levels and market rules tick size.
    pub prior_day: PriorDayContext,
    /// Optional point-in-time option chain snapshot for Family 5.
    pub option_chain: Option<OptionChainContext>,
    /// Optional strictly point-in-time fundamental/event snapshot for Family 7.
    pub fundamentals: Option<PitFundamentalSnapshot>,
}

/// Canonical 64-slot causal feature frame emitted by [`FeatureEngine::step_tick`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FeatureFrame {
    /// Exact `f64` feature slot values (`[0..64]`) used for zero-drift `StrategyIr` VM evaluation.
    pub values_f64: [f64; 64],
    /// Shared `vector(64)` compact `f32` embedding (`strategy discovery -> Regime engine -> ML runtime -> Decision ledger`).
    pub state_vec: [f32; 64],
    /// Per-slot causal readiness status (`Warmup`, `Ready`, `Degraded`).
    pub status: [FeatureStatus; 64],
    /// Active Indian calendar event bitmask (`EVENT_*`).
    pub event_flags: u16,
    /// Event timestamp in UTC nanoseconds.
    pub event_ts_ns: i64,
}

impl Default for FeatureFrame {
    fn default() -> Self {
        Self {
            values_f64: [0.0; 64],
            state_vec: [0.0; 64],
            status: [FeatureStatus::Warmup; 64],
            event_flags: 0,
            event_ts_ns: 0,
        }
    }
}

/// Canonical slot index map into [`FeatureFrame::values_f64`] / [`FeatureFrame::state_vec`].
pub mod slots {
    /// Close price (`Price`).
    pub const CLOSE: usize = 0;
    /// `EMA(20)` (`Price`).
    pub const EMA_20: usize = 1;
    /// `EMA(50)` (`Price`).
    pub const EMA_50: usize = 2;
    /// `RSI(14)` (`Ratio`).
    pub const RSI_14: usize = 3;
    /// `ATR(14)` (`Price`).
    pub const ATR_14: usize = 4;
    /// `SuperTrend(10, 3.0)` band (`Price`).
    pub const SUPERTREND_BAND: usize = 5;
    /// `SuperTrend(10, 3.0)` direction (`Count`).
    pub const SUPERTREND_DIR: usize = 6;
    /// Session `AnchoredVWAP` (`Price`).
    pub const ANCHORED_VWAP: usize = 7;
    /// Bollinger `%B` (`Ratio`).
    pub const BB_PCT_B: usize = 8;
    /// Bollinger bandwidth bps (`Bps`).
    pub const BB_WIDTH_BPS: usize = 9;
    /// Keltner upper band (`Price`).
    pub const KELTNER_UPPER: usize = 10;
    /// Keltner lower band (`Price`).
    pub const KELTNER_LOWER: usize = 11;
    /// Wilder `ADX(14)` (`Ratio`).
    pub const ADX_14: usize = 12;
    /// Confirmed Swing High (`Price`).
    pub const LAST_SWING_HIGH: usize = 13;
    /// Confirmed Swing Low (`Price`).
    pub const LAST_SWING_LOW: usize = 14;
    /// RANSAC trendline slope bps/bar (`Bps`).
    pub const RANSAC_SLOPE_BPS: usize = 15;
    /// RANSAC distance in ATR units (`Ratio`).
    pub const RANSAC_DIST_ATR: usize = 16;
    /// Breakout-Retest signal (`Count`).
    pub const BREAKOUT_RETEST: usize = 17;
    /// Double Top/Bottom signal (`Count`).
    pub const DOUBLE_TOP_BOTTOM: usize = 18;
    /// Triangle/Flag signal (`Count`).
    pub const TRIANGLE_FLAG: usize = 19;
    /// BOS signal (`Count`).
    pub const BOS: usize = 20;
    /// CHoCH signal (`Count`).
    pub const CHOCH: usize = 21;
    /// Fair Value Gap signal (`Count`).
    pub const FVG: usize = 22;
    /// Liquidity sweep signal (`Count`).
    pub const LIQUIDITY_SWEEP: usize = 23;
    /// Indian 15m ORB High (`Price`).
    pub const ORB_HIGH: usize = 24;
    /// Indian 15m ORB Low (`Price`).
    pub const ORB_LOW: usize = 25;
    /// CPR Pivot (`Price`).
    pub const CPR_PIVOT: usize = 26;
    /// CPR width bps (`Bps`).
    pub const CPR_WIDTH_BPS: usize = 27;
    /// FII net futures OI 60d z-score (`Ratio`).
    pub const FII_NET_FUT_OI_Z60: usize = 28;
    /// FII/DII cash net ratio (`Ratio`).
    pub const FII_DII_CASH_NET_RATIO: usize = 29;
    /// Sector 20d relative strength (`Ratio`).
    pub const SECTOR_RS_20D: usize = 30;
    /// Days to earnings `[0..=90]` (`Count`).
    pub const DAYS_TO_EARNINGS: usize = 31;

    // [32..=39] reserved 0.0 for Regime Engine RegimeVector

    /// L1 order-book imbalance (`Ratio`).
    pub const OBI_L1: usize = 40;
    /// Exponentially decayed L1..L5 OBI (`Ratio`).
    pub const OBI_L5: usize = 41;
    /// Micro-price skew vs mid bps (`Bps`).
    pub const MICRO_SKEW_BPS: usize = 42;
    /// Bid-ask spread bps (`Bps`).
    pub const SPREAD_BPS: usize = 43;
    /// Spread 60-tick z-score (`Ratio`).
    pub const Z_SPREAD: usize = 44;
    /// Rolling 20-tick L5 depth delta (`Count`).
    pub const DEPTH_DELTA: usize = 45;
    /// Normalized session CVD (`Ratio`).
    pub const CVD_NORM: usize = 46;
    /// Aggressive L5 sweep flag (`Count`).
    pub const SWEEP_FLAG: usize = 47;

    /// Front ATM IV bps (`Bps`).
    pub const IV_BPS: usize = 48;
    /// IV Rank `[0..100]` (`Ratio`).
    pub const IVR: usize = 49;
    /// 25-delta Put-Call skew (`Vol`).
    pub const SKEW_25D: usize = 50;
    /// Term-structure slope (`Vol`).
    pub const TS_SLOPE: usize = 51;
    /// Black-76 ATM call Delta (`Ratio`).
    pub const DELTA: usize = 52;
    /// Black-76 ATM Gamma (`Ratio`).
    pub const GAMMA: usize = 53;
    /// Black-76 ATM Vega (`Ratio`).
    pub const VEGA: usize = 54;
    /// Volatility Risk Premium `IV - RV20` (`Vol`).
    pub const VRP: usize = 55;
    /// Dealer GEX / ADV20 ratio (`Ratio`, `Degraded` if `< 12` strikes).
    pub const DEALER_GEX_RATIO: usize = 32; // mirrored in diagnostic metadata; slots [32..39] stay 0.0 in state_vec!
}

/// Unified pure-Rust causal feature engine shared verbatim by batch research and live kernel dispatch.
#[derive(Clone, Copy, Debug)]
pub struct FeatureEngine {
    indicators: IndicatorFamilyState,
    patterns: PatternFamilyState,
    structure: StructureFamilyState,
    orderflow: OrderFlowFamilyState,
    greeks: GreeksFamilyState,
    last_dealer_gex: (f64, FeatureStatus),
    last_pcr_oi: f64,
    last_oi_4q: (f64, FeatureStatus),
}

impl Default for FeatureEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl FeatureEngine {
    /// Construct a fresh zero-allocation [`FeatureEngine`].
    #[must_use]
    pub const fn new() -> Self {
        Self {
            indicators: IndicatorFamilyState::new(),
            patterns: PatternFamilyState::new(patterns::DEFAULT_K_CONFIRM),
            structure: StructureFamilyState::new(),
            orderflow: OrderFlowFamilyState::new(),
            greeks: GreeksFamilyState::new(),
            last_dealer_gex: (0.0, FeatureStatus::Degraded),
            last_pcr_oi: 0.0,
            last_oi_4q: (0.0, FeatureStatus::Warmup),
        }
    }

    /// Latest `DealerGEX / ADV_20d` value and status (`Degraded` if valid strikes `< 12`).
    #[must_use]
    pub const fn last_dealer_gex(&self) -> (f64, FeatureStatus) {
        self.last_dealer_gex
    }

    /// Latest option-chain OI Put-Call Ratio.
    #[must_use]
    pub const fn last_pcr_oi(&self) -> f64 {
        self.last_pcr_oi
    }

    /// Latest 4-quadrant OI buildup signal and status.
    #[must_use]
    pub const fn last_oi_buildup_4q(&self) -> (f64, FeatureStatus) {
        self.last_oi_4q
    }

    /// Advance the causal pipeline by one [`TickL5`] and [`MarketCtx`] (0 heap allocations).
    pub fn step_tick(
        &mut self,
        tick: &TickL5,
        ctx: &MarketCtx,
    ) -> Result<FeatureFrame, DiscoveryError> {
        let event_ts_ns = if tick.exchange_ts_ns > 0 {
            tick.exchange_ts_ns
        } else {
            tick.recv_ts_ns
        };
        if ctx.is_new_session {
            self.indicators.reset_session_vwap();
            self.structure.reset_session();
            self.orderflow.reset_session();
        }

        let ltp_inr = (tick.ltp as f64) * 1e-4;
        let close = if ctx.bar_close > 0.0 {
            ctx.bar_close
        } else {
            ltp_inr
        };
        let high = if ctx.bar_high > 0.0 {
            ctx.bar_high.max(close)
        } else {
            close
        };
        let low = if ctx.bar_low > 0.0 {
            ctx.bar_low.min(close)
        } else {
            close
        };
        let volume = if ctx.bar_volume > 0.0 {
            ctx.bar_volume
        } else {
            f64::from(tick.ltq)
        };

        // Family 7 PIT validation first (fail immediately on future leakage!).
        let f7 = evaluate_pit_fundamentals(event_ts_ns, ctx.fundamentals.as_ref())?;
        // Family 1
        let f1 = self.indicators.update(high, low, close, volume);
        // Family 2
        let f2 = self.patterns.update(high, low, close, volume, f1.atr_14.0);
        // Family 3
        let f3 = self.structure.update(
            high,
            low,
            close,
            f1.atr_14.0,
            self.patterns.last_confirmed_high(),
            self.patterns.last_confirmed_low(),
            ctx.ist_sec_of_day,
            &ctx.prior_day,
        );
        // Family 4
        let f4 = self.orderflow.update(tick);
        // Family 5
        let f5 = self
            .greeks
            .update(close, tick.oi, ctx.option_chain.as_ref());
        self.last_dealer_gex = f5.dealer_gex_ratio;
        self.last_pcr_oi = f5.pcr_oi;
        self.last_oi_4q = f5.oi_buildup_4q;

        let mut frame = FeatureFrame {
            event_flags: f7.event_flags,
            event_ts_ns,
            ..FeatureFrame::default()
        };

        fn set_slot(frame: &mut FeatureFrame, idx: usize, val: f64, st: FeatureStatus) {
            let finite = if val.is_finite() { val } else { 0.0 };
            frame.values_f64[idx] = finite;
            frame.state_vec[idx] = finite as f32;
            frame.status[idx] = st;
        }

        // [0..31]: Strategy Discovery Families 1–3 & 7
        set_slot(&mut frame, slots::CLOSE, close, FeatureStatus::Ready);
        set_slot(&mut frame, slots::EMA_20, f1.ema_20.0, f1.ema_20.1);
        set_slot(&mut frame, slots::EMA_50, f1.ema_50.0, f1.ema_50.1);
        set_slot(&mut frame, slots::RSI_14, f1.rsi_14.0, f1.rsi_14.1);
        set_slot(&mut frame, slots::ATR_14, f1.atr_14.0, f1.atr_14.1);
        set_slot(
            &mut frame,
            slots::SUPERTREND_BAND,
            f1.supertrend_band.0,
            f1.supertrend_band.1,
        );
        set_slot(
            &mut frame,
            slots::SUPERTREND_DIR,
            f1.supertrend_dir.0,
            f1.supertrend_dir.1,
        );
        set_slot(
            &mut frame,
            slots::ANCHORED_VWAP,
            f1.anchored_vwap.0,
            f1.anchored_vwap.1,
        );
        set_slot(&mut frame, slots::BB_PCT_B, f1.bb_pct_b.0, f1.bb_pct_b.1);
        set_slot(
            &mut frame,
            slots::BB_WIDTH_BPS,
            f1.bb_width_bps.0,
            f1.bb_width_bps.1,
        );
        set_slot(
            &mut frame,
            slots::KELTNER_UPPER,
            f1.keltner_upper.0,
            f1.keltner_upper.1,
        );
        set_slot(
            &mut frame,
            slots::KELTNER_LOWER,
            f1.keltner_lower.0,
            f1.keltner_lower.1,
        );
        set_slot(&mut frame, slots::ADX_14, f1.adx_14.0, f1.adx_14.1);
        set_slot(
            &mut frame,
            slots::LAST_SWING_HIGH,
            f2.last_swing_high,
            f2.status,
        );
        set_slot(
            &mut frame,
            slots::LAST_SWING_LOW,
            f2.last_swing_low,
            f2.status,
        );
        set_slot(
            &mut frame,
            slots::RANSAC_SLOPE_BPS,
            f2.ransac_slope_bps,
            f2.status,
        );
        set_slot(
            &mut frame,
            slots::RANSAC_DIST_ATR,
            f2.ransac_dist_atr,
            f2.status,
        );
        set_slot(
            &mut frame,
            slots::BREAKOUT_RETEST,
            f2.breakout_retest_flag,
            f2.status,
        );
        set_slot(
            &mut frame,
            slots::DOUBLE_TOP_BOTTOM,
            f2.double_top_bottom_flag,
            f2.status,
        );
        set_slot(
            &mut frame,
            slots::TRIANGLE_FLAG,
            f2.triangle_flag,
            f2.status,
        );
        set_slot(&mut frame, slots::BOS, f3.bos_signal, f2.status);
        set_slot(&mut frame, slots::CHOCH, f3.choch_signal, f2.status);
        set_slot(&mut frame, slots::FVG, f3.fvg_signal, FeatureStatus::Ready);
        set_slot(
            &mut frame,
            slots::LIQUIDITY_SWEEP,
            f3.liquidity_sweep,
            f2.status,
        );
        set_slot(&mut frame, slots::ORB_HIGH, f3.orb_high.0, f3.orb_high.1);
        set_slot(&mut frame, slots::ORB_LOW, f3.orb_low.0, f3.orb_low.1);
        set_slot(&mut frame, slots::CPR_PIVOT, f3.cpr_pivot.0, f3.cpr_pivot.1);
        set_slot(
            &mut frame,
            slots::CPR_WIDTH_BPS,
            f3.cpr_width_bps.0,
            f3.cpr_width_bps.1,
        );
        set_slot(
            &mut frame,
            slots::FII_NET_FUT_OI_Z60,
            f7.fii_net_fut_oi_z60.0,
            f7.fii_net_fut_oi_z60.1,
        );
        set_slot(
            &mut frame,
            slots::FII_DII_CASH_NET_RATIO,
            f7.fii_dii_cash_net_ratio.0,
            f7.fii_dii_cash_net_ratio.1,
        );
        set_slot(
            &mut frame,
            slots::SECTOR_RS_20D,
            f7.sector_rs_20d.0,
            f7.sector_rs_20d.1,
        );
        set_slot(
            &mut frame,
            slots::DAYS_TO_EARNINGS,
            f7.days_to_earnings,
            FeatureStatus::Ready,
        );

        // [32..=39]: Strictly 0.0 reserved for downstream Regime Engine RegimeVector
        for idx in 32..40 {
            frame.values_f64[idx] = 0.0;
            frame.state_vec[idx] = 0.0;
            frame.status[idx] = FeatureStatus::Warmup;
        }

        // [40..=47]: Family 4 L5 Order Flow
        set_slot(&mut frame, slots::OBI_L1, f4.obi_l1, FeatureStatus::Ready);
        set_slot(&mut frame, slots::OBI_L5, f4.obi_l5, FeatureStatus::Ready);
        set_slot(
            &mut frame,
            slots::MICRO_SKEW_BPS,
            f4.micro_skew_bps,
            FeatureStatus::Ready,
        );
        set_slot(
            &mut frame,
            slots::SPREAD_BPS,
            f4.spread_bps,
            FeatureStatus::Ready,
        );
        set_slot(&mut frame, slots::Z_SPREAD, f4.z_spread.0, f4.z_spread.1);
        set_slot(
            &mut frame,
            slots::DEPTH_DELTA,
            f4.depth_delta.0,
            f4.depth_delta.1,
        );
        set_slot(
            &mut frame,
            slots::CVD_NORM,
            f4.cvd_norm,
            FeatureStatus::Ready,
        );
        set_slot(
            &mut frame,
            slots::SWEEP_FLAG,
            f4.sweep_flag.0,
            f4.sweep_flag.1,
        );

        // [48..=55]: Family 5 Black-76 Volatility & Options Microstructure
        let chain_ready = if ctx.option_chain.is_some() {
            FeatureStatus::Ready
        } else {
            FeatureStatus::Warmup
        };
        set_slot(&mut frame, slots::IV_BPS, f5.iv_bps, chain_ready);
        set_slot(&mut frame, slots::IVR, f5.ivr.0, f5.ivr.1);
        set_slot(&mut frame, slots::SKEW_25D, f5.skew_25d, chain_ready);
        set_slot(&mut frame, slots::TS_SLOPE, f5.ts_slope, chain_ready);
        set_slot(&mut frame, slots::DELTA, f5.delta, chain_ready);
        set_slot(&mut frame, slots::GAMMA, f5.gamma, chain_ready);
        set_slot(&mut frame, slots::VEGA, f5.vega, chain_ready);
        set_slot(&mut frame, slots::VRP, f5.vrp.0, f5.vrp.1);

        // [56..=63]: Strictly 0.0 reserved for downstream position manager/RMS/kernel live state
        for idx in 56..64 {
            frame.values_f64[idx] = 0.0;
            frame.state_vec[idx] = 0.0;
            frame.status[idx] = FeatureStatus::Warmup;
        }

        Ok(frame)
    }

    /// Vectorized batch research driver delegating directly to [`Self::step_tick`] so
    /// train/serve numerical divergence is structurally impossible (`max_abs_diff == 0.0 <= 1e-12`).
    pub fn compute_batch(
        ticks: &[TickL5],
        ctxs: &[MarketCtx],
    ) -> Result<Vec<FeatureFrame>, DiscoveryError> {
        if ticks.len() != ctxs.len() {
            return Err(DiscoveryError::BatchLengthMismatch {
                ticks: ticks.len(),
                ctxs: ctxs.len(),
            });
        }
        let mut engine = Self::new();
        let mut out = Vec::with_capacity(ticks.len());
        for (tick, ctx) in ticks.iter().zip(ctxs.iter()) {
            out.push(engine.step_tick(tick, ctx)?);
        }
        Ok(out)
    }
}

#[cfg(test)]
fn synth_series(len: usize) -> (Vec<TickL5>, Vec<MarketCtx>) {
    use tf_black76::StrikeGexInput;
    use tf_core::DepthLevel;

    let mut ticks = Vec::with_capacity(len);
    let mut ctxs = Vec::with_capacity(len);
    let mut price = 24_500.0_f64;
    let base_ts = 1_767_000_000_000_000_000_i64;

    for i in 0..len {
        let wave = libm::sin((i as f64) * 0.07) * 18.0 + libm::cos((i as f64) * 0.019) * 9.0;
        price = (price + wave * 0.15).max(1_000.0);
        let ltp_1e4 = (price * 10_000.0) as i64;
        let ts_ns = base_ts + (i as i64) * 1_000_000_000;
        let mut tick = TickL5 {
            instrument_key: 42,
            exchange_ts_ns: ts_ns,
            recv_ts_ns: ts_ns,
            agg_out_ts_ns: ts_ns,
            ltp: ltp_1e4,
            ltq: 75 + ((i % 5) as u32) * 25,
            volume: ((i + 1) as u64) * 150,
            oi: 500_000 + ((i % 100) as u64) * 1_000,
            provenance: 2,
            ..TickL5::default()
        };
        for lvl in 0..5 {
            tick.bids[lvl] = DepthLevel {
                price: ltp_1e4 - ((lvl as i64 + 1) * 500),
                qty: 200 + ((i + lvl) % 7) as u32 * 50,
                orders: 4,
                _pad: 0,
            };
            tick.asks[lvl] = DepthLevel {
                price: ltp_1e4 + ((lvl as i64 + 1) * 500),
                qty: 180 + ((i + lvl * 2) % 6) as u32 * 40,
                orders: 3,
                _pad: 0,
            };
        }

        let strikes: Vec<StrikeGexInput> = (0..14)
            .map(|k| StrikeGexInput {
                strike: 24_000.0 + (k as f64) * 100.0,
                is_call: k % 2 == 0,
                gamma: 0.0004,
                open_interest: 10_000 + (k as u64) * 500,
                lot_size: 75,
            })
            .collect();

        let ctx = MarketCtx {
            bar_high: price + 8.0,
            bar_low: price - 7.5,
            bar_close: price,
            bar_volume: 1_000.0 + ((i % 11) as f64) * 150.0,
            ist_sec_of_day: structure::IST_OPEN_SEC + ((i % 375) as u32) * 60,
            is_new_session: i > 0 && i % 375 == 0,
            prior_day: PriorDayContext {
                pdh: 24_650.0,
                pdl: 24_350.0,
                pdc: 24_480.0,
                corp_action_factor: 1.0,
                session_duration_mins: 375,
                tick_size_inr: 0.05,
            },
            option_chain: Some(OptionChainContext {
                forward: price,
                atm_strike: 24_500.0,
                front_time_years: 14.0 / 365.0,
                rate: 0.065,
                atm_iv_front: 0.14 + 0.01 * libm::sin((i as f64) * 0.03),
                atm_iv_next: 0.155,
                iv_25d_put: 0.17,
                iv_25d_call: 0.13,
                total_pe_oi: 1_200_000,
                total_ce_oi: 1_000_000,
                total_pe_vol: 300_000,
                total_ce_vol: 250_000,
                adv_20d: 50_000_000_000.0,
                lot_multiplier: 75.0,
                strikes,
            }),
            fundamentals: Some(PitFundamentalSnapshot {
                available_at_ts_ns: ts_ns - 60_000_000_000,
                fii_net_fut_oi_z60: 0.85,
                fii_dii_cash_net_ratio: 0.04,
                sector_rs_20d: 0.025,
                days_to_earnings: 18,
                event_flags: fundamentals::EVENT_WEEKLY_EXPIRY,
                history_days: 90,
            }),
        };
        ticks.push(tick);
        ctxs.push(ctx);
    }
    (ticks, ctxs)
}

/// Verifier for `tf-p3-f4-t2`: `cargo test -p tf-strategy features::prefix_truncation_causality`
#[cfg(test)]
#[allow(clippy::expect_used)]
#[test]
fn prefix_truncation_causality() {
    let total = 10_050usize;
    let (ticks, ctxs) = synth_series(total);

    let full = FeatureEngine::compute_batch(&ticks, &ctxs).expect("full batch");

    // Prefix invariance check across checkpoints spanning 0..10_000:
    // eval(series[0..=t])[t] == eval(series[0..=t+50])[t] within <= 1e-12 across all 64 slots!
    for t in [200usize, 500, 1_500, 4_000, 7_500, 9_999] {
        let prefix = FeatureEngine::compute_batch(&ticks[..=t], &ctxs[..=t]).expect("prefix");
        let a = prefix[t];
        let b = full[t];
        for slot in 0..64 {
            assert!(a.values_f64[slot].is_finite(), "non-finite slot {slot}");
            assert!(a.state_vec[slot].is_finite(), "non-finite f32 slot {slot}");
            assert_eq!(a.status[slot], b.status[slot], "status drift slot {slot}");
            assert!(
                (a.values_f64[slot] - b.values_f64[slot]).abs() <= 1e-12,
                "look-ahead drift at t={t} slot={slot}: {} vs {}",
                a.values_f64[slot],
                b.values_f64[slot]
            );
        }
        // Reserved slots [32..40] and [56..64] strictly zeroed at strategy discovery emission.
        for idx in (32..40).chain(56..64) {
            assert_eq!(a.state_vec[idx], 0.0);
        }
    }

    // Zero NaN/Inf on flat, zero-volume series.
    let flat_tick = TickL5 {
        exchange_ts_ns: 1_000,
        ltp: 1_000_000,
        ..TickL5::default()
    };
    let flat_ctx = MarketCtx {
        bar_high: 100.0,
        bar_low: 100.0,
        bar_close: 100.0,
        bar_volume: 0.0,
        ..MarketCtx::default()
    };
    let mut flat_eng = FeatureEngine::new();
    for _ in 0..200 {
        let frame = flat_eng
            .step_tick(&flat_tick, &flat_ctx)
            .expect("flat tick");
        assert!(frame.values_f64.iter().all(|v| v.is_finite()));
        assert!(frame.state_vec.iter().all(|v| v.is_finite()));
    }

    // DealerGEX degrades cleanly when < 12 valid strikes.
    let mut deg_ctx = ctxs[0].clone();
    if let Some(ref mut ch) = deg_ctx.option_chain {
        ch.strikes.truncate(8);
    }
    let mut deg_eng = FeatureEngine::new();
    assert!(deg_eng.step_tick(&ticks[0], &deg_ctx).is_ok());
    assert_eq!(deg_eng.last_dealer_gex().1, FeatureStatus::Degraded);

    // Future-stamped fundamental triggers DiscoveryError::PitViolation immediately!
    let mut pit_ctx = ctxs[0].clone();
    if let Some(ref mut f) = pit_ctx.fundamentals {
        f.available_at_ts_ns = ticks[0].exchange_ts_ns + 1;
    }
    assert!(matches!(
        deg_eng.step_tick(&ticks[0], &pit_ctx),
        Err(DiscoveryError::PitViolation { .. })
    ));
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    /// Verifier for `tf-p3-f9-t1`: `cargo test -p tf-strategy features::tests::train_serve_parity_1e12`
    #[test]
    fn train_serve_parity_1e12() {
        let n = 10_000usize;
        let (ticks, ctxs) = synth_series(n);

        // Path A: Batch offline research scan
        let batch = FeatureEngine::compute_batch(&ticks, &ctxs).expect("batch");

        // Path B: Online tick-by-tick kernel streaming dispatch
        let mut live = FeatureEngine::new();
        let mut max_abs_diff = 0.0_f64;
        for i in 0..n {
            let online = live.step_tick(&ticks[i], &ctxs[i]).expect("online tick");
            assert_eq!(online.status, batch[i].status);
            assert_eq!(online.event_flags, batch[i].event_flags);
            for slot in 0..64 {
                let d = (online.values_f64[slot] - batch[i].values_f64[slot]).abs();
                if d > max_abs_diff {
                    max_abs_diff = d;
                }
                assert!(
                    (online.state_vec[slot] - batch[i].state_vec[slot]).abs() <= 1e-12_f32,
                    "state_vec mismatch at tick {i} slot {slot}"
                );
            }
        }
        assert!(
            max_abs_diff <= 1e-12,
            "train/serve max_abs_diff {max_abs_diff} exceeded 1e-12"
        );
    }
}
