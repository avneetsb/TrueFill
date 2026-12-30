#![forbid(unsafe_code)]
//! TrueFill segment-locked Indian broker adapters (Dhan, Zerodha, Fyers).

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-brokers"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identity_matches() {
        assert_eq!(crate_name(), "tf-brokers");
    }
}
