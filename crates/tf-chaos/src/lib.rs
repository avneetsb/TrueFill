#![forbid(unsafe_code)]
//! TrueFill test-only loopback chaos drills and mock broker harness.

use wiremock as _;

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-chaos"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identity_matches() {
        assert_eq!(crate_name(), "tf-chaos");
    }
}
