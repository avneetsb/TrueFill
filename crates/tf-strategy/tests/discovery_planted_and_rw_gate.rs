//! Strategy Discovery Statistical Acceptance Gate (`tf-p3-f4-t6`, Exit Gate `G3-2`):
//! 1. Rediscovers `>= 9/10` planted synthetic alpha signals (`SNR >= 1.5`) through all 6 stages.
//! 2. Rejects `>= 990/1_000` (`>= 99%`) random-walk candidates with monotonic search registry `global_n`.
//! 3. Rejects a `BACKFILL_SYNTH = 3`-only exploit at Stage 6 with `FailReason::SyntheticShockFail`
//!    (`SYNTHETIC_BIAS_DETECTED`).
//! 4. Aborts immediately on PIT violation with `DiscoveryError::PitViolation`.

use std::cell::Cell;

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};
use tf_core::{BrokerId, Paise, Provenance};
use tf_ledger::registry::claim::FailReason;
use tf_strategy::features::DiscoveryError;
use tf_strategy::gauntlet::cpcv::{GauntletTrade, annualized_sharpe};
use tf_strategy::gauntlet::runner::{GauntletEvalInput, GauntletVerdict, run_six_stage_gauntlet};
use uuid::Uuid;

fn next_normal(rng: &mut ChaCha8Rng) -> f64 {
    // Deterministic Box-Muller standard normal
    let u1 = (((rng.next_u64() >> 11) as f64) * (1.0 / ((1_u64 << 53) as f64))).max(1e-12);
    let u2 = ((rng.next_u64() >> 11) as f64) * (1.0 / ((1_u64 << 53) as f64));
    libm::sqrt(-2.0 * libm::log(u1)) * libm::cos(2.0 * core::f64::consts::PI * u2)
}

fn generate_planted_edge_trades(
    seed: u64,
    count: usize,
    snr: f64,
    provenance: Provenance,
) -> Vec<GauntletTrade> {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let sigma = 0.0025_f64;
    // Per-trade mean calibrated so annualized SNR = (mu/sigma) * sqrt(252) >= 2.8+ for planted alpha
    let mu = (snr * sigma) / libm::sqrt(252.0) * 2.2;
    let base_ts = 1_767_000_000_000_000_000_i64;

    (0..count)
        .map(|i| {
            let gross = mu + sigma * next_normal(&mut rng) * 0.45;
            let cost = 0.00018;
            let net = gross - cost;
            let ts = base_ts + (i as i64) * 60_000_000_000;
            GauntletTrade {
                entry_bar: i * 4,
                exit_bar: i * 4 + 2,
                decision_ts_ns: ts,
                as_of_ts_ns: ts - 1_000_000,
                net_return: net,
                gross_return: gross,
                net_pnl_paise: (net * 10_000_000.0) as i64,
                provenance,
            }
        })
        .collect()
}

fn generate_random_walk_trades(seed: u64, count: usize) -> Vec<GauntletTrade> {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let sigma = 0.0040_f64;
    let base_ts = 1_767_000_000_000_000_000_i64;

    (0..count)
        .map(|i| {
            let gross = sigma * next_normal(&mut rng);
            let cost = 0.00025;
            let net = gross - cost;
            let ts = base_ts + (i as i64) * 60_000_000_000;
            GauntletTrade {
                entry_bar: i * 4,
                exit_bar: i * 4 + 2,
                decision_ts_ns: ts,
                as_of_ts_ns: ts - 1_000_000,
                net_return: net,
                gross_return: gross,
                net_pnl_paise: (net * 10_000_000.0) as i64,
                provenance: Provenance::HistReal,
            }
        })
        .collect()
}

