//! Family 7: Strictly Point-in-Time (PIT) Fundamentals, FII/DII Flows & Indian Event Tags
//! (`PRE-C04-01`: `available_at_ts_ns <= event_ts_ns`; EOD `19:30 IST` FII/DII release stamped
//! `T+1 09:15 IST` per `EC-C04-12`).

use serde::{Deserialize, Serialize};

use crate::features::{DiscoveryError, FeatureStatus};

/// Event bitmask flags (`SUB-C04 §1.7`).
pub const EVENT_WEEKLY_EXPIRY: u16 = 1 << 0;
/// Monthly F&O expiry day.
pub const EVENT_MONTHLY_EXPIRY: u16 = 1 << 1;
/// RBI MPC policy decision window.
pub const EVENT_RBI_MPC: u16 = 1 << 2;
/// Union Budget session.
pub const EVENT_UNION_BUDGET: u16 = 1 << 3;
/// Major NSE/MSCI index rebalance day.
pub const EVENT_INDEX_REBAL: u16 = 1 << 4;
/// Corporate action ex-date.
pub const EVENT_CORP_ACTION_EXDATE: u16 = 1 << 5;
/// Corporate earnings/results window.
pub const EVENT_RESULTS_WINDOW: u16 = 1 << 6;

/// Point-in-time fundamental & flow snapshot stamped with its exact `available_at_ts_ns`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PitFundamentalSnapshot {
    /// Earliest UTC nanosecond timestamp at which this record became publicly observable
    /// (for NSE EOD FII/DII released `19:30 IST`, strictly `T+1 09:15:00 IST`).
    pub available_at_ts_ns: i64,
    /// FII net index-futures OI 60-day z-score (`Ratio`).
    pub fii_net_fut_oi_z60: f64,
    /// Daily net `(FII + DII) / NIFTY cash turnover` ratio (`Ratio`).
    pub fii_dii_cash_net_ratio: f64,
    /// Stock 20d return minus NIFTY 50 20d return (`Ratio`).
    pub sector_rs_20d: f64,
    /// Calendar days until next earnings (`[0..=90]`).
    pub days_to_earnings: i32,
    /// Active Indian calendar event bitmask (`EVENT_*`).
    pub event_flags: u16,
    /// Number of valid PIT trading sessions accumulated (for `W_min = 60` / `20` warm-up gating).
    pub history_days: u16,
}

/// Output bundle of Family 7 PIT fundamentals & event tags.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FundamentalOutputs {
    /// `fii_net_fut_oi_z60` (`W_min = 60` trading days).
    pub fii_net_fut_oi_z60: (f64, FeatureStatus),
    /// `fii_dii_cash_net_ratio` (`W_min = 20` trading days).
    pub fii_dii_cash_net_ratio: (f64, FeatureStatus),
    /// `sector_rs_20d` (`W_min = 20` trading days).
    pub sector_rs_20d: (f64, FeatureStatus),
    /// Clamped days to earnings `[0..=90]` (`W_min = 0`).
    pub days_to_earnings: f64,
    /// Active Indian calendar event bitmask (`W_min = 0`).
    pub event_flags: u16,
}

/// Validate strict `PRE-C04-01` PIT availability (`available_at_ts_ns <= event_ts_ns`) and
/// project Family 7 features without look-ahead.
pub fn evaluate_pit_fundamentals(
    event_ts_ns: i64,
    snap: Option<&PitFundamentalSnapshot>,
) -> Result<FundamentalOutputs, DiscoveryError> {
    let Some(s) = snap else {
        return Ok(FundamentalOutputs {
            fii_net_fut_oi_z60: (0.0, FeatureStatus::Warmup),
            fii_dii_cash_net_ratio: (0.0, FeatureStatus::Warmup),
            sector_rs_20d: (0.0, FeatureStatus::Warmup),
            days_to_earnings: 90.0,
            event_flags: 0,
        });
    };

    if s.available_at_ts_ns > event_ts_ns {
        return Err(DiscoveryError::PitViolation {
            available_at_ts_ns: s.available_at_ts_ns,
            event_ts_ns,
        });
    }

    let z60_status = if s.history_days >= 60 && s.fii_net_fut_oi_z60.is_finite() {
        FeatureStatus::Ready
    } else {
        FeatureStatus::Warmup
    };
    let d20_status = if s.history_days >= 20
        && s.fii_dii_cash_net_ratio.is_finite()
        && s.sector_rs_20d.is_finite()
    {
        FeatureStatus::Ready
    } else {
        FeatureStatus::Warmup
    };

    Ok(FundamentalOutputs {
        fii_net_fut_oi_z60: (
            if s.fii_net_fut_oi_z60.is_finite() {
                s.fii_net_fut_oi_z60
            } else {
                0.0
            },
            z60_status,
        ),
        fii_dii_cash_net_ratio: (
            if s.fii_dii_cash_net_ratio.is_finite() {
                s.fii_dii_cash_net_ratio
            } else {
                0.0
            },
            d20_status,
        ),
        sector_rs_20d: (
            if s.sector_rs_20d.is_finite() {
                s.sector_rs_20d
            } else {
                0.0
            },
            d20_status,
        ),
        days_to_earnings: f64::from(s.days_to_earnings.clamp(0, 90)),
        event_flags: s.event_flags,
    })
}
