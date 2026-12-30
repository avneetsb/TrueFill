#![forbid(unsafe_code)]
//! TrueFill shared causal feature pipeline, typed StrategyIr, and gauntlet.

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-strategy"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identity_matches() {
        assert_eq!(crate_name(), "tf-strategy");
    }
}
