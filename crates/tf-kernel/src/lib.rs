#![forbid(unsafe_code)]
//! TrueFill unified deterministic execution kernel, WAL, and BLAKE3 state hash.

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-kernel"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identity_matches() {
        assert_eq!(crate_name(), "tf-kernel");
    }
}
