#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f5-t3`: `1_000`-fill proptest verifying Zero-Overlap Broker Migration guarantees
//! `used(Old) + cap(New) <= C_global` with `0` excess paise across arbitrary interleaved fills,
//! rejects, and hash-mismatch checks.

use proptest::prelude::*;
use tf_core::{BrokerId, Paise};
use tf_governance::cert::ArtifactHashes;
use tf_governance::lifecycle::DeploymentStage;
use tf_governance::migration::{MigrationError, ZeroOverlapMigration};
use uuid::Uuid;

fn sample_hashes(byte: u8) -> ArtifactHashes {
    ArtifactHashes {
        strategy_ir_hash: [byte; 32],
        ml_model_hash: [byte.wrapping_add(1); 32],
        position_mgmt_hash: [byte.wrapping_add(2); 32],
        kernel_version_hash: [byte.wrapping_add(3); 32],
    }
}

#[test]
fn migration_rejects_mismatched_hashes_and_starts_new_cap_at_zero() {
    let err = ZeroOverlapMigration::start(
        Uuid::from_bytes([1; 16]),
        Uuid::from_bytes([2; 16]),
        BrokerId::Dhan,
        "DHAN-01",
        sample_hashes(0x11),
        BrokerId::Fyers,
        "FYERS-01",
        sample_hashes(0x22),
        Paise(100_000_000),
        Paise(80_000_000),
        DeploymentStage::FullLive,
    );
    assert_eq!(err, Err(MigrationError::ArtifactHashMismatch));

    let mut mig = ZeroOverlapMigration::start(
        Uuid::from_bytes([1; 16]),
        Uuid::from_bytes([2; 16]),
        BrokerId::Dhan,
        "DHAN-01",
        sample_hashes(0x11),
        BrokerId::Fyers,
        "FYERS-01",
        sample_hashes(0x11),
        Paise(100_000_000),
        Paise(80_000_000),
        DeploymentStage::FullLive,
    )
    .unwrap();
    assert_eq!(mig.new_cap_paise, Paise(0));
    assert_eq!(mig.old_stage, DeploymentStage::DrainOnly);
    assert!(!mig.try_open_on_new_broker(1));
    assert!(mig.holds_zero_overlap_invariant());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]
    #[test]
    fn interleaved_1000_fill_migration_never_exceeds_c_global(
        c_global in 100_000_i64..500_000_000,
        init_frac_bps in 0_i64..=10_000,
        ops in prop::collection::vec((0_u8..3, 1_i64..5_000_000), 1..1_000),
    ) {
        let initial_old = ((i128::from(c_global) * i128::from(init_frac_bps)) / 10_000) as i64;
        let mut mig = ZeroOverlapMigration::start(
            Uuid::from_bytes([1; 16]),
            Uuid::from_bytes([2; 16]),
            BrokerId::Dhan,
            "DHAN-01",
            sample_hashes(0xAA),
            BrokerId::Zerodha,
            "ZERODHA-01",
            sample_hashes(0xAA),
            Paise(c_global),
            Paise(initial_old),
            DeploymentStage::ScaledLive,
        ).unwrap();

        prop_assert!(mig.holds_zero_overlap_invariant());
        for (kind, amt) in ops {
            match kind {
                0 => {
                    let _ = mig.on_old_broker_verified_exit(amt);
                }
                1 => {
                    let _ = mig.try_open_on_new_broker(amt);
                }
                _ => {
                    mig.on_new_broker_exit(amt);
                }
            }
            prop_assert!(
                mig.holds_zero_overlap_invariant(),
                "zero-overlap violated: old_used={} new_cap={} new_used={} c_global={}",
                mig.old_used_paise.0, mig.new_cap_paise.0, mig.new_used_paise.0, mig.c_global_paise.0
            );
        }
    }
}
