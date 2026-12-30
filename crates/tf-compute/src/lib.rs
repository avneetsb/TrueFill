#![forbid(unsafe_code)]
//! TrueFill hardware-agnostic compute facade, host_probe, and lock-free SPSC rings.

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-compute"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identity_matches() {
        assert_eq!(crate_name(), "tf-compute");
    }
}
