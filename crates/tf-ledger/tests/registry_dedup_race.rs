//! Phase 3 Exit Gate G3-4 (`RACE-10`, `tf-p3-f3-t6`): 16-Thread Parallel Deduplication Race,
//! Anti-Reset `check_violation`, 180-Day Zombie Retirement Cooldown, Single-Shot Holdout Guard,
//! and 500-Trial 7D Coverage Matrix Verification.
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::print_stdout
)]

use std::sync::Arc;

use chrono::Utc;
use tf_ledger::registry::canonicalize::{CmpOp, DEFAULT_GRID_STEP, RegistryAst, canonicalize_ast};
use tf_ledger::registry::claim::{
    ClaimOutcome, ClaimTrialRequest, CoverageDimensions, FailReason, FinalizeTrialRequest,
    InMemoryRegistryStore, RegistryError, RegistryStore, TrialVerdict,
};
use tf_ledger::registry::counters::CounterError;
use tf_ledger::registry::coverage::{CellStatus, compute_coverage_matrix};
use tf_ledger::registry::deadzone::{ZOMBIE_COOLDOWN_DAYS, stamp_retired_zombie_with_cache};
use tf_ledger::registry::fingerprint::{CompositeFingerprintInput, compute_composite_fingerprint};
use tokio::sync::Barrier;

fn ind(name: &str, window: u32, param: f64) -> RegistryAst {
    RegistryAst::Indicator {
        name: name.to_string(),
        window,
        param,
    }
}

fn base_dims(fam: &str, tf: i32) -> CoverageDimensions {
    CoverageDimensions {
        underlying: "NIFTY".to_string(),
        timeframe_sec: tf,
        strategy_family: fam.to_string(),
        feature_set_id: "F7_CAUSAL".to_string(),
        ml_model_family: "GBDT_V1".to_string(),
        regime_profile_id: "HMM_3STATE".to_string(),
        pos_mgmt_family: "HOUSE_MONEY".to_string(),
    }
}

