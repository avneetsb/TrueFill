#![forbid(unsafe_code)]
//! TrueFill hardware-agnostic compute facade, `host_probe`, and lock-free SPSC rings.

/// Unknown-hardware single-host auto-detection generating `infra/.env.host-auto`.
pub mod host_probe;

pub use host_probe::{ComputeBackendKind, HostProbeInputs, HostRuntimeProfile};

use arc_swap as _;
use faer as _;
use rayon as _;
use rtrb as _;
use smallvec as _;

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
