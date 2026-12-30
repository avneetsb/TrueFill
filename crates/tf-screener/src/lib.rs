#![forbid(unsafe_code)]
//! TrueFill C22 autonomous dynamic universe screener (`#![forbid(unsafe_code)]`).
//!
//! Uses strictly pure-integer scoring fields (no binary floating-point types)
//! and consumes lakehouse/rules inputs independently of C14 `tf_ledger::registry`.

/// Subscription priority tier assigned by C22 dynamic screening.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum UniverseTier {
    /// Elite full L5 depth stream (capped at 12 underlyings: 4 Dhan, 5 Zerodha, 3 Fyers).
    TierAFullL5 = 1,
    /// Runner-up 1-second L1 stream (capped at 30 underlyings).
    TierB1sL1 = 2,
    /// Broad market 1-minute bar stream.
    TierC1mBars = 3,
}

/// Hard-coded maximum Tier-A elite L5 underlyings per C22 specification.
pub const MAX_TIER_A_UNDERLYINGS: usize = 12;

/// Hard-coded maximum Tier-B 1s L1 runner-up underlyings per C22 specification.
pub const MAX_TIER_B_UNDERLYINGS: usize = 30;

/// Pure-integer score entry for a single screened underlying (`score_bps` in `0..=10_000`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
