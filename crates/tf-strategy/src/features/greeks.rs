//! Family 5: Black-76 Volatility & Options Microstructure (`IVRank`/`IVP`, `Skew25D`,
//! `TermStructure`, `DealerGEX` with `< 12` strikes `Degraded` guard per `PRE-C04-06`,
//! `OIBuildup4Q`, `PCR`, `VRP`) powered directly by `tf-black76` (`SUB-C04 §1.6`).

use tf_black76::{SECONDS_PER_YEAR, StrikeGexInput, black76_greeks, compute_chain_gex};

use crate::features::{FeatureStatus, safe_div};

/// Minimum valid strikes required for `DealerGEX` (`PRE-C04-06`); fewer returns `Degraded`.
pub const MIN_GEX_VALID_STRIKES: usize = 12;
const IV_HIST_CAP: usize = 252;
const RV_CAP: usize = 21;

/// Point-in-time option-chain snapshot fed into Family 5 (`0` ambient I/O).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OptionChainContext {
    /// Forward/futures underlying price `F`.
    pub forward: f64,
    /// Front-expiry ATM strike `K`.
    pub atm_strike: f64,
    /// Time to front expiry in years.
    pub front_time_years: f64,
    /// Risk-free discount rate (annualized).
    pub rate: f64,
    /// Front-expiry ATM implied volatility (annualized decimal, e.g. `0.16`).
    pub atm_iv_front: f64,
    /// Next-expiry ATM implied volatility (annualized decimal).
    pub atm_iv_next: f64,
    /// 25-delta put IV (annualized decimal).
    pub iv_25d_put: f64,
    /// 25-delta call IV (annualized decimal).
    pub iv_25d_call: f64,
    /// Aggregate active-expiry PE open interest.
    pub total_pe_oi: u64,
    /// Aggregate active-expiry CE open interest.
    pub total_ce_oi: u64,
    /// Aggregate active-expiry PE volume.
    pub total_pe_vol: u64,
    /// Aggregate active-expiry CE volume.
    pub total_ce_vol: u64,
    /// 20-day Average Daily Value (`ADV_20d`) for `gex_adv_ratio`.
    pub adv_20d: f64,
    /// Contract lot multiplier for GEX scaling.
    pub lot_multiplier: f64,
    /// Chain strikes for `tf_black76::compute_chain_gex` (`< 12` triggers `Degraded`).
    pub strikes: Vec<StrikeGexInput>,
}

/// Output bundle of Family 5 Black-76 & options microstructure features (`state_vec[48..55]`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GreeksOutputs {
    /// Slot 48: Front ATM IV in basis points (`atm_iv_front * 10_000`).
    pub iv_bps: f64,
    /// Slot 49: Rolling IV Rank `[0..100]` (`Warmup` until 60 observations).
    pub ivr: (f64, FeatureStatus),
    /// IV Percentile `[0..100]` (`Warmup` until 60 observations).
    pub ivp: (f64, FeatureStatus),
    /// Slot 50: `IV(25D Put) - IV(25D Call)` skew.
    pub skew_25d: f64,
    /// Slot 51: `IV(ATM, next) - IV(ATM, front)` term structure slope.
    pub ts_slope: f64,
    /// Slot 52: Black-76 ATM call Delta.
    pub delta: f64,
    /// Slot 53: Black-76 ATM Gamma.
    pub gamma: f64,
    /// Slot 54: Black-76 ATM Vega.
    pub vega: f64,
    /// Slot 55: Volatility Risk Premium `IV_ATM - RV_20` (`Warmup` until 21 closes).
    pub vrp: (f64, FeatureStatus),
    /// Dealer Gamma Exposure normalized by `ADV_20d` (`Degraded` when `< 12` valid strikes).
    pub dealer_gex_ratio: (f64, FeatureStatus),
    /// 4-quadrant OI buildup (`+2`, `-2`, `+1`, `-1`, `0`).
    pub oi_buildup_4q: (f64, FeatureStatus),
    /// Open-interest Put-Call Ratio.
    pub pcr_oi: f64,
    /// Volume Put-Call Ratio.
    pub pcr_vol: f64,
}

/// Zero-allocation causal Black-76 volatility & options microstructure tracker.
#[derive(Clone, Copy, Debug)]
pub struct GreeksFamilyState {
    iv_ring: [f64; IV_HIST_CAP],
    iv_head: usize,
    iv_len: usize,
    close_ring: [f64; RV_CAP],
    close_head: usize,
    close_len: usize,
    prev_close: f64,
    prev_oi: u64,
    bars_seen: usize,
}

impl Default for GreeksFamilyState {
    fn default() -> Self {
        Self::new()
    }
}

