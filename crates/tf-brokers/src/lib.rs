#![forbid(unsafe_code)]
//! TrueFill segment-locked Indian broker adapters (Dhan, Zerodha, Fyers).

use flate2 as _;
use prost as _;
use quick_xml as _;
use tokio_tungstenite as _;
use totp_rs as _;
use zip as _;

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
