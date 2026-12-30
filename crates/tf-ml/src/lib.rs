#![forbid(unsafe_code)]
//! TrueFill pure-Rust FlatTreeNode GBDT inference, Candle CQL/IQL, and drift guards.

use candle_core as _;
use candle_nn as _;
use forust_ml as _;
use ndarray as _;
use rand_chacha as _;
use serde as _;
use serde_json as _;
use thiserror as _;

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-ml"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identity_matches() {
        assert_eq!(crate_name(), "tf-ml");
    }
}
