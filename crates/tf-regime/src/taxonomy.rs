//! Canonical C06 dual-horizon regime taxonomy (`6` Macro + `4` Intraday) and `RegimeVector`
//! mapping to C05 state slots `[32..40]` (`tf-p4-f3-t2`).

use serde::{Deserialize, Serialize};

/// Number of Macro daily/swing market regimes (`6`, matching `m0015` `array_length = 6`).
pub const MACRO_REGIME_COUNT: usize = 6;
/// Number of Intraday execution market regimes (`4`, matching `m0015` `array_length = 4`).
pub const INTRADAY_REGIME_COUNT: usize = 4;

/// C10 calendar bitmask flag indicating expiry/event day prior boost (`w_event = 3.0`).
pub const CALENDAR_FLAG_EVENT_EXPIRY: u16 = 0x0001;

/// Six canonical Macro Indian market regimes (`C06 §2.1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[repr(u8)]
pub enum MacroRegime {
    /// Quiet upward trend with compressed IV.
    TrendingLowVol = 0,
    /// Directional trend with expanding volatility.
    TrendingHighVol = 1,
    /// Mean-reverting rangebound compression.
    RangeLowVol = 2,
    /// Wide choppy oscillation without sustained trend.
    RangeHighVol = 3,
    /// Sharp drawdown / panic volatility spike.
    CrisisCrash = 4,
    /// Major macro event / expiry IV regime.
    EventExpiry = 5,
}

impl MacroRegime {
    /// All 6 macro states in canonical index order `0..6`.
    pub const ALL: [Self; MACRO_REGIME_COUNT] = [
        Self::TrendingLowVol,
        Self::TrendingHighVol,
        Self::RangeLowVol,
        Self::RangeHighVol,
        Self::CrisisCrash,
        Self::EventExpiry,
    ];

    /// Decode index `0..6`.
    #[must_use]
    pub const fn from_index(idx: usize) -> Self {
        match idx {
            0 => Self::TrendingLowVol,
            1 => Self::TrendingHighVol,
            2 => Self::RangeLowVol,
            3 => Self::RangeHighVol,
            4 => Self::CrisisCrash,
            _ => Self::EventExpiry,
        }
    }

    /// Canonical SQL/API label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TrendingLowVol => "TRENDING_LOW_VOL",
            Self::TrendingHighVol => "TRENDING_HIGH_VOL",
            Self::RangeLowVol => "RANGE_LOW_VOL",
            Self::RangeHighVol => "RANGE_HIGH_VOL",
            Self::CrisisCrash => "CRISIS_CRASH",
            Self::EventExpiry => "EVENT_EXPIRY",
        }
    }

    /// Risk severity rank (higher = riskier regime requiring de-risking).
    #[must_use]
    pub const fn risk_severity(self) -> u8 {
        match self {
            Self::TrendingLowVol | Self::RangeLowVol => 1,
            Self::TrendingHighVol | Self::RangeHighVol => 2,
            Self::EventExpiry => 3,
            Self::CrisisCrash => 4,
        }
    }
}

/// Four canonical Intraday Indian market regimes (`C06 §2.1`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[repr(u8)]
pub enum IntradayRegime {
    /// Orderly balanced auction / low realized volatility.
    CalmBalanced = 0,
    /// Clean directional intraday trend.
    DirectionalDrive = 1,
    /// Whipsaw / stop-hunting chop.
    ChoppyWhipsaw = 2,
    /// Intraday flash shock / liquidity vacuum.
    FlashShock = 3,
}

impl IntradayRegime {
    /// All 4 intraday states in canonical index order `0..4`.
    pub const ALL: [Self; INTRADAY_REGIME_COUNT] = [
        Self::CalmBalanced,
        Self::DirectionalDrive,
        Self::ChoppyWhipsaw,
        Self::FlashShock,
    ];

    /// Decode index `0..4`.
    #[must_use]
    pub const fn from_index(idx: usize) -> Self {
        match idx {
            0 => Self::CalmBalanced,
            1 => Self::DirectionalDrive,
            2 => Self::ChoppyWhipsaw,
            _ => Self::FlashShock,
        }
    }

    /// Canonical SQL/API label.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CalmBalanced => "CALM_BALANCED",
            Self::DirectionalDrive => "DIRECTIONAL_DRIVE",
            Self::ChoppyWhipsaw => "CHOPPY_WHIPSAW",
            Self::FlashShock => "FLASH_SHOCK",
        }
    }

    /// Risk severity rank (higher = riskier regime).
    #[must_use]
    pub const fn risk_severity(self) -> u8 {
        match self {
            Self::CalmBalanced | Self::DirectionalDrive => 1,
            Self::ChoppyWhipsaw => 2,
            Self::FlashShock => 4,
        }
    }
}

/// Complete causal regime vector emitted per bar for C05 `[32..40]`, C09 routing, and `m0015`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RegimeVector {
    /// Posterior Macro state probabilities (sum to `1.0 ± 1e-6`).
    pub macro_probs: [f64; MACRO_REGIME_COUNT],
    /// Posterior Intraday state probabilities (sum to `1.0 ± 1e-6`).
    pub intraday_probs: [f64; INTRADAY_REGIME_COUNT],
    /// Hysteresis-confirmed active Macro state.
    pub active_macro: MacroRegime,
    /// Hysteresis-confirmed active Intraday state.
    pub active_intraday: IntradayRegime,
    /// Adams-MacKay BOCPD `P(r_t <= 2)` shock probability.
    pub changepoint_prob: f64,
    /// True iff `changepoint_prob >= 0.85` bypassed dwell to de-risk.
    pub shock_bypass_active: bool,
    /// True iff Mahalanobis distance exceeded `4.5σ` capping weight `<= 0.25x`.
    pub unknown_tail_flag: bool,
    /// Maximum portfolio weight cap implied by unknown-tail guard (`0.25` when flagged, else `1.0`).
    pub tail_weight_cap: f64,
}

impl RegimeVector {
    /// Project into the exact 8-float C05 `[32..40]` feature slice:
    /// `[macro_probs[0..6], changepoint_prob, unknown_tail_flag ? 1.0 : 0.0]`.
    #[must_use]
    pub fn to_state_slots(&self) -> [f32; 8] {
        [
            self.macro_probs[0] as f32,
            self.macro_probs[1] as f32,
            self.macro_probs[2] as f32,
            self.macro_probs[3] as f32,
            self.macro_probs[4] as f32,
            self.macro_probs[5] as f32,
            self.changepoint_prob as f32,
            if self.unknown_tail_flag { 1.0 } else { 0.0 },
        ]
    }
}
