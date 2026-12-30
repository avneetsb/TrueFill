#![forbid(unsafe_code)]
//! TrueFill causal Student-t HMM, BOCPD, hysteresis, and regime allocator.

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-regime"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identity_matches() {
        assert_eq!(crate_name(), "tf-regime");
    }
}