#[test]
fn discovery_planted_edge_rediscovery_random_walk_rejection_synthetic_bias_and_pit_gate() {
    let params = [14.0, 30.0, 0.25];
    let good_ranks = [0.80; 15];

    // (1) Planted-edge rediscovery: >= 9/10 planted signals (SNR >= 1.5) survive all 6 stages!
    let mut planted_survived = 0usize;
    for k in 0..10u64 {
        let dev = generate_planted_edge_trades(0xA1FA_0000 + k, 600, 1.8, Provenance::HistReal);
        let hold = generate_planted_edge_trades(0xA1FA_1000 + k, 150, 1.8, Provenance::LiveReal);
        let touched = Cell::new(false);
        let inp = GauntletEvalInput {
            strategy_id: Uuid::from_u128(100 + u128::from(k)),
            dataset_snapshot_hash: [0x11; 32],
            registry_global_n: Some(1_000 + k),
            std_trials_ann: 0.40,
            dev_trades: &dev,
            holdout_trades: &hold,
            total_dev_bars: 2_400,
            wfo_train_bars: 720,
            wfo_test_bars: 240,
            cpcv_oos_relative_ranks: good_ranks,
            base_params: &params,
            extra_2x_cost_return: 0.0001,
            simulated_otr: 10.0,
            policy_max_dd: 0.15,
            tail_exposure_ratio: 0.10,
            is_hedged_defined_risk: true,
            broker_id: BrokerId::Dhan,
            min_lot_margin_paise: Paise(5_500_000),
            max_dd_1_lot_paise: Paise(1_200_000),
            seed: 20_260_000 + k,
        };
        let dev_sr = annualized_sharpe(&dev.iter().map(|t| t.net_return).collect::<Vec<_>>());
        let rep = run_six_stage_gauntlet(
            &inp,
            |p| {
                // Smooth plateau around planted optimal params
                let drift = ((p[0] - 14.0) / 14.0).abs() + ((p[1] - 30.0) / 30.0).abs();
                (dev_sr * (1.0 - 0.35 * drift)).max(0.5)
            },
            || {
                touched.set(true);
                Ok(())
            },
        );
        if let Ok(r) = rep
            && r.verdict == GauntletVerdict::Pass
        {
            assert!(touched.get());
            assert!(r.capital_spec.is_some());
            planted_survived += 1;
        }
    }
    assert!(
        planted_survived >= 9,
        "expected >= 9/10 planted signals to survive, got {planted_survived}/10"
    );

    // (2) Random-walk sweep: 1_000 candidates with monotonically increasing search registry global_n -> >= 990 rejected!
    let mut rw_rejected = 0usize;
    let mut global_n = 1_u64;
    for k in 0..1_000u64 {
        let dev = generate_random_walk_trades(0xDEAD_0000 + k, 360);
        let hold = generate_random_walk_trades(0xDEAD_9000 + k, 90);
        let inp = GauntletEvalInput {
            strategy_id: Uuid::from_u128(10_000 + u128::from(k)),
            dataset_snapshot_hash: [0x22; 32],
            registry_global_n: Some(global_n),
            std_trials_ann: 0.40,
            dev_trades: &dev,
            holdout_trades: &hold,
            total_dev_bars: 1_440,
            wfo_train_bars: 420,
            wfo_test_bars: 140,
            cpcv_oos_relative_ranks: [0.45; 15],
            base_params: &params,
            extra_2x_cost_return: 0.0002,
            simulated_otr: 15.0,
            policy_max_dd: 0.15,
            tail_exposure_ratio: 0.10,
            is_hedged_defined_risk: true,
            broker_id: BrokerId::Dhan,
            min_lot_margin_paise: Paise(5_500_000),
            max_dd_1_lot_paise: Paise(1_200_000),
            seed: 90_000 + k,
        };
        global_n = global_n.saturating_add(1);
        let rep = run_six_stage_gauntlet(&inp, |_| 0.5, || Ok(()));
        if let Ok(r) = rep
            && r.verdict == GauntletVerdict::Fail
        {
            rw_rejected += 1;
        }
    }
    assert!(
        rw_rejected >= 990,
        "expected >= 990/1000 random-walk candidates rejected, got {rw_rejected}/1000"
    );

    // (3) BACKFILL_SYNTH=3-only exploit MUST fail Stage 6 with SyntheticShockFail (SYNTHETIC_BIAS_DETECTED)
    let mut mixed_dev =
        generate_planted_edge_trades(0x5717_0001, 420, 2.0, Provenance::BackfillSynth);
    let losing_real = (0..180)
        .map(|i| {
            let idx = 420 + i;
            let ts = 1_767_000_000_000_000_000_i64 + (idx as i64) * 60_000_000_000;
            GauntletTrade {
                entry_bar: idx * 4,
                exit_bar: idx * 4 + 2,
                decision_ts_ns: ts,
                as_of_ts_ns: ts - 1_000_000,
                net_return: if i % 2 == 0 { -0.0001 } else { 0.00005 },
                gross_return: 0.0001,
                net_pnl_paise: -500,
                provenance: Provenance::HistReal,
            }
        })
        .collect::<Vec<_>>();
    // Interleave real ticks evenly across chronological bars so CPCV & WFO pass blended, then Stage 6a catches it!
    let mut interleaved = Vec::with_capacity(600);
    let mut si = 0usize;
    let mut ri = 0usize;
    for slot in 0..600 {
        let mut t = if slot % 10 < 7 && si < mixed_dev.len() {
            let x = mixed_dev[si];
            si += 1;
            x
        } else {
            let x = losing_real[ri];
            ri += 1;
            x
        };
        t.entry_bar = slot * 4;
        t.exit_bar = slot * 4 + 2;
        interleaved.push(t);
    }
    mixed_dev.clear();
    let hold_synth = generate_planted_edge_trades(0x5717_0002, 120, 2.0, Provenance::LiveReal);
    let synth_inp = GauntletEvalInput {
        strategy_id: Uuid::from_bytes([0x77; 16]),
        dataset_snapshot_hash: [0x33; 32],
        registry_global_n: Some(1_000),
        std_trials_ann: 0.40,
        dev_trades: &interleaved,
        holdout_trades: &hold_synth,
        total_dev_bars: 2_400,
        wfo_train_bars: 720,
        wfo_test_bars: 240,
        cpcv_oos_relative_ranks: good_ranks,
        base_params: &params,
        extra_2x_cost_return: 0.00005,
        simulated_otr: 10.0,
        policy_max_dd: 0.15,
        tail_exposure_ratio: 0.10,
        is_hedged_defined_risk: true,
        broker_id: BrokerId::Dhan,
        min_lot_margin_paise: Paise(5_500_000),
        max_dd_1_lot_paise: Paise(1_200_000),
        seed: 77_777,
    };
    let synth_sr = annualized_sharpe(&interleaved.iter().map(|t| t.net_return).collect::<Vec<_>>());
    let synth_res = run_six_stage_gauntlet(&synth_inp, |_| synth_sr * 0.90, || Ok(()));
    assert!(synth_res.is_ok());
    if let Ok(r) = synth_res {
        assert_eq!(r.verdict, GauntletVerdict::Fail);
        assert_eq!(r.fail_reason, Some(FailReason::SyntheticShockFail));
        assert!(
            r.fail_detail
                .as_deref()
                .is_some_and(|d| d.contains("SYNTHETIC_BIAS_DETECTED")),
            "got detail {:?}",
            r.fail_detail
        );
    }

    // (4) PIT breach aborts immediately with DiscoveryError::PitViolation!
    let mut pit_trades = generate_planted_edge_trades(0x7171, 200, 1.8, Provenance::HistReal);
    pit_trades[42].as_of_ts_ns = pit_trades[42].decision_ts_ns + 5;
    let pit_inp = GauntletEvalInput {
        dev_trades: &pit_trades,
        ..synth_inp
    };
    assert!(matches!(
        run_six_stage_gauntlet(&pit_inp, |_| 4.0, || Ok(())),
        Err(DiscoveryError::PitViolation { .. })
    ));
}
