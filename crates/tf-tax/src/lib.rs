#![forbid(unsafe_code)]
//! TrueFill Indian ITR FIFO, Section 112A, ICAI turnover, and CA export pack.

use csv as _;
use rust_xlsxwriter as _;
use zip as _;

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-tax"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identity_matches() {
        assert_eq!(crate_name(), "tf-tax");
    }
}
