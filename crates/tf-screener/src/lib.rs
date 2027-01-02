#![forbid(unsafe_code)]
//! TrueFill autonomous dynamic universe screener (`#![forbid(unsafe_code)]`).
//!
//! Uses strictly pure-integer scoring fields (no binary floating-point types)
//! and consumes lakehouse/rules inputs independently of the research trial registry (`ARCH-13`).

use serde::{Deserialize, Serialize};

/// Three-tier storage-budget allocator with `min_dwell_days = 10` hysteresis & `RACE-20` pinning.
pub mod allocator;
/// Lane 2 daily (`16:45 IST`) & weekly (`18:00 IST` Sunday) screener DAGs + atomic publish.
pub mod dag;
/// Hard disqualifier engine (market rules surveillance bans, margin feasibility, liquidity/spread floors).
pub mod disqualify;
/// Zero-tuning parameterless diagnostic signal probe isolated from trial counters.
pub mod edge_probe;
/// Deterministic 7-factor integer bps composite scorer + BLAKE3 symbol-hash tie-breaker.
pub mod scorer;

/// Subscription priority tier assigned by screener dynamic screening.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[repr(u8)]
pub enum UniverseTier {
    /// Elite full L5 depth stream (capped at 12 underlyings: 4 Dhan, 5 Zerodha, 3 Fyers).
    TierAFullL5 = 1,
    /// Runner-up 1-second L1 stream (capped at 30 underlyings).
    TierB1sL1 = 2,
    /// Broad market 1-minute bar stream.
    TierC1mBars = 3,
}

/// Hard-coded maximum Tier-A elite L5 underlyings per screener specification.
pub const MAX_TIER_A_UNDERLYINGS: usize = 12;

/// Hard-coded maximum Tier-B 1s L1 runner-up underlyings per screener specification.
pub const MAX_TIER_B_UNDERLYINGS: usize = 30;

/// Pure-integer score entry for a single screened underlying (`score_bps` in `0..=10_000`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ScreenerScoreEntry {
    /// Deterministic integer composite score in basis points (`0..=10_000`).
    pub score_bps: u32,
    /// Assigned streaming subscription tier.
    pub tier: UniverseTier,
    /// Whether an open position, certified strategy, or paper-shadow leg pins this symbol.
    pub pinned: bool,
}

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-screener"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screener_tier_caps_and_identity() {
        assert_eq!(crate_name(), "tf-screener");
        assert_eq!(MAX_TIER_A_UNDERLYINGS, 12);
        assert_eq!(MAX_TIER_B_UNDERLYINGS, 30);
        let entry = ScreenerScoreEntry {
            score_bps: 8_750,
            tier: UniverseTier::TierAFullL5,
            pinned: true,
        };
        assert_eq!(entry.score_bps, 8_750);
    }
}
