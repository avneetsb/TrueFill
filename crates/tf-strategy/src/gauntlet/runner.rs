//! Sequential fail-fast 6-stage Anti-Overfitting Gauntlet Runner (`tf-p3-f4-t5`).
//!
//! Aborts immediately on the first failed stage, mapping verbatim onto search registry's 9-variant
//! [`FailReason`], PIT checks, search registry `global_n`, and
//! single-shot holdout token consumption.

use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, Paise};
use tf_ledger::registry::claim::FailReason;
use uuid::Uuid;

use crate::features::DiscoveryError;
use crate::gauntlet::cpcv::{GauntletTrade, annualized_sharpe, evaluate_cpcv};
use crate::gauntlet::dsr_pbo::{evaluate_dsr_and_pbo, sample_skew_kurtosis};
use crate::gauntlet::plateau::evaluate_parameter_plateau;
use crate::gauntlet::stress::{
    evaluate_black76_shocks, evaluate_cost_stress_2x, evaluate_real_only_split,
    evaluate_single_shot_holdout, max_drawdown_from_returns,
};
use crate::gauntlet::wfo::evaluate_wfo;
use crate::payoff::DiscoveryCapitalSpec;

/// Minimum OOS trade count required in Stage 1 (`discovery.gauntlet.min_oos_trades`).
pub const MIN_OOS_TRADES: usize = 100;

/// Verdict matching `m0014` `gauntlet_reports.verdict`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum GauntletVerdict {
    /// Cleared all 6 gauntlet stages + single-shot holdout -> emit `tf.strategy.candidate.passed`.
    Pass,
    /// Rejected at one of Stages 1–6 with an exact Search Registry [`FailReason`].
    Fail,
}

/// Complete inputs supplied to [`run_six_stage_gauntlet`].
#[derive(Clone, Debug)]
pub struct GauntletEvalInput<'a> {
    /// Candidate strategy UUID.
    pub strategy_id: Uuid,
    /// Canonical `32 B` data pipeline dataset snapshot hash.
    pub dataset_snapshot_hash: [u8; 32],
    /// Monotonic `cumulative_unique_trials_n` (`None` fails closed).
    pub registry_global_n: Option<u64>,
    /// Cross-trial annualized Sharpe standard deviation for DSR (default `0.40`).
    pub std_trials_ann: f64,
    /// Chronological development trades (first `80%` window).
    pub dev_trades: &'a [GauntletTrade],
    /// Sealed final `20%` holdout trades.
    pub holdout_trades: &'a [GauntletTrade],
    /// Total development bars spanning `dev_trades`.
    pub total_dev_bars: usize,
    /// WFO train window length in bars.
    pub wfo_train_bars: usize,
    /// WFO test window length in bars.
    pub wfo_test_bars: usize,
    /// OOS relative ranks `omega_c in (0, 1)` across the `15` CPCV paths for PBO.
    pub cpcv_oos_relative_ranks: [f64; 15],
    /// Base numeric strategy parameters for Stage-5a plateau stability.
    pub base_params: &'a [f64],
    /// Extra per-trade decimal cost hurdle applied in Stage-5b `2×` stress.
    pub extra_2x_cost_return: f64,
    /// Simulated order-to-trade ratio (`<= 35.0`).
    pub simulated_otr: f64,
    /// Policy engine maximum allowed drawdown fraction (e.g. `0.12`).
    pub policy_max_dd: f64,
    /// Tail exposure fraction fed into Stage-6b `100` Black-76 shock paths.
    pub tail_exposure_ratio: f64,
    /// True if payoff is defined-risk / wing-hedged.
    pub is_hedged_defined_risk: bool,
    /// Target segment-locked broker (`Dhan`, `Zerodha`, `Fyers`).
    pub broker_id: BrokerId,
    /// 1-lot SPAN + exposure margin in exact paise.
    pub min_lot_margin_paise: Paise,
    /// Historical 1-lot max drawdown in exact paise.
    pub max_dd_1_lot_paise: Paise,
    /// Deterministic PRNG seed for Stage-5a Latin hypercube & Stage-6b Black-76 shocks.
    pub seed: u64,
}

