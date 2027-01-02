//! Unified 6-Pillar Anti-Overfitting Gauntlet (`tf-p3-f9-t2`):
//! 1. `PIT` rules/data timestamp guard (`as_of_ts_ns <= decision_ts_ns`)
//! 2. `CPCV` with purge + embargo removing label-overlap leakage
//! 3. Rolling `WFO` out-of-sample stability score
//! 4. `DSR` reading strictly monotonic search registry `global_n`
//! 5. `PBO` (CSCV logit distribution) hard-failing at `>= 0.20`
//! 6. `1_000`-resample circular Block-Bootstrap Monte Carlo (`ChaCha8Rng`) preserving
//!    intraday serial autocorrelation and rejecting negative 5th-percentile expectancy or
//!    excessive tail drawdown.

use rand_chacha::ChaCha8Rng;
use rand_chacha::rand_core::{Rng, SeedableRng};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::gauntlet::cpcv::{GauntletTrade, annualized_sharpe, evaluate_cpcv};
use crate::gauntlet::dsr_pbo::{evaluate_dsr_and_pbo, sample_skew_kurtosis};
use crate::gauntlet::stress::max_drawdown_from_returns;
use crate::gauntlet::wfo::evaluate_wfo;

/// Maximum PBO allowed by Pillar 5 (`PBO < 0.20` hard fail at `>= 0.20`).
pub const SIX_PILLAR_MAX_PBO: f64 = 0.20;
/// Exact number of circular Block-Bootstrap resamples executed in Pillar 6 (`1_000`).
pub const BLOCK_BOOTSTRAP_RESAMPLES: usize = 1_000;
/// Default circular block length preserving intraday volatility & loss-streak autocorrelation.
pub const DEFAULT_BLOCK_LEN: usize = 10;

/// Candidate metadata supplied to [`evaluate_six_pillars`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SixPillarCandidate {
    /// Candidate strategy identifier.
    pub strategy_id: Uuid,
    /// Total bar horizon across `trades`.
    pub total_bars: usize,
    /// WFO train bars.
    pub wfo_train_bars: usize,
    /// WFO test bars.
    pub wfo_test_bars: usize,
    /// Cross-trial annualized Sharpe std for DSR (default `0.40`).
    pub std_trials_ann: f64,
    /// CSCV OOS relative ranks `omega_c` across splits.
    pub cscv_oos_ranks: Vec<f64>,
    /// Maximum allowed 95th-percentile Block-Bootstrap tail drawdown (e.g. `0.20`).
    pub max_bootstrap_dd_95: f64,
    /// Circular block length for Block-Bootstrap (`>= 2`).
    pub block_len: usize,
}

/// Which pillar rejected the candidate (when [`SixPillarVerdict::passed`] is `false`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum FailedPillar {
    /// Pillar 1: Point-in-Time look-ahead breach (`as_of_ts_ns > decision_ts_ns`).
    Pit,
    /// Pillar 2: Combinatorial Purged CV failed.
    Cpcv,
    /// Pillar 3: Rolling Walk-Forward efficiency failed.
    Wfo,
    /// Pillar 4: Deflated Sharpe Ratio (with search registry `global_n`) failed or search registry unavailable.
    Dsr,
    /// Pillar 5: CSCV Probability of Backtest Overfitting `>= 0.20`.
    Pbo,
    /// Pillar 6: `1_000`-resample circular Block-Bootstrap failed (`p05 <= 0` or `dd95 > cap`).
    BlockBootstrapMc,
}

/// Complete fail-closed verdict emitted by [`evaluate_six_pillars`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SixPillarVerdict {
    /// True iff ALL 6 pillars passed cleanly.
    pub passed: bool,
    /// First failing pillar (`None` iff `passed`).
    pub failed_pillar: Option<FailedPillar>,
    /// Pillar 2 CPCV median Sharpe.
    pub cpcv_median_sharpe: f64,
    /// Pillar 3 WFO efficiency.
    pub wfo_efficiency: f64,
    /// Pillar 4 Deflated Sharpe Ratio using search registry `global_n`.
    pub dsr: f64,
    /// Pillar 5 CSCV PBO (`< 0.20` required).
    pub pbo: f64,
    /// Pillar 6 circular Block-Bootstrap 5th-percentile mean return (`> 0.0` required).
    pub bootstrap_p05_expectancy: f64,
    /// Pillar 6 circular Block-Bootstrap 95th-percentile max drawdown (`<= cap` required).
    pub bootstrap_p95_max_dd: f64,
    /// Number of Block-Bootstrap resamples executed (`1_000`).
    pub bootstrap_resamples: usize,
}

