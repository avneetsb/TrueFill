#![forbid(unsafe_code)]
//! TrueFill lifecycle gates, Ed25519 certs, kill latch, and 7-phase flatten.

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-governance"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identity_matches() {
        assert_eq!(crate_name(), "tf-governance");
    }
}
