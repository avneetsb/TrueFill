#![forbid(unsafe_code)]
//! TrueFill Medallion lakehouse (Bronze/Silver/Gold Parquet + DataFusion).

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
