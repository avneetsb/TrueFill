#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f3-t2`: Verify 6+4 Student-t forward HMM probabilities sum to `1.0 ± 1e-6`,
//! `20σ` gap numerical stability, `EVENT_EXPIRY` prior boost, `4.5σ` unknown-tail guard,
//! `PRE-C06-03` stochasticity/PD checks, and `PRE-C06-05` `>= 0.15` hysteresis deadband.

use tf_regime::RegimeError;
use tf_regime::hmm_forward::{
    ForwardStudentTHmm, STUDENT_T_DF, StudentTEmission, UNKNOWN_TAIL_WEIGHT_CAP,
    default_intraday_hmm, default_macro_hmm,
};
use tf_regime::hysteresis::{HysteresisConfig, RegimeHysteresisState};
use tf_regime::taxonomy::{
    CALENDAR_FLAG_EVENT_EXPIRY, INTRADAY_REGIME_COUNT, IntradayRegime, MACRO_REGIME_COUNT,
    MacroRegime, RegimeVector,
};

#[test]
fn hmm_forward_pre_c06_03_20sigma_stability_and_hysteresis_pre_c06_05() {
    // 1. PRE-C06-03 rejects non-stochastic transition matrix
    let bad_a = [[0.5, 0.2], [0.5, 0.5]];
    let ok_em = vec![
        StudentTEmission {
            mean: vec![0.0],
            cov: vec![1.0],
            df: STUDENT_T_DF,
        },
        StudentTEmission {
            mean: vec![1.0],
            cov: vec![1.0],
            df: STUDENT_T_DF,
        },
    ];
    assert!(matches!(
        ForwardStudentTHmm::new(bad_a, [0.5, 0.5], &ok_em, None),
        Err(RegimeError::InvalidModel(_))
    ));

    // PRE-C06-03 rejects non-PD covariance
    let bad_cov = vec![
        StudentTEmission {
            mean: vec![0.0, 0.0],
            cov: vec![1.0, 2.0, 2.0, 1.0], // det = -3 < 0
            df: STUDENT_T_DF,
        },
        StudentTEmission {
            mean: vec![1.0, 1.0],
            cov: vec![1.0, 0.0, 0.0, 1.0],
            df: STUDENT_T_DF,
        },
    ];
    assert!(matches!(
        ForwardStudentTHmm::new([[0.9, 0.1], [0.1, 0.9]], [0.5, 0.5], &bad_cov, None),
        Err(RegimeError::InvalidModel(_))
    ));

    // 2. PRE-C06-05 rejects deadband < 0.15
    assert!(matches!(
        HysteresisConfig::new(0.60, 0.50, 900, 0.85),
        Err(RegimeError::InvalidHysteresis(_))
    ));

    // 3. 20σ shock gap does not underflow or NaN, sums to 1.0 ± 1e-6, triggers unknown_tail_flag
    let mut macro_hmm = default_macro_hmm().unwrap();
    let mut intra_hmm = default_intraday_hmm().unwrap();
    let m_out = macro_hmm.step(&[-20.0, 20.0, -20.0], 0).unwrap();
    let m_sum: f64 = m_out.probs.iter().sum();
    assert!((m_sum - 1.0).abs() <= 1e-6);
    assert!(m_out.probs.iter().all(|p| p.is_finite() && *p >= 0.0));
    assert!(m_out.unknown_tail_flag);

    // 4. EVENT_EXPIRY calendar flag boosts EventExpiry probability relative to unflagged step
    let mut m_plain = default_macro_hmm().unwrap();
    let mut m_event = default_macro_hmm().unwrap();
    let p_plain = m_plain.step(&[0.1, 1.4, 0.1], 0).unwrap();
    let p_event = m_event
        .step(&[0.1, 1.4, 0.1], CALENDAR_FLAG_EVENT_EXPIRY)
        .unwrap();
    assert!(
        p_event.probs[MacroRegime::EventExpiry as usize]
            > p_plain.probs[MacroRegime::EventExpiry as usize]
    );

    // 5. Intraday HMM + hysteresis respects dwell and 0.70/0.45 thresholds
    let i_out = intra_hmm.step(&[1.2, 0.3, 1.4], 0).unwrap();
    let i_sum: f64 = i_out.probs.iter().sum();
    assert!((i_sum - 1.0).abs() <= 1e-6);

    let ranks = [1, 1, 2, 4];
    let mut hyst = RegimeHysteresisState::<INTRADAY_REGIME_COUNT>::new(
        HysteresisConfig::intraday_default(),
        IntradayRegime::CalmBalanced as usize,
        1_000,
        ranks,
        IntradayRegime::FlashShock as usize,
    )
    .unwrap();
    // Before 900s dwell elapses, normal transition is suppressed
    assert!(
        hyst.update(1_500, &[0.10, 0.85, 0.03, 0.02], 0.10, false)
            .is_none()
    );
    // After 900s dwell elapses, transition commits
    let tr = hyst
        .update(2_000, &[0.10, 0.85, 0.03, 0.02], 0.10, false)
        .unwrap();
    assert_eq!(tr.to_idx, IntradayRegime::DirectionalDrive as usize);
    assert!(!tr.bocpd_bypass);

    // 6. RegimeVector::to_state_slots projects cleanly into C05 [32..40]
    let rv = RegimeVector {
        macro_probs: m_out.probs,
        intraday_probs: i_out.probs,
        active_macro: MacroRegime::CrisisCrash,
        active_intraday: IntradayRegime::DirectionalDrive,
        changepoint_prob: 0.42,
        shock_bypass_active: false,
        unknown_tail_flag: true,
        tail_weight_cap: UNKNOWN_TAIL_WEIGHT_CAP,
    };
    let slots = rv.to_state_slots();
    assert_eq!(slots.len(), 8);
    assert_eq!(MACRO_REGIME_COUNT, 6);
    assert!((slots[6] - 0.42).abs() < 1e-6);
    assert_eq!(slots[7], 1.0);
}