/// Persisted report matching `m0014` `gauntlet_reports` schema.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GauntletReport {
    /// Report UUID.
    pub report_id: Uuid,
    /// Candidate strategy UUID.
    pub strategy_id: Uuid,
    /// Dataset snapshot hash (`32 B`).
    pub dataset_snapshot_hash: [u8; 32],
    /// Search registry monotonic `cumulative_unique_trials_n` used in DSR.
    pub cumulative_unique_trials_n: u64,
    /// Development OOS trade count.
    pub oos_trade_count: usize,
    /// Stage-2 CPCV median Sharpe.
    pub cpcv_median_sharpe: f64,
    /// Stage-2 positive CPCV paths (`0..=15`).
    pub cpcv_positive_paths: u8,
    /// Stage-3 WFO efficiency.
    pub wfo_efficiency: f64,
    /// Stage-4 Deflated Sharpe Ratio.
    pub dsr: f64,
    /// Stage-4 Probability of Backtest Overfitting.
    pub pbo: f64,
    /// Stage-5a parameter plateau retention.
    pub plateau_retention: f64,
    /// Stage-5b `2×` cost/latency stress Sharpe.
    pub stress_2x_sharpe: f64,
    /// Stage-6a real-only Sharpe.
    pub real_only_sharpe: f64,
    /// Stage-6b worst Black-76 shock drawdown.
    pub synth_shock_max_dd: f64,
    /// Stage-6c single-shot holdout Sharpe (`None` if rejected prior to Stage 6c).
    pub holdout_sharpe: Option<f64>,
    /// Mandatory capital specification (`Some` iff `verdict == Pass`).
    pub capital_spec: Option<DiscoveryCapitalSpec>,
    /// Final pass/fail verdict.
    pub verdict: GauntletVerdict,
    /// Exact search registry 9-variant fail reason (`None` iff `Pass`).
    pub fail_reason: Option<FailReason>,
    /// Detailed failure sub-code (e.g. `SYNTHETIC_BIAS_DETECTED`, `SHOCK_TAIL_BREACH`, `WFO_EFFICIENCY_LOW`).
    pub fail_detail: Option<String>,
    /// NATS event subject emitted on pass (`Some("tf.strategy.candidate.passed")`).
    pub emitted_event_subject: Option<&'static str>,
}

