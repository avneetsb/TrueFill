//! Complete 20-Drill Loopback Chaos Suite (`D01..D20`).

/// Chaos Drills `D01` through `D07`.
pub mod d01_d07;
/// Chaos Drills `D08` through `D14`.
pub mod d08_d14;
/// Chaos Drill `D15`: ISP blackout + Disaster SL-L + `RACE-21` + NTP + Cloud Dead-Man.
pub mod d15_blackout_sl;
/// Chaos Drill `D16`: 3-step chase ladder + `RACE-22` + `OTR 35:1` + MPP collar.
pub mod d16_chase_otr_mpp;
/// Chaos Drill `D17`: `EXEC_HOT` freeze + `< 50 ms` `QUORUM_PEER` failover + `ARCHIVE_BULK` shed.
pub mod d17_ws_lane_failover;
/// Chaos Drill `D18`: Corrupted/regressive/uncalibrated RL policy rejection (`RACE-24`).
pub mod d18_bad_rl_policy_reject;
/// Chaos Drills `D19` & `D20`: Pre-market `RACE-25` + Top-20 `RACE-26` + CAS/Auto-Flat/Rate-Limit.
pub mod d19_d20;

use crate::scorecard::DrillOutcome;

/// Total number of drills in the chaos harness exam (`D01..D20`).
pub const TOTAL_CHAOS_DRILLS: u8 = 20;

/// Execute a single deterministic chaos drill (`1..=20`) with explicit `seed`.
pub async fn run_drill(drill_num: u8, seed: u64) -> Result<DrillOutcome, String> {
    match drill_num {
        1 => Ok(d01_d07::run_d01_ws_drop_basket(seed).await),
        2 => Ok(d01_d07::run_d02_flatten_500_illiquid(seed).await),
        3 => Ok(d01_d07::run_d03_dup_shuffled_fills(seed).await),
        4 => Ok(d01_d07::run_d04_ambiguous_timeout(seed).await),
        5 => Ok(d01_d07::run_d05_flash_crash_circuit(seed).await),
        6 => Ok(d01_d07::run_d06_sigstop_kill9_wal(seed).await),
        7 => Ok(d01_d07::run_d07_tampered_revoked_cert(seed).await),
        8 => Ok(d08_d14::run_d08_three_broker_blackout(seed).await),
        9 => Ok(d08_d14::run_d09_expiry_itm_stt_trap(seed).await),
        10 => Ok(d08_d14::run_d10_postgres_60s_outage(seed).await),
        11 => Ok(d08_d14::run_d11_partial_broker_auth(seed).await),
        12 => Ok(d08_d14::run_d12_fifo_tax_paper_guard(seed).await),
        13 => Ok(d08_d14::run_d13_host_lock_and_stale_capital(seed).await),
        14 => Ok(d08_d14::run_d14_cap_prune_and_pinned_guard(seed).await),
        15 => Ok(d15_blackout_sl::run_d15_blackout_sl(seed).await),
        16 => Ok(d16_chase_otr_mpp::run_d16_chase_otr_mpp(seed).await),
        17 => Ok(d17_ws_lane_failover::run_d17_ws_lane_failover(seed).await),
        18 => Ok(d18_bad_rl_policy_reject::run_d18_bad_rl_policy_reject(seed).await),
        19 => Ok(d19_d20::run_d19_premarket_top20_margin(seed).await),
        20 => Ok(d19_d20::run_d20_cas_autoflat_ratelimit(seed).await),
        other => Err(format!(
            "unknown drill number {other}; expected 1..={TOTAL_CHAOS_DRILLS}"
        )),
    }
}

/// Execute all 20 chaos drills (`D01..D20`) in deterministic ascending order.
pub async fn run_all_drills(master_seed: u64) -> Vec<DrillOutcome> {
    let mut outcomes = Vec::with_capacity(usize::from(TOTAL_CHAOS_DRILLS));
    for num in 1..=TOTAL_CHAOS_DRILLS {
        let drill_seed = master_seed.wrapping_add(u64::from(num));
        if let Ok(out) = run_drill(num, drill_seed).await {
            outcomes.push(out);
        }
    }
    outcomes
}
