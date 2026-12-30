#![forbid(unsafe_code)]
//! TrueFill C08 decision ledger and C14 canonical permutation search registry.

/// C14 Canonical Permutation Search Registry (`tf-p3-f3-t2..t6`).
pub mod registry;

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-ledger"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identity_matches() {
        assert_eq!(crate_name(), "tf-ledger");
    }
}
