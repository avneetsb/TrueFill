#![forbid(unsafe_code)]
//! TrueFill Medallion lakehouse (Bronze/Silver/Gold Parquet + DataFusion).

use arrow as _;
use datafusion as _;
use half as _;
use parquet as _;
use thiserror as _;
use tokio as _;
use zstd as _;

/// Returns the canonical crate identifier.
#[must_use]
pub const fn crate_name() -> &'static str {
    "tf-lakehouse"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crate_identity_matches() {
        assert_eq!(crate_name(), "tf-lakehouse");
    }
}
