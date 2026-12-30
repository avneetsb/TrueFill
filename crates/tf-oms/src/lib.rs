#![forbid(unsafe_code)]
//! TrueFill 11-state OMS FSM, L5 simulator, basket routing, and STP checks.

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-oms"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identity_matches() {
        assert_eq!(crate_name(), "tf-oms");
    }
}
