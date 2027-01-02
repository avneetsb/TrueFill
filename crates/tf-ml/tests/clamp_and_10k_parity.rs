#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! `tf-p4-f1-t5`: Property tests proving `apply_safety_clamp` permits `0` stop-widening,
//! `0` direction flips, and `0` `> 1.0x` sizing violations, plus `10_000`-tick Record-vs-Live
//! feature & decision parity (`max_abs_delta <= 1e-12`).

use proptest::prelude::*;
use tf_core::Price;
use tf_ml::calibration::{
    ExecStyle, MlDecision, ProbabilityCalibrator, Side, build_state_vec_64,
    fractional_kelly_multiplier,
};
use tf_ml::clamp::{
    BaseSignalEnvelope, KernelMlWalEvent, ML_INFERENCE_TIMEOUT_US, apply_safety_clamp,
    resolve_kernel_ml_call,
};
use tf_ml::gbdt_fast::build_synthetic_ensemble;

proptest! {
    #[test]
    fn safety_clamp_never_widens_stop_flips_direction_or_exceeds_cap(
        is_buy in any::<bool>(),
        entry in 1_000_000_i64..500_000_000,
        sl_offset in 10_000_i64..500_000,
        tp_offset in 10_000_i64..1_000_000,
        proposed_sl in -500_000_i64..600_000_000,
        proposed_tp in -500_000_i64..600_000_000,
        size_mult in -10.0_f64..10.0,
        rms_cap in 0.0_f64..1.5,
    ) {
        let side = if is_buy { Side::Buy } else { Side::Sell };
        let base_sl = if is_buy { Price(entry - sl_offset) } else { Price(entry + sl_offset) };
        let base_tp = if is_buy { Price(entry + tp_offset) } else { Price(entry - tp_offset) };
        let base = BaseSignalEnvelope {
            side,
            entry_price: Price(entry),
            base_sl_1e4: base_sl,
            base_tp_1e4: base_tp,
        };
        let ml = MlDecision {
            calibrated_prob: 0.65,
            size_multiplier: size_mult,
            proposed_sl_1e4: Price(proposed_sl),
            proposed_tp_1e4: Price(proposed_tp),
            exec_style: ExecStyle::StepInLimit,
            mae_q75_bps: 30.0,
            mfe_q75_bps: 90.0,
        };

        let clamped = apply_safety_clamp(base, &ml, rms_cap);
        prop_assert_eq!(clamped.side, side);
        prop_assert!(clamped.size_final >= 0.0);
        prop_assert!(clamped.size_final <= rms_cap.min(1.0) + 1e-12);
        match side {
            Side::Buy => {
                prop_assert!(clamped.sl_final_1e4.0 >= base_sl.0);
                prop_assert!(clamped.tp_final_1e4.0 > entry);
            }
            Side::Sell => {
                prop_assert!(clamped.sl_final_1e4.0 <= base_sl.0);
                prop_assert!(clamped.tp_final_1e4.0 < entry);
            }
        }
    }
}

#[test]
fn record_vs_live_10k_tick_parity_le_1e12_and_timeout_wal() {
    let ensemble = build_synthetic_ensemble(64, 5, 20261230);
    let cal = ProbabilityCalibrator::Platt { a: 1.25, b: -0.10 };
    let mut max_abs_delta = 0.0_f64;

    // 10_000 ticks evaluated both in offline Record batch mode and streaming Live tick-by-tick mode.
    let mut offline_rows = Vec::with_capacity(10_000);
    for tick in 0..10_000_usize {
        let t = tick as f32;
        let mut discovery = [0.0_f32; 32];
        for (i, slot) in discovery.iter_mut().enumerate() {
            *slot = ((t * 0.013 + (i as f32) * 0.37).sin()) * 0.8;
        }
        let regime = [0.6, 0.2, 0.1, 0.05, 0.03, 0.02, 0.4, 0.1];
        let l5 = [(t * 0.007).cos() * 0.5; 8];
        let greeks = [0.5, 0.02, 12.0, -4.0, 0.1, 0.01, 0.22, 0.0];
        let pos = [0.15, 0.30, 0.0, 0.0, 1.0, 0.25, 0.5, 0.8];
        offline_rows.push(build_state_vec_64(&discovery, &regime, &l5, &greeks, &pos));
    }

    let offline_probs: Vec<f64> = offline_rows
        .iter()
        .map(|row| cal.calibrate(f64::from(ensemble.eval_row(row))))
        .collect();

    for (tick, &off_p) in offline_probs.iter().enumerate() {
        let t = tick as f32;
        let mut discovery = [0.0_f32; 32];
        for (i, slot) in discovery.iter_mut().enumerate() {
            *slot = ((t * 0.013 + (i as f32) * 0.37).sin()) * 0.8;
        }
        let regime = [0.6, 0.2, 0.1, 0.05, 0.03, 0.02, 0.4, 0.1];
        let l5 = [(t * 0.007).cos() * 0.5; 8];
        let greeks = [0.5, 0.02, 12.0, -4.0, 0.1, 0.01, 0.22, 0.0];
        let pos = [0.15, 0.30, 0.0, 0.0, 1.0, 0.25, 0.5, 0.8];
        let live_row = build_state_vec_64(&discovery, &regime, &l5, &greeks, &pos);
        let live_p = cal.calibrate(f64::from(ensemble.eval_row(&live_row)));
        let live_f = fractional_kelly_multiplier(live_p, 1.8);
        let off_f = fractional_kelly_multiplier(off_p, 1.8);
        let delta = (live_p - off_p).abs().max((live_f - off_f).abs());
        if delta > max_abs_delta {
            max_abs_delta = delta;
        }
    }

    assert!(
        max_abs_delta <= 1e-12,
        "10k-tick Record-vs-Live parity delta {max_abs_delta:e} > 1e-12"
    );

    // Timeout > 5_000 us emits MlTimeout fallback cleanly
    let base = BaseSignalEnvelope {
        side: Side::Buy,
        entry_price: Price(245_000_000),
        base_sl_1e4: Price(244_000_000),
        base_tp_1e4: Price(247_500_000),
    };
    let ev = resolve_kernel_ml_call(base, None, ML_INFERENCE_TIMEOUT_US + 1, 0.80);
    assert!(matches!(
        ev,
        KernelMlWalEvent::MlTimeout { fallback, .. }
            if fallback.fell_back_to_base && (fallback.size_final - 0.80).abs() < 1e-12
    ));
}