/// Run `1_000`-resample deterministic circular Block-Bootstrap preserving intraday autocorrelation.
#[must_use]
pub fn circular_block_bootstrap(
    returns: &[f64],
    block_len: usize,
    resamples: usize,
    seed: u64,
) -> (f64, f64) {
    let n = returns.len();
    if n == 0 || resamples == 0 {
        return (0.0, 1.0);
    }
    let blk = block_len.max(1).min(n);
    let mut rng = ChaCha8Rng::seed_from_u64(seed ^ 0xBB10_C001);
    let mut means = Vec::with_capacity(resamples);
    let mut dds = Vec::with_capacity(resamples);
    let mut sample = Vec::with_capacity(n);

    for _ in 0..resamples {
        sample.clear();
        while sample.len() < n {
            let start = (rng.next_u32() as usize) % n;
            for offset in 0..blk {
                if sample.len() == n {
                    break;
                }
                sample.push(returns[(start + offset) % n]);
            }
        }
        let mean = sample.iter().sum::<f64>() / (n as f64);
        let dd = max_drawdown_from_returns(&sample);
        means.push(mean);
        dds.push(dd);
    }

    means.sort_by(f64::total_cmp);
    dds.sort_by(f64::total_cmp);
    let idx_p05 = ((resamples as f64) * 0.05) as usize;
    let idx_p95 = (((resamples as f64) * 0.95) as usize).min(resamples - 1);
    (means[idx_p05], dds[idx_p95])
}

