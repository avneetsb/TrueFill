#![forbid(unsafe_code)]
//! TrueFill Indian ITR FIFO, Section 112A, ICAI turnover, Advance Tax, Multi-Entity PAN,
//! offline AIS/TIS JSON reconciliation, and signed 8-file CA export pack (`ARCH-09` float-free).

use blake3 as _;
use tf_core as _;
use tf_rules as _;

/// Quarterly Advance Tax (`Sec 208`), `Sec 234B`/`234C` interest, and Tax-Loss Harvesting radar (`tf-p4-f7-t2`).
pub mod advance_tax;
/// Offline ITD AIS/TIS JSON + dividend reconciliation helper (`tf-p4-f10-t9`).
pub mod ais_tis_recon;
/// Speculative/Non-Speculative Business Income, Sec 36(1)(xv) STT, ICAI turnover & Sec 44AB alerts (`tf-p4-f7-t2`).
pub mod business;
/// Multi-entity / Family PAN partitioning with masked PAN hashes & OpenBao refs (`tf-p4-f10-t8`).
pub mod entity_partition;
/// FY lock guard (`ERR_TAX_UNRESOLVED_DIFFS`) and SHA-256 + Ed25519 signed 8-file CA ZIP exporter (`tf-p4-f7-t3`).
pub mod export;
/// `LiveFillOnly` newtype, cross-broker `(pan_entity_id, isin)` FIFO matcher & corporate actions (`tf-p4-f6-t2`, `tf-p4-f6-t4`).
pub mod fifo;
/// Pre/post `2024-07-23` Union Budget STCG/LTCG splitter and Section 112A grandfathering (`tf-p4-f6-t3`).
pub mod grandfather_112a;
/// Exact `i128` banker's rounding, tranche conservation, and `Asia/Kolkata` FY boundary arithmetic (`tf-p4-f6-t4`).
pub mod math;
/// Parameterized PostgreSQL 17 repository backing tax tables (`m0019` + hardening).
pub mod pg_store;
/// Normalized broker tradebook CSV importer (`<= 50 MiB`), SHA-256 dedup & `> ₹1.00` diff detection (`tf-p4-f6-t5`).
pub mod reconcile;
/// Statutory 4-yr/8-yr loss set-off & carry-forward matrix with `Sec 139(1)` guard (`tf-p4-f7-t2`).
pub mod setoff;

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
