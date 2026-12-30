#![forbid(unsafe_code)]
//! TrueFill Black-76 option pricing, Greeks, IV solver, and SVI smile crate.

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-black76"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identity_matches() {
        assert_eq!(crate_name(), "tf-black76");
    }
}