#[tokio::test]
async fn registry_sixteen_thread_parallel_dedup_race_anti_reset_zombie_and_500_trial_coverage() {
    let store = Arc::new(InMemoryRegistryStore::new());
    let barrier = Arc::new(Barrier::new(16));
    let now = Utc::now();

    // 1. Spawn 16 concurrent tasks behind tokio::sync::Barrier submitting algebraically equivalent
    //    shuffled ASTs (`A && B` vs `B && !!A` with metadata wrappers & swapped comparisons).
    let mut handles = Vec::with_capacity(16);
    for worker_idx in 0..16_usize {
        let store_c = Arc::clone(&store);
        let barrier_c = Arc::clone(&barrier);
        handles.push(tokio::spawn(async move {
            let cond_a = RegistryAst::Cmp {
                op: CmpOp::Lt,
                lhs: Box::new(ind("rsi", 14, 0.0)),
                rhs: Box::new(RegistryAst::ConstF64(30.0)),
            };
            let cond_b = if worker_idx % 2 == 0 {
                RegistryAst::Cmp {
                    op: CmpOp::Gt,
                    lhs: Box::new(ind("EMA", 20, -0.0)),
                    rhs: Box::new(RegistryAst::ConstF64(24_500.0)),
                }
            } else {
                RegistryAst::Not(Box::new(RegistryAst::Not(Box::new(RegistryAst::Cmp {
                    op: CmpOp::Lt,
                    lhs: Box::new(RegistryAst::ConstF64(24_500.0)),
                    rhs: Box::new(ind("ema", 20, 0.0)),
                }))))
            };
            let ast = if worker_idx % 2 == 0 {
                RegistryAst::And(vec![cond_a, cond_b])
            } else {
                RegistryAst::Meta {
                    tag: format!("worker-{worker_idx}"),
                    inner: Box::new(RegistryAst::And(vec![cond_b, cond_a])),
                }
            };

            let canon = canonicalize_ast(ast, DEFAULT_GRID_STEP).expect("canonicalize");
            let fp = compute_composite_fingerprint(&CompositeFingerprintInput {
                canonical_ast_hash: canon.canonical_ast_hash,
                normalized_params_cbor: canon.canonical_cbor.clone(),
                ml_spec_hash: [0x11; 32],
                regime_spec_hash: [0x22; 32],
                pos_mgmt_hash: [0x33; 32],
                rms_fee_spec_hash: [0x44; 32],
                dataset_snapshot_hash: [0x55; 32],
                rules_snapshot_hash: [0x66; 32],
                kernel_version: "0.1.0".to_string(),
            })
            .expect("fingerprint");

            barrier_c.wait().await;
            store_c
                .claim_trial(
                    ClaimTrialRequest {
                        fingerprint: fp,
                        canonical_ast_hash: canon.canonical_ast_hash,
                        ast_skeleton_hash: canon.ast_skeleton_hash,
                        universe_key: "NIFTY_FNO".to_string(),
                        dataset_family: "SILVER_L5".to_string(),
                        dataset_snapshot_hash: [0x55; 32],
                        rules_snapshot_hash: [0x66; 32],
                        kernel_version: "0.1.0".to_string(),
                        dims: base_dims("MEAN_REV", 300),
                        params_json: serde_json::json!({"rsi": 30.0, "ema": 24500.0}),
                        lease_owner: format!("worker-{worker_idx}"),
                    },
                    now,
                )
                .await
                .expect("claim_trial")
        }));
    }

    let mut claimed_new_id = None;
    let mut dup_in_flight = 0_usize;
    for h in handles {
        match h.await.expect("join") {
            ClaimOutcome::ClaimedNew { trial_id } => {
                assert!(
                    claimed_new_id.is_none(),
                    "strictly 1 worker must win ClaimedNew"
                );
                claimed_new_id = Some(trial_id);
            }
            ClaimOutcome::DuplicateInFlight { .. } => dup_in_flight += 1,
            other => panic!("unexpected 16-thread race outcome: {other:?}"),
        }
    }
    let winning_trial_id = claimed_new_id.expect("one winner");
    assert_eq!(
        dup_in_flight, 15,
        "15 workers must observe DuplicateInFlight"
    );

    // 2. Finalize winning trial -> assert cumulative_unique_trials_n == 1.
    let _ = store
        .finalize_trial(
            FinalizeTrialRequest {
                trial_id: winning_trial_id,
                verdict: TrialVerdict::Passed,
                fail_reason: None,
                dsr_score: Some(0.96),
                oos_sharpe: Some(2.35),
                max_dd_bps: Some(280),
                trade_count: Some(125),
                metrics_json: serde_json::json!({"pbo": 0.06}),
            },
            now,
        )
        .await
        .expect("finalize");
    let counters = store.list_counters().await.expect("counters");
    assert_eq!(counters[0].cumulative_unique_trials_n, 1);

    // 3. Counter decrement & DELETE MUST be rejected with AntiResetViolation (check_violation).
    assert!(matches!(
        store
            .attempt_update_counter("NIFTY_FNO", "SILVER_L5", 0)
            .await,
        Err(RegistryError::Counter(CounterError::AntiResetViolation(_)))
    ));
    assert!(matches!(
        store.attempt_delete_counter("NIFTY_FNO", "SILVER_L5").await,
        Err(RegistryError::Counter(CounterError::AntiResetViolation(_)))
    ));

    // 4. Stamp RETIRED_WITH_REASON (180d) -> re-submission returns BlockedZombieRetired, and
    //    second touch_holdout() returns HoldoutBudgetExhausted!
    let _ = stamp_retired_zombie_with_cache(
        store.as_ref(),
        None,
        winning_trial_id,
        "DECAY_ZOMBIE_TEST",
        ZOMBIE_COOLDOWN_DAYS,
        now,
    )
    .await
    .expect("zombie stamp");
    let winner_row = store
        .get_trial(winning_trial_id)
        .await
        .expect("get")
        .expect("exists");
    let resubmit = store
        .claim_trial(
            ClaimTrialRequest {
                fingerprint: [0xFE; 32],
                canonical_ast_hash: winner_row.canonical_ast_hash,
                ast_skeleton_hash: winner_row.ast_skeleton_hash,
                universe_key: "NIFTY_FNO".to_string(),
                dataset_family: "SILVER_L5".to_string(),
                dataset_snapshot_hash: [0x55; 32],
                rules_snapshot_hash: [0x66; 32],
                kernel_version: "0.1.0".to_string(),
                dims: base_dims("MEAN_REV", 300),
                params_json: serde_json::json!({}),
                lease_owner: "zombie-challenger".to_string(),
            },
            now,
        )
        .await
        .expect("resubmit");
    assert!(matches!(
        resubmit,
        ClaimOutcome::BlockedZombieRetired { .. }
    ));

    store
        .touch_holdout("NIFTY_FNO", "SILVER_L5", "MEAN_REV", [0x55; 32], now)
        .await
        .expect("first holdout touch");
    assert!(matches!(
        store
            .touch_holdout("NIFTY_FNO", "SILVER_L5", "MEAN_REV", [0x55; 32], now)
            .await,
        Err(RegistryError::Counter(
            CounterError::HoldoutBudgetExhausted { .. }
        ))
    ));

    // 5. Seed 500 trials across 7 dimensions and verify all 5 CellStatus values appear!
    let cov_store = InMemoryRegistryStore::new();
    for i in 0..500_u32 {
        let bucket = i % 4;
        let (fam, tf, verdict, fail_reason) = match bucket {
            0 => ("EXPLORING_FAM", 60, TrialVerdict::InFlight, None),
            1 => (
                "DEAD_FAM",
                300,
                TrialVerdict::Failed,
                Some(FailReason::KilledBySlippageFees),
            ),
            2 => ("WINNER_FAM", 900, TrialVerdict::Passed, None),
            _ => (
                "RETIRED_FAM",
                1_800,
                TrialVerdict::RetiredWithReason,
                Some(FailReason::RetiredWithReason),
            ),
        };
        let fp = *blake3::hash(&i.to_le_bytes()).as_bytes();
        let ast = *blake3::hash(&(i + 10_000).to_le_bytes()).as_bytes();
        let ClaimOutcome::ClaimedNew { trial_id } = cov_store
            .claim_trial(
                ClaimTrialRequest {
                    fingerprint: fp,
                    canonical_ast_hash: ast,
                    ast_skeleton_hash: ast,
                    universe_key: "NIFTY_FNO".to_string(),
                    dataset_family: "SILVER_L5".to_string(),
                    dataset_snapshot_hash: [0x55; 32],
                    rules_snapshot_hash: [0x66; 32],
                    kernel_version: "0.1.0".to_string(),
                    dims: base_dims(fam, tf),
                    params_json: serde_json::json!({"k": i}),
                    lease_owner: "seeder".to_string(),
                },
                now,
            )
            .await
            .expect("seed claim")
        else {
            panic!("expected ClaimedNew for unique trial {i}");
        };
        if verdict != TrialVerdict::InFlight {
            let _ = cov_store
                .finalize_trial(
                    FinalizeTrialRequest {
                        trial_id,
                        verdict,
                        fail_reason,
                        dsr_score: Some(if verdict == TrialVerdict::Passed {
                            0.95
                        } else {
                            0.2
                        }),
                        oos_sharpe: Some(if verdict == TrialVerdict::Passed {
                            2.0
                        } else {
                            -0.4
                        }),
                        max_dd_bps: Some(350),
                        trade_count: Some(80),
                        metrics_json: serde_json::json!({}),
                    },
                    now,
                )
                .await
                .expect("seed finalize");
        }
    }

    let seeded_trials = cov_store.list_trials().await.expect("list seeded");
    assert_eq!(seeded_trials.len(), 500);
    let planned_unexplored = vec![base_dims("UNEXPLORED_FAM", 3_600)];
    let matrix = compute_coverage_matrix(&seeded_trials, &planned_unexplored);

    let statuses: Vec<CellStatus> = matrix.cells.iter().map(|c| c.cell_status).collect();
    assert!(statuses.contains(&CellStatus::Unexplored));
    assert!(statuses.contains(&CellStatus::Exploring));
    assert!(statuses.contains(&CellStatus::ExhaustedDead));
    assert!(statuses.contains(&CellStatus::WinnerFound));
    assert!(statuses.contains(&CellStatus::RetiredOnly));
    println!(
        "REGISTRY_RACE10_OK: 16-thread 1/15 dedup, global_n=1, anti-reset=check_violation, zombie=blocked, holdout=single-shot, 500-trial 5/5 CellStatus verified"
    );
}
