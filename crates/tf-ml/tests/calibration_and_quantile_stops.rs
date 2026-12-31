#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f1-t4`: Verify `build_state_vec_64`, Isotonic/Platt `PRE-C05-04` monotonicity,
//! fractional Kelly `[0.0, 1.0]`, quantile MAE/MFE stops, adaptive trail `<= 0.65`, and `ExecStyle`.

use proptest::prelude::*;
use tf_core::Price;
use tf_ml::MlError;
use tf_ml::calibration::{
    ExecStyle, ISOTONIC_MIN_VAL_SAMPLES, MAX_TRAIL_TIGHTEN_FACTOR, ProbabilityCalibrator, Side,
    apply_bps_stop_tp, build_state_vec_64, compute_adaptive_trailing_stop_bps,
    compute_quantile_stop_targets_bps, fractional_kelly_multiplier, select_exec_style,
};

#[test]
fn state_vec_layout_calibration_pre_c05_04_and_exec_style() {
    let mut c04 = [1.0_f32; 32];
    c04[0] = f32::NAN;
    let c06 = [2.0_f32; 8];
    let l5 = [3.0_f32; 8];
    let greeks = [4.0_f32; 8];
    let pos = [5.0_f32; 8];
    let v = build_state_vec_64(&c04, &c06, &l5, &greeks, &pos);
    assert_eq!(v[0], 0.0); // NaN sanitized
    assert_eq!(v[1], 1.0);
    assert_eq!(v[32], 2.0);
    assert_eq!(v[40], 3.0);
    assert_eq!(v[48], 4.0);
    assert_eq!(v[56], 5.0);

    // PRE-C05-04 rejects unsorted / non-monotone knots
    let unsorted = ProbabilityCalibrator::Isotonic {
        x_knots: vec![0.1, 0.5, 0.4],
        y_knots: vec![0.2, 0.5, 0.8],
    };
    assert!(matches!(
        unsorted.validate(),
        Err(MlError::InvalidCalibration(_))
    ));
    let decreasing_y = ProbabilityCalibrator::Isotonic {
        x_knots: vec![0.1, 0.5, 0.9],
        y_knots: vec![0.3, 0.7, 0.6],
    };
    assert!(matches!(
        decreasing_y.validate(),
        Err(MlError::InvalidCalibration(_))
    ));

    // OOF fit switches automatically between Platt (< 1000) and Isotonic (>= 1000)
    let small_scores: Vec<f64> = (0..200).map(|i| (i as f64 - 100.0) / 50.0).collect();
    let small_labels: Vec<f64> = small_scores
        .iter()
        .map(|&s| if s > 0.0 { 1.0 } else { 0.0 })
        .collect();
    let platt = ProbabilityCalibrator::fit_oof(&small_scores, &small_labels).unwrap();
    assert!(matches!(platt, ProbabilityCalibrator::Platt { .. }));
    assert!(platt.calibrate(2.0) > platt.calibrate(-2.0));

    let large_scores: Vec<f64> = (0..ISOTONIC_MIN_VAL_SAMPLES)
        .map(|i| (i as f64) / 1000.0)
        .collect();
    let large_labels: Vec<f64> = large_scores
        .iter()
        .map(|&s| if s >= 0.5 { 1.0 } else { 0.0 })
        .collect();
    let iso = ProbabilityCalibrator::fit_oof(&large_scores, &large_labels).unwrap();
    assert!(matches!(iso, ProbabilityCalibrator::Isotonic { .. }));
    assert!(iso.calibrate(0.9) >= iso.calibrate(0.1));

    // 3-way ExecStyle selector
    assert_eq!(
        select_exec_style(4.0, 0.8, 0.85),
        ExecStyle::AggressiveCross
    );
    assert_eq!(select_exec_style(12.0, 0.1, 0.30), ExecStyle::PassiveTouch);
    assert_eq!(select_exec_style(5.0, 0.2, 0.55), ExecStyle::StepInLimit);

    let (sl, tp) = apply_bps_stop_tp(Price(250_000_000), Side::Buy, 50.0, 120.0);
    assert!(sl.0 < 250_000_000 && tp.0 > 250_000_000);
}

proptest! {
    #[test]
    fn kelly_and_quantile_stops_stay_within_hard_bounds(
        p in -1.0_f64..2.0,
        b in -5.0_f64..20.0,
        base_sl in 10.0_f64..500.0,
        base_tp in 20.0_f64..1000.0,
        mae75 in 0.0_f64..800.0,
        mae90 in 0.0_f64..900.0,
        mfe75 in 0.0_f64..1200.0,
        mfe90 in 0.0_f64..1500.0,
        gain in -100.0_f64..2000.0,
        adverse in -0.5_f64..1.5,
    ) {
        let f = fractional_kelly_multiplier(p, b);
        prop_assert!((0.0..=1.0).contains(&f));

        let (sl_ml, tp_ml) = compute_quantile_stop_targets_bps(base_sl, base_tp, mae75, mae90, mfe75, mfe90);
        prop_assert!(sl_ml <= base_sl + 1e-9);
        prop_assert!(sl_ml >= 1.0 - 1e-9);
        prop_assert!(tp_ml >= 0.5 * base_tp - 1e-9);
        prop_assert!(tp_ml <= 1.5 * base_tp + 1e-9);

        let (trail, tighten) = compute_adaptive_trailing_stop_bps(base_sl, gain, mfe75, adverse);
        prop_assert!((0.0..=MAX_TRAIL_TIGHTEN_FACTOR + 1e-12).contains(&tighten));
        prop_assert!(trail >= base_sl * (1.0 - MAX_TRAIL_TIGHTEN_FACTOR) - 1e-9);
    }
}
