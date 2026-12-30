#![forbid(unsafe_code)]
//! TrueFill Indian RMS, SPAN 16-scenario margin, collateral, and statutory charges.

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-rms"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identity_matches() {
        assert_eq!(crate_name(), "tf-rms");
    }
}
