#![forbid(unsafe_code)]
//! TrueFill pyramiding, scale-out, options roll, and cost-aware hedging.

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
