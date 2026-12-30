#![forbid(unsafe_code)]
//! TrueFill pure-Rust FlatTreeNode GBDT inference, Candle CQL/IQL, and drift guards.

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-ml"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identity_matches() {
        assert_eq!(crate_name(), "tf-ml");
    }
}
