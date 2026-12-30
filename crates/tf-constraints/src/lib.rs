#![forbid(unsafe_code)]
//! TrueFill user constraints, anti-tilt policy engine, and EffectivePolicyTable.

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-constraints"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identity_matches() {
        assert_eq!(crate_name(), "tf-constraints");
    }
}
