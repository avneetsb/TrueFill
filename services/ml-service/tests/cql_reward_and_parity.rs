#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f2-t1`: Verify CQL reward formula alignment with C08, `PRE-C05-05` manifest rejection
//! (`coverage_pct < 98.0%` or `skipped_fraction < 0.05`), and `< 1e-4` Metal-vs-CPU parity.

use ml_service::train::cql_offline_rl::run_cql_training_job;
use tf_ml::cql::{
    RlExitAction, RlTrajectoryManifest, RlTransition, compute_c08_aligned_reward, select_cql_action,
};
use tf_ml::{MlError, NUM_ACTIONS, STATE_DIM};

fn sample_transitions() -> Vec<RlTransition> {
    (0..16_usize)
        .map(|i| {
            let mut s = [0.0_f32; STATE_DIM];
            let mut sn = [0.0_f32; STATE_DIM];
            s[0] = (i as f32) * 0.05;
            sn[0] = s[0] + 0.02;
            RlTransition {
                state: s,
                action: RlExitAction::from_index(i % NUM_ACTIONS).unwrap(),
                net_ret_bps: if i % 2 == 0 { 40.0 } else { -12.0 },
                mae_bps: 10.0,
                regret_bps: if i % 3 == 0 { 8.0 } else { 0.0 },
                next_state: sn,
                done: i % 4 == 3,
            }
        })
        .collect()
}

#[test]
fn cql_reward_pre_c05_05_and_metal_cpu_parity_verified() {
    // Exact C08 reward alignment: 40 - 0.50*10 - 0.25*8 = 33.0
    assert!((compute_c08_aligned_reward(40.0, 10.0, 8.0) - 33.0).abs() < 1e-12);
    // Negative regret clamped at 0
    assert!((compute_c08_aligned_reward(40.0, 10.0, -25.0) - 35.0).abs() < 1e-12);

    // Exit advantage min 0.05R suppresses marginal EarlyExit in favor of Hold
    assert_eq!(
        select_cql_action(&[1.00, 0.50, 0.50, 0.50, 0.50, 1.03]),
        RlExitAction::Hold
    );
    assert_eq!(
        select_cql_action(&[1.00, 0.50, 0.50, 0.50, 0.50, 1.08]),
        RlExitAction::EarlyExit
    );

    let transitions = sample_transitions();

    // PRE-C05-05 rejects < 98.0% coverage
    let low_cov = RlTrajectoryManifest {
        coverage_pct: 97.9,
        skipped_fraction: 0.08,
        transition_count: transitions.len(),
        dataset_snapshot_hash: [0x11_u8; 32],
    };
    assert!(matches!(
        run_cql_training_job(&low_cov, &transitions, 2),
        Err(MlError::PreconditionFailed(_))
    ));

    // PRE-C05-05 rejects < 5.0% skipped fraction
    let low_skip = RlTrajectoryManifest {
        coverage_pct: 99.5,
        skipped_fraction: 0.04,
        transition_count: transitions.len(),
        dataset_snapshot_hash: [0x11_u8; 32],
    };
    assert!(matches!(
        run_cql_training_job(&low_skip, &transitions, 2),
        Err(MlError::PreconditionFailed(_))
    ));

    // Valid manifest trains cleanly with Metal-vs-CPU parity < 1e-4
    let valid = RlTrajectoryManifest {
        coverage_pct: 99.2,
        skipped_fraction: 0.08,
        transition_count: transitions.len(),
        dataset_snapshot_hash: [0x11_u8; 32],
    };
    let (summary, parity_diff) = run_cql_training_job(&valid, &transitions, 3).unwrap();
    assert!(summary.initial_loss.is_finite());
    assert!(summary.final_loss.is_finite());
    assert!(
        parity_diff < 1e-4,
        "expected parity < 1e-4, got {parity_diff}"
    );
}
