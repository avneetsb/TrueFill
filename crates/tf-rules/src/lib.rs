#![forbid(unsafe_code)]
//! TrueFill bi-temporal Indian market rules, calendars, fees, and tax rules.

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-rules"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identity_matches() {
        assert_eq!(crate_name(), "tf-rules");
    }
}
