#![forbid(unsafe_code)]
//! TrueFill C07 Position Management Engine (`ARCH-01` pure deterministic, `ADR-C07-03` checked
//! `i128 -> Paise(i64)` accounting):
//! - Deterministic RFC 8949 CBOR `PositionMgmtSpec` hashing (`spec.rs`)
//! - Zero-alloc `SmallVec` `ManagedPosition` & C08-tagged adjustments (`state.rs`)
//! - Exact House-Money integer pyramiding (`locked_risk_paise <= 1.0R`) & anti-martingale guard (`pyramid.rs`)
//! - 3-stage R-multiple scale-out runners, breakeven trailing stop & 1-lot collapse guard (`scale_out.rs`)
//! - Indian F&O expiry (`T-4` stock / `T-1` index `14:00 IST`), untested/tested rolls & 1-paise Free-Trade spread (`options_roll.rs`)
//! - Whalley-Wilmott cost-scaled Delta-Gamma `2.5×` deadband hedger (`hedge.rs`).

/// Cost-scaled Whalley-Wilmott `2.5×` Delta-Gamma deadband hedger (`tf-p3-f5-t5`).
pub mod hedge;
/// Untested/tested/Indian F&O expiry rolls & 1-paise Free-Trade spread converter (`tf-p3-f5-t4`).
pub mod options_roll;
/// Exact `i128 -> Paise(i64)` House-Money pyramiding & anti-martingale lockout (`tf-p3-f5-t2`).
pub mod pyramid;
/// 3-stage integer-lot scale-out ladder, breakeven stop ratchet & 1-lot collapse guard (`tf-p3-f5-t3`).
pub mod scale_out;
/// Canonical RFC 8949 CBOR + BLAKE3 `PositionMgmtSpec` (`tf-p3-f5-t2`).
pub mod spec;
/// `SmallVec` `ManagedPosition`, `Tranche`, `RegimeDirective`, and `TaggedAdjustment` (`tf-p3-f5-t2`).
pub mod state;

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-position"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identity_matches() {
        assert_eq!(crate_name(), "tf-position");
    }
}