impl GreeksFamilyState {
    /// Construct a fresh causal options/volatility state.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            iv_ring: [0.0; IV_HIST_CAP],
            iv_head: 0,
            iv_len: 0,
            close_ring: [0.0; RV_CAP],
            close_head: 0,
            close_len: 0,
            prev_close: 0.0,
            prev_oi: 0,
            bars_seen: 0,
        }
    }

    /// Advance Family 5 features causally using `tf-black76`.
    pub fn update(
        &mut self,
        close: f64,
        oi: u64,
        chain: Option<&OptionChainContext>,
    ) -> GreeksOutputs {
        self.bars_seen = self.bars_seen.saturating_add(1);

        // Track trailing closes for 20-bar realized volatility (VRP)
        self.close_ring[self.close_head] = close.max(1e-6);
        self.close_head = (self.close_head + 1) % RV_CAP;
        if self.close_len < RV_CAP {
            self.close_len += 1;
        }
        let rv_20 = if self.close_len >= RV_CAP {
            let mut sq_sum = 0.0;
            for step in 1..RV_CAP {
                let idx_prev = (self.close_head + step - 1) % RV_CAP;
                let idx_curr = (self.close_head + step) % RV_CAP;
                let lr = libm::log(self.close_ring[idx_curr] / self.close_ring[idx_prev]);
                sq_sum += lr * lr;
            }
            libm::sqrt((252.0 / 20.0) * sq_sum)
        } else {
            0.0
        };

        // 4-quadrant OI buildup
        let (oi_4q, oi_status) = if self.bars_seen >= 2 {
            let dp = close - self.prev_close;
            let doi = (oi as i128) - (self.prev_oi as i128);
            let q = if dp > 0.0 && doi > 0 {
                2.0
            } else if dp < 0.0 && doi > 0 {
                -2.0
            } else if dp > 0.0 && doi < 0 {
                1.0
            } else if dp < 0.0 && doi < 0 {
                -1.0
            } else {
                0.0
            };
            (q, FeatureStatus::Ready)
        } else {
            (0.0, FeatureStatus::Warmup)
        };

        self.prev_close = close;
        self.prev_oi = oi;

        let Some(c) = chain else {
            return GreeksOutputs {
                ivr: (0.0, FeatureStatus::Warmup),
                ivp: (0.0, FeatureStatus::Warmup),
                vrp: (0.0, FeatureStatus::Warmup),
                dealer_gex_ratio: (0.0, FeatureStatus::Degraded),
                oi_buildup_4q: (oi_4q, oi_status),
                ..GreeksOutputs::default()
            };
        };

        let iv = c.atm_iv_front.max(0.0);
        self.iv_ring[self.iv_head] = iv;
        self.iv_head = (self.iv_head + 1) % IV_HIST_CAP;
        if self.iv_len < IV_HIST_CAP {
            self.iv_len += 1;
        }
        let mut iv_min = f64::INFINITY;
        let mut iv_max = f64::NEG_INFINITY;
        let mut below = 0usize;
        for &v in self.iv_ring.iter().take(self.iv_len) {
            if v < iv_min {
                iv_min = v;
            }
            if v > iv_max {
                iv_max = v;
            }
            if v < iv {
                below += 1;
            }
        }
        let ivr_val = if (iv_max - iv_min) <= 1e-6 {
            50.0
        } else {
            ((iv - iv_min) / (iv_max - iv_min) * 100.0).clamp(0.0, 100.0)
        };
        let ivp_val = (100.0 * (below as f64) / (self.iv_len as f64)).clamp(0.0, 100.0);
        let iv_status = if self.iv_len >= 60 {
            FeatureStatus::Ready
        } else {
            FeatureStatus::Warmup
        };

        let (delta, gamma, vega) =
            if c.forward > 0.0 && c.atm_strike > 0.0 && c.front_time_years > 0.0 && iv > 0.0 {
                match black76_greeks(
                    c.forward,
                    c.atm_strike,
                    c.front_time_years * SECONDS_PER_YEAR,
                    c.rate,
                    iv,
                    true,
                ) {
                    Ok(g) => (g.delta, g.gamma, g.vega),
                    Err(_) => (0.5, 0.0, 0.0),
                }
            } else {
                (0.0, 0.0, 0.0)
            };

        // DealerGEX via tf-black76 (`PRE-C04-06`: < 12 valid strikes -> FeatureStatus::Degraded)
        let (dealer_gex_ratio, gex_status) = if c.strikes.len() < MIN_GEX_VALID_STRIKES {
            (0.0, FeatureStatus::Degraded)
        } else {
            let spot = c.forward.max(1e-6);
            let summary = compute_chain_gex(spot, &c.strikes);
            let ratio = if c.adv_20d > 0.0 {
                safe_div(summary.total_net_gex, c.adv_20d)
            } else {
                summary.total_net_gex
            };
            (ratio, FeatureStatus::Ready)
        };

        let vrp_status = if self.close_len >= RV_CAP {
            FeatureStatus::Ready
        } else {
            FeatureStatus::Warmup
        };
        let pcr_oi = (c.total_pe_oi as f64) / (c.total_ce_oi.max(1) as f64);
        let pcr_vol = (c.total_pe_vol as f64) / (c.total_ce_vol.max(1) as f64);

        GreeksOutputs {
            iv_bps: iv * 10_000.0,
            ivr: (ivr_val, iv_status),
            ivp: (ivp_val, iv_status),
            skew_25d: c.iv_25d_put - c.iv_25d_call,
            ts_slope: c.atm_iv_next - iv,
            delta,
            gamma,
            vega,
            vrp: (iv - rv_20, vrp_status),
            dealer_gex_ratio: (dealer_gex_ratio, gex_status),
            oi_buildup_4q: (oi_4q, oi_status),
            pcr_oi,
            pcr_vol,
        }
    }
}