/// Evaluate all 6 anti-overfitting pillars fail-closed (`PIT`, `CPCV`, `WFO`, `DSR`, `PBO < 0.20`,
/// and `1_000`-resample circular Block-Bootstrap Monte Carlo).
#[must_use]
pub fn evaluate_six_pillars(
    candidate: &SixPillarCandidate,
    trades: &[GauntletTrade],
    global_n: u64,
    seed: u64,
) -> SixPillarVerdict {
    let mut verdict = SixPillarVerdict {
        passed: false,
        failed_pillar: None,
        cpcv_median_sharpe: 0.0,
        wfo_efficiency: 0.0,
        dsr: 0.0,
        pbo: 1.0,
        bootstrap_p05_expectancy: 0.0,
        bootstrap_p95_max_dd: 1.0,
        bootstrap_resamples: 0,
    };

    // Pillar 1: Strictly Point-in-Time (`as_of_ts_ns <= decision_ts_ns`)
    if trades.is_empty() || trades.iter().any(|t| t.as_of_ts_ns > t.decision_ts_ns) {
        verdict.failed_pillar = Some(FailedPillar::Pit);
        return verdict;
    }

    // Pillar 2: CPCV with purge + embargo
    let cpcv = evaluate_cpcv(trades, candidate.total_bars);
    verdict.cpcv_median_sharpe = cpcv.median_sharpe;
    if !cpcv.passed {
        verdict.failed_pillar = Some(FailedPillar::Cpcv);
        return verdict;
    }

    // Pillar 3: Rolling WFO stability
    let wfo = evaluate_wfo(
        trades,
        candidate.total_bars,
        candidate.wfo_train_bars,
        candidate.wfo_test_bars,
    );
    verdict.wfo_efficiency = wfo.wfo_efficiency;
    if !wfo.passed {
        verdict.failed_pillar = Some(FailedPillar::Wfo);
        return verdict;
    }

    // Pillars 4 & 5: DSR(global_n) & PBO < 0.20
    let returns: Vec<f64> = trades.iter().map(|t| t.net_return).collect();
    let sr_ann = annualized_sharpe(&returns);
    let (skew, kurt) = sample_skew_kurtosis(&returns);
    let Ok(dsr_pbo) = evaluate_dsr_and_pbo(
        sr_ann,
        returns.len(),
        skew,
        kurt,
        candidate.std_trials_ann,
        (global_n >= 1).then_some(global_n),
        &candidate.cscv_oos_ranks,
    ) else {
        verdict.failed_pillar = Some(FailedPillar::Dsr);
        return verdict;
    };
    verdict.dsr = dsr_pbo.dsr;
    verdict.pbo = dsr_pbo.pbo;
    if dsr_pbo.dsr < 0.95 {
        verdict.failed_pillar = Some(FailedPillar::Dsr);
        return verdict;
    }
    if dsr_pbo.pbo >= SIX_PILLAR_MAX_PBO {
        verdict.failed_pillar = Some(FailedPillar::Pbo);
        return verdict;
    }

    // Pillar 6: 1_000-resample circular Block-Bootstrap Monte Carlo
    let blk = candidate.block_len.max(2);
    let (p05_exp, p95_dd) =
        circular_block_bootstrap(&returns, blk, BLOCK_BOOTSTRAP_RESAMPLES, seed);
    verdict.bootstrap_p05_expectancy = p05_exp;
    verdict.bootstrap_p95_max_dd = p95_dd;
    verdict.bootstrap_resamples = BLOCK_BOOTSTRAP_RESAMPLES;

    if p05_exp <= 0.0 || p95_dd > candidate.max_bootstrap_dd_95 {
        verdict.failed_pillar = Some(FailedPillar::BlockBootstrapMc);
        return verdict;
    }

    verdict.passed = true;
    verdict
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_core::Provenance;

    fn sample_trades(n: usize, mean_ret: f64, pit_leak: bool) -> Vec<GauntletTrade> {
        (0..n)
            .map(|i| {
                let osc = if i % 4 == 0 { -0.0022 } else { 0.0014 };
                let r = mean_ret + osc;
                let decision = 1_767_000_000_000 + (i as i64) * 60_000;
                GauntletTrade {
                    entry_bar: i * 3,
                    exit_bar: i * 3 + 1,
                    decision_ts_ns: decision,
                    as_of_ts_ns: if pit_leak && i == 10 {
                        decision + 1
                    } else {
                        decision - 500
                    },
                    net_return: r,
                    gross_return: r + 0.0002,
                    net_pnl_paise: (r * 10_000_000.0) as i64,
                    provenance: Provenance::HistReal,
                }
            })
            .collect()
    }

    #[test]
    fn six_pillar_gauntlet_enforces_pit_pbo_lt_020_dsr_and_1000_block_bootstrap() {
        let cand = SixPillarCandidate {
            strategy_id: Uuid::from_bytes([0x99; 16]),
            total_bars: 1_800,
            wfo_train_bars: 540,
            wfo_test_bars: 180,
            std_trials_ann: 0.40,
            cscv_oos_ranks: vec![0.80; 15],
            max_bootstrap_dd_95: 0.15,
            block_len: DEFAULT_BLOCK_LEN,
        };

        // 1. Clean strong strategy passes all 6 pillars with 1_000 resamples
        let good = sample_trades(600, 0.0014, false);
        let v_ok = evaluate_six_pillars(&cand, &good, 500, 20_261_230);
        assert!(v_ok.passed, "expected pass, got {v_ok:?}");
        assert_eq!(v_ok.bootstrap_resamples, 1_000);
        assert!(v_ok.bootstrap_p05_expectancy > 0.0);

        // 2. Pillar 1 PIT violation rejected immediately
        let leaked = sample_trades(600, 0.0014, true);
        let v_pit = evaluate_six_pillars(&cand, &leaked, 500, 20_261_230);
        assert!(!v_pit.passed);
        assert_eq!(v_pit.failed_pillar, Some(FailedPillar::Pit));

        // 3. Pillar 5 PBO >= 0.20 (3/15 = 0.20) hard-fails
        let mut high_pbo = cand.clone();
        high_pbo.cscv_oos_ranks = vec![
            0.30, 0.35, 0.40, 0.80, 0.80, 0.80, 0.80, 0.80, 0.80, 0.80, 0.80, 0.80, 0.80, 0.80,
            0.80,
        ];
        let v_pbo = evaluate_six_pillars(&high_pbo, &good, 500, 20_261_230);
        assert!(!v_pbo.passed);
        assert_eq!(v_pbo.failed_pillar, Some(FailedPillar::Pbo));

        // 4. Pillar 6 Block-Bootstrap rejects tight DD cap / high tail risk
        let mut tight_dd = cand;
        tight_dd.max_bootstrap_dd_95 = 0.0001;
        let v_mc = evaluate_six_pillars(&tight_dd, &good, 500, 20_261_230);
        assert!(!v_mc.passed);
        assert_eq!(v_mc.failed_pillar, Some(FailedPillar::BlockBootstrapMc));
    }
}