/// Execute the full fail-fast 6-stage Anti-Overfitting Gauntlet.
pub fn run_six_stage_gauntlet<P, H>(
    input: &GauntletEvalInput<'_>,
    plateau_eval_fn: P,
    consume_holdout_token: H,
) -> Result<GauntletReport, DiscoveryError>
where
    P: FnMut(&[f64]) -> f64,
    H: FnOnce() -> Result<(), DiscoveryError>,
{
    // PIT verification across every input trade before any statistics!
    for t in input.dev_trades.iter().chain(input.holdout_trades.iter()) {
        if t.as_of_ts_ns > t.decision_ts_ns {
            return Err(DiscoveryError::PitViolation {
                available_at_ts_ns: t.as_of_ts_ns,
                event_ts_ns: t.decision_ts_ns,
            });
        }
    }

    // fail-closed check for search registry global_n
    let global_n = match input.registry_global_n {
        Some(n) if n >= 1 => n,
        _ => return Err(DiscoveryError::RegistryUnavailable),
    };

    let id_bytes: [u8; 16] = blake3::hash(input.strategy_id.as_bytes()).as_bytes()[..16]
        .try_into()
        .unwrap_or([0u8; 16]);
    let report_id = Uuid::from_bytes(id_bytes);
    let mut report = GauntletReport {
        report_id,
        strategy_id: input.strategy_id,
        dataset_snapshot_hash: input.dataset_snapshot_hash,
        cumulative_unique_trials_n: global_n,
        oos_trade_count: input.dev_trades.len(),
        cpcv_median_sharpe: 0.0,
        cpcv_positive_paths: 0,
        wfo_efficiency: 0.0,
        dsr: 0.0,
        pbo: 1.0,
        plateau_retention: 0.0,
        stress_2x_sharpe: 0.0,
        real_only_sharpe: 0.0,
        synth_shock_max_dd: 0.0,
        holdout_sharpe: None,
        capital_spec: None,
        verdict: GauntletVerdict::Fail,
        fail_reason: None,
        fail_detail: None,
        emitted_event_subject: None,
    };

    // Stage 1: Fast Filter & Policy Engine Feasibility (min_oos_trades >= 100, raw expectancy > 0, max_dd <= policy)
    if input.dev_trades.len() < MIN_OOS_TRADES {
        report.fail_reason = Some(FailReason::LowTradeCount);
        report.fail_detail = Some(format!(
            "OOS_TRADES_LT_{MIN_OOS_TRADES}:{}",
            input.dev_trades.len()
        ));
        return Ok(report);
    }
    let dev_returns: Vec<f64> = input.dev_trades.iter().map(|t| t.net_return).collect();
    let mean_ret = dev_returns.iter().sum::<f64>() / (dev_returns.len() as f64);
    if mean_ret <= 0.0 {
        report.fail_reason = Some(FailReason::NegativeAlpha);
        report.fail_detail = Some("NON_POSITIVE_RAW_EXPECTANCY".to_string());
        return Ok(report);
    }
    let dev_dd = max_drawdown_from_returns(&dev_returns);
    if dev_dd > input.policy_max_dd {
        report.fail_reason = Some(FailReason::ExcessDrawdown);
        report.fail_detail = Some(format!("DEV_MAX_DD_EXCEEDS_POLICY:{dev_dd:.4}"));
        return Ok(report);
    }

    // Stage 2: CPCV (N=6, k=2 -> 15 paths, purge + 1% embargo)
    let cpcv = evaluate_cpcv(input.dev_trades, input.total_dev_bars);
    report.cpcv_median_sharpe = cpcv.median_sharpe;
    report.cpcv_positive_paths = cpcv.positive_paths as u8;
    if !cpcv.passed {
        report.fail_reason = Some(FailReason::FailedCpcv);
        report.fail_detail = Some(format!(
            "CPCV_FAILED:med={:.3},pos={}/15",
            cpcv.median_sharpe, cpcv.positive_paths
        ));
        return Ok(report);
    }

    // Stage 3: WFO (180d train / 60d test, WFE >= 0.50)
    let wfo = evaluate_wfo(
        input.dev_trades,
        input.total_dev_bars,
        input.wfo_train_bars,
        input.wfo_test_bars,
    );
    report.wfo_efficiency = wfo.wfo_efficiency;
    if !wfo.passed {
        report.fail_reason = Some(FailReason::FailedCpcv);
        report.fail_detail = Some(format!("WFO_EFFICIENCY_LOW:{:.3}", wfo.wfo_efficiency));
        return Ok(report);
    }

    // Stage 4: Multiple-Testing Correction (DSR(N) >= 0.95 & PBO <= 0.10)
    let overall_sr = annualized_sharpe(&dev_returns);
    let (skew, kurt) = sample_skew_kurtosis(&dev_returns);
    let dsr_pbo = evaluate_dsr_and_pbo(
        overall_sr,
        dev_returns.len(),
        skew,
        kurt,
        input.std_trials_ann,
        Some(global_n),
        &input.cpcv_oos_relative_ranks,
    )?;
    report.dsr = dsr_pbo.dsr;
    report.pbo = dsr_pbo.pbo;
    if !dsr_pbo.passed {
        report.fail_reason = Some(FailReason::FailedDsrOrPbo);
        report.fail_detail = Some(format!(
            "DSR_PBO_FAILED:dsr={:.4},pbo={:.4},N={global_n}",
            dsr_pbo.dsr, dsr_pbo.pbo
        ));
        return Ok(report);
    }

    // Stage 5a: Parameter Plateau (±10%/±20% + 20 LHC draws >= 70%)
    let plateau =
        evaluate_parameter_plateau(input.base_params, overall_sr, input.seed, plateau_eval_fn);
    report.plateau_retention = plateau.plateau_retention;
    if !plateau.passed {
        report.fail_reason = Some(FailReason::FragileParamCliff);
        report.fail_detail = Some(format!(
            "PLATEAU_RETENTION_LOW:{:.3}",
            plateau.plateau_retention
        ));
        return Ok(report);
    }

    // Stage 5b: 2x Budget 2026 cost + latency stress
    let stress_2x = evaluate_cost_stress_2x(
        input.dev_trades,
        input.extra_2x_cost_return,
        input.simulated_otr,
    );
    report.stress_2x_sharpe = stress_2x.stress_2x_sharpe;
    if !stress_2x.passed {
        report.fail_reason = Some(FailReason::KilledBySlippageFees);
        report.fail_detail = Some(format!(
            "STRESS_2X_FAILED:sr={:.3},pnl={}p,otr={:.1}",
            stress_2x.stress_2x_sharpe, stress_2x.net_pnl_2x_paise, stress_2x.simulated_otr
        ));
        return Ok(report);
    }

    // Stage 6a: Real-Only Provenance Split (rejects BACKFILL_SYNTH / FULL_SYNTH exploits)
    let real_split = evaluate_real_only_split(input.dev_trades);
    report.real_only_sharpe = real_split.real_only_sharpe;
    if !real_split.passed {
        report.fail_reason = Some(FailReason::SyntheticShockFail);
        report.fail_detail = Some(format!(
            "SYNTHETIC_BIAS_DETECTED:real_sr={:.3},real_cnt={}",
            real_split.real_only_sharpe, real_split.real_trade_count
        ));
        return Ok(report);
    }

    // Stage 6b: 100 unseen Black-76 stress shocks
    let shocks = evaluate_black76_shocks(
        input.tail_exposure_ratio,
        input.is_hedged_defined_risk,
        input.policy_max_dd,
        input.seed,
    );
    report.synth_shock_max_dd = shocks.worst_shock_dd;
    if !shocks.passed {
        report.fail_reason = Some(FailReason::SyntheticShockFail);
        report.fail_detail = Some(format!(
            "SHOCK_TAIL_BREACH:dd={:.4},cap={:.4}",
            shocks.worst_shock_dd, shocks.allowed_dd_cap
        ));
        return Ok(report);
    }

    // Stage 6c: Atomic Single-Shot Holdout Evaluation + StrategyCapitalSpec
    let holdout = evaluate_single_shot_holdout(
        input.holdout_trades,
        input.policy_max_dd,
        input.broker_id,
        input.min_lot_margin_paise,
        input.max_dd_1_lot_paise,
        consume_holdout_token,
    )?;
    report.holdout_sharpe = Some(holdout.holdout_sharpe);
    if !holdout.passed {
        if holdout.holdout_max_dd > input.policy_max_dd {
            report.fail_reason = Some(FailReason::ExcessDrawdown);
            report.fail_detail = Some(format!("HOLDOUT_DD_BREACH:{:.4}", holdout.holdout_max_dd));
        } else {
            report.fail_reason = Some(FailReason::NegativeAlpha);
            report.fail_detail = Some(format!("HOLDOUT_SHARPE_LOW:{:.3}", holdout.holdout_sharpe));
        }
        return Ok(report);
    }

    report.verdict = GauntletVerdict::Pass;
    report.capital_spec = holdout.capital_spec;
    report.emitted_event_subject = Some("tf.strategy.candidate.passed");
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use tf_core::Provenance;

    fn make_trades(count: usize, ret_base: f64, provenance: Provenance) -> Vec<GauntletTrade> {
        (0..count)
            .map(|i| {
                let jitter = if i % 3 == 0 {
                    -0.0005
                } else if i % 2 == 0 {
                    0.0006
                } else {
                    0.0002
                };
                let net = ret_base + jitter;
                GauntletTrade {
                    entry_bar: i * 4,
                    exit_bar: i * 4 + 2,
                    decision_ts_ns: 1_767_000_000_000 + (i as i64) * 60_000,
                    as_of_ts_ns: 1_767_000_000_000 + (i as i64) * 60_000 - 1_000,
                    net_return: net,
                    gross_return: net + 0.0002,
                    net_pnl_paise: (net * 10_000_000.0) as i64,
                    provenance,
                }
            })
            .collect()
    }

    #[test]
    fn six_stage_gauntlet_passes_genuine_edge_consumes_holdout_once_and_emits_capital_spec() {
        let dev = make_trades(600, 0.0014, Provenance::HistReal);
        let hold = make_trades(150, 0.0012, Provenance::LiveReal);
        let params = [14.0, 30.0, 0.25];
        let ranks = [0.80; 15];
        let touches = Cell::new(0u32);

        let inp = GauntletEvalInput {
            strategy_id: Uuid::from_bytes([0x44; 16]),
            dataset_snapshot_hash: [0x22; 32],
            registry_global_n: Some(1_000),
            std_trials_ann: 0.40,
            dev_trades: &dev,
            holdout_trades: &hold,
            total_dev_bars: 2_400,
            wfo_train_bars: 720,
            wfo_test_bars: 240,
            cpcv_oos_relative_ranks: ranks,
            base_params: &params,
            extra_2x_cost_return: 0.0002,
            simulated_otr: 12.0,
            policy_max_dd: 0.12,
            tail_exposure_ratio: 0.10,
            is_hedged_defined_risk: true,
            broker_id: BrokerId::Dhan,
            min_lot_margin_paise: Paise(5_500_000),
            max_dd_1_lot_paise: Paise(1_200_000),
            seed: 20_261_230,
        };

        let dev_sr = annualized_sharpe(&dev.iter().map(|t| t.net_return).collect::<Vec<_>>());
        let rep = run_six_stage_gauntlet(
            &inp,
            |_| dev_sr * 0.88,
            || {
                if touches.get() >= 1 {
                    return Err(DiscoveryError::HoldoutBudgetExhausted);
                }
                touches.set(touches.get() + 1);
                Ok(())
            },
        );
        assert!(rep.is_ok());
        if let Ok(r) = rep {
            assert_eq!(r.verdict, GauntletVerdict::Pass, "fail={:?}", r.fail_detail);
            assert_eq!(
                r.emitted_event_subject,
                Some("tf.strategy.candidate.passed")
            );
            assert!(r.capital_spec.is_some());
            assert_eq!(touches.get(), 1);
        }

        // Second attempt exhausts single-shot holdout token!
        let second = run_six_stage_gauntlet(
            &inp,
            |_| dev_sr * 0.88,
            || {
                if touches.get() >= 1 {
                    return Err(DiscoveryError::HoldoutBudgetExhausted);
                }
                touches.set(touches.get() + 1);
                Ok(())
            },
        );
        assert_eq!(second, Err(DiscoveryError::HoldoutBudgetExhausted));
    }
}
