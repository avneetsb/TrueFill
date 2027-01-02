//! Data pipeline numeric data-quality validators (`DQ-01`..`DQ-07`) with `_quarantine/date=.../reason=.../`
//! isolation and job engine auto-backfill trigger (`tf-p1-f6-t5`).

use std::fs;
use std::path::{Path, PathBuf};

use app_core::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use tf_core::market_data::TickL5;

/// `DQ-06` maximum allowed `|recv_ts_ns - exchange_ts_ns|` clock skew (`5 s`).
pub const DQ06_MAX_CLOCK_SKEW_NS: i64 = 5_000_000_000;
/// `DQ-05` cumulative volume monotonicity grace window (`100 ms`).
pub const DQ05_VOLUME_REORDER_GRACE_NS: i64 = 100_000_000;
/// `DQ-07` minimum EOD 1-minute bucket coverage (`99.5%` = `9_950 bps`).
pub const DQ07_MIN_COVERAGE_BPS: u16 = 9_950;

/// Canonical `DQ-01`..`DQ-07` rule codes matching `m0009` `data_quality_issues.rule_code`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DqRuleCode {
    /// `DQ-01`: Crossed top-of-book (`bids[0].price >= asks[0].price`).
    Dq01CrossedBook,
    /// `DQ-02`: Zero/negative price or orphan depth quantity (`price == 0 && qty > 0`).
    Dq02ZeroPriceOrOrphanQty,
    /// `DQ-03`: Circuit-band breach or single-tick jump above threshold (`15%`/`25%`/`50%`).
    Dq03CircuitOrJumpGuard,
    /// `DQ-04`: L5 depth price monotonicity violation (bids not descending or asks not ascending).
    Dq04DepthMonotonicity,
    /// `DQ-05`: Cumulative volume decreased outside `100 ms` reorder tolerance.
    Dq05VolumeMonotonicity,
    /// `DQ-06`: Exchange-vs-host clock skew `|recv_ts_ns - exchange_ts_ns| > 5 s`.
    Dq06ClockSkew,
    /// `DQ-07`: EOD 1-minute real+hist bucket coverage `< 99.5%` (`9_950 bps`).
    Dq07CoverageSlaBreach,
}

impl DqRuleCode {
    /// Canonical SQL `CHECK` constraint code (`DQ-01`..`DQ-07`).
    #[must_use]
    pub const fn as_code(self) -> &'static str {
        match self {
            Self::Dq01CrossedBook => "DQ-01",
            Self::Dq02ZeroPriceOrOrphanQty => "DQ-02",
            Self::Dq03CircuitOrJumpGuard => "DQ-03",
            Self::Dq04DepthMonotonicity => "DQ-04",
            Self::Dq05VolumeMonotonicity => "DQ-05",
            Self::Dq06ClockSkew => "DQ-06",
            Self::Dq07CoverageSlaBreach => "DQ-07",
        }
    }
}

/// Segment jump threshold for `DQ-03` in integer basis points (`15%`, `25%`, or `50%`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JumpLimitBps {
    /// Cash equity / futures (`15%` = `1_500 bps`).
    Equity15Pct = 1_500,
    /// Deep/ATM index options (`25%` = `2_500 bps`).
    IndexOption25Pct = 2_500,
    /// Low-priced OTM options (`50%` = `5_000 bps`).
    OtmOption50Pct = 5_000,
}

/// Context passed into [`validate_tick_dq`] for circuit-band and prior-tick checks.
#[derive(Clone, Copy, Debug)]
pub struct DqTickContext {
    /// Optional lower circuit price (`1e-4` INR).
    pub lower_circuit_1e4: Option<i64>,
    /// Optional upper circuit price (`1e-4` INR).
    pub upper_circuit_1e4: Option<i64>,
    /// Segment jump limit (`15%`, `25%`, or `50%`).
    pub jump_limit: JumpLimitBps,
    /// Previous accepted tick LTP (`1e-4` INR).
    pub prev_ltp_1e4: Option<i64>,
    /// Previous accepted tick cumulative volume.
    pub prev_volume: Option<u64>,
    /// Previous accepted tick exchange timestamp (UTC ns).
    pub prev_exchange_ts_ns: Option<i64>,
}

impl Default for DqTickContext {
    fn default() -> Self {
        Self {
            lower_circuit_1e4: None,
            upper_circuit_1e4: None,
            jump_limit: JumpLimitBps::Equity15Pct,
            prev_ltp_1e4: None,
            prev_volume: None,
            prev_exchange_ts_ns: None,
        }
    }
}

/// Validate a single `TickL5` against inline rules `DQ-01`..`DQ-06` using pure integer arithmetic.
#[must_use]
pub fn validate_tick_dq(tick: &TickL5, ctx: &DqTickContext) -> Vec<DqRuleCode> {
    let mut violations = Vec::new();

    // DQ-01: Crossed top-of-book
    if tick.bids[0].price > 0 && tick.asks[0].price > 0 && tick.bids[0].price >= tick.asks[0].price
    {
        violations.push(DqRuleCode::Dq01CrossedBook);
    }

    // DQ-02: Zero/negative LTP or orphan depth qty/price
    let mut dq02 = tick.ltp <= 0;
    for lvl in tick.bids.iter().chain(tick.asks.iter()) {
        if lvl.price < 0 || (lvl.price == 0 && lvl.qty > 0) || (lvl.price > 0 && lvl.qty == 0) {
            dq02 = true;
            break;
        }
    }
    if dq02 {
        violations.push(DqRuleCode::Dq02ZeroPriceOrOrphanQty);
    }

    // DQ-03: Circuit band + 15%/25%/50% jump guard (exact i128 bps)
    let mut dq03 = false;
    if let Some(lo) = ctx.lower_circuit_1e4
        && tick.ltp < lo
    {
        dq03 = true;
    }
    if let Some(hi) = ctx.upper_circuit_1e4
        && tick.ltp > hi
    {
        dq03 = true;
    }
    if let Some(prev) = ctx.prev_ltp_1e4
        && prev > 0
    {
        let diff = (i128::from(tick.ltp) - i128::from(prev)).abs();
        let jump_bps = (diff * 10_000) / i128::from(prev);
        if jump_bps > i128::from(ctx.jump_limit as u32) {
            dq03 = true;
        }
    }
    if dq03 {
        violations.push(DqRuleCode::Dq03CircuitOrJumpGuard);
    }

    // DQ-04: Depth monotonicity (strictly descending bids, strictly ascending asks for active levels)
    let mut dq04 = false;
    for i in 0..4 {
        if tick.bids[i].price > 0
            && tick.bids[i + 1].price > 0
            && tick.bids[i].price <= tick.bids[i + 1].price
        {
            dq04 = true;
        }
        if tick.asks[i].price > 0
            && tick.asks[i + 1].price > 0
            && tick.asks[i].price >= tick.asks[i + 1].price
        {
            dq04 = true;
        }
    }
    if dq04 {
        violations.push(DqRuleCode::Dq04DepthMonotonicity);
    }

    // DQ-05: Cumulative volume monotonicity outside 100 ms tolerance
    if let (Some(prev_vol), Some(prev_ts)) = (ctx.prev_volume, ctx.prev_exchange_ts_ns)
        && tick.volume < prev_vol
        && tick.exchange_ts_ns.saturating_sub(prev_ts) > DQ05_VOLUME_REORDER_GRACE_NS
    {
        violations.push(DqRuleCode::Dq05VolumeMonotonicity);
    }

    // DQ-06: Exchange-vs-receive clock skew > 5 s
    if tick.exchange_ts_ns > 0
        && (tick.recv_ts_ns.saturating_sub(tick.exchange_ts_ns)).abs() > DQ06_MAX_CLOCK_SKEW_NS
    {
        violations.push(DqRuleCode::Dq06ClockSkew);
    }

    violations
}

/// EOD `DQ-07` coverage evaluation output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dq07CoverageReport {
    /// Expected 1-minute trading buckets.
    pub expected_buckets: u32,
    /// Real + Hist captured 1-minute buckets.
    pub covered_buckets: u32,
    /// Coverage percentage in basis points (`0..=10_000`).
    pub coverage_bps: u16,
    /// `true` when `coverage_bps < 9_950` (`< 99.5%`), triggering job engine backfill dispatch.
    pub trigger_backfill: bool,
}

/// Evaluate EOD `DQ-07` (`>= 99.5%` = `9_950 bps` real+hist 1-minute bucket coverage).
#[must_use]
pub fn evaluate_dq07_coverage(expected_buckets: u32, covered_buckets: u32) -> Dq07CoverageReport {
    let coverage_bps = if expected_buckets == 0 {
        10_000
    } else {
        ((u64::from(covered_buckets.min(expected_buckets)) * 10_000) / u64::from(expected_buckets))
            as u16
    };
    Dq07CoverageReport {
        expected_buckets,
        covered_buckets,
        coverage_bps,
        trigger_backfill: coverage_bps < DQ07_MIN_COVERAGE_BPS,
    }
}

/// Route a quarantined tick into `_quarantine/date={date}/reason={rule_code}/tick_{seq}.json`.
pub fn write_quarantine_record(
    root: &Path,
    date_iso: &str,
    rule: DqRuleCode,
    tick: &TickL5,
) -> AppResult<PathBuf> {
    let dir = root
        .join("_quarantine")
        .join(format!("date={date_iso}"))
        .join(format!("reason={}", rule.as_code()));
    fs::create_dir_all(&dir)
        .map_err(|e| AppError::Internal(format!("create quarantine dir failed: {e}")))?;
    let path = dir.join(format!("tick_{}_{}.json", tick.instrument_key, tick.seq_no));
    let payload = serde_json::to_vec_pretty(&serde_json::json!({
        "rule_code": rule.as_code(),
        "instrument_key": tick.instrument_key,
        "exchange_ts_ns": tick.exchange_ts_ns,
        "recv_ts_ns": tick.recv_ts_ns,
        "ltp": tick.ltp,
        "volume": tick.volume,
        "seq_no": tick.seq_no,
    }))
    .map_err(|e| AppError::Internal(format!("serialize quarantine tick failed: {e}")))?;
    fs::write(&path, payload)
        .map_err(|e| AppError::Internal(format!("write quarantine file failed: {e}")))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_core::market_data::DepthLevel;
    use uuid::Uuid;

    fn healthy_tick() -> TickL5 {
        let mut t = TickL5 {
            instrument_key: 55,
            exchange_ts_ns: 1_735_000_000_000_000_000,
            recv_ts_ns: 1_735_000_000_001_000_000,
            ltp: 1_000_000,
            volume: 10_000,
            seq_no: 1,
            ..TickL5::default()
        };
        for i in 0..5 {
            t.bids[i] = DepthLevel {
                price: 999_500 - (i as i64 * 500),
                qty: 100,
                orders: 2,
                _pad: 0,
            };
            t.asks[i] = DepthLevel {
                price: 1_000_500 + (i as i64 * 500),
                qty: 100,
                orders: 2,
                _pad: 0,
            };
        }
        t
    }

    #[test]
    fn all_seven_rules_and_quarantine() {
        let root = std::env::temp_dir().join(format!("tf-dq-test-{}", Uuid::now_v7()));
        fs::create_dir_all(&root).expect("mkdir");
        let base_ctx = DqTickContext {
            lower_circuit_1e4: Some(800_000),
            upper_circuit_1e4: Some(1_200_000),
            jump_limit: JumpLimitBps::Equity15Pct,
            prev_ltp_1e4: Some(1_000_000),
            prev_volume: Some(10_000),
            prev_exchange_ts_ns: Some(1_735_000_000_000_000_000 - 500_000_000),
        };

        assert!(validate_tick_dq(&healthy_tick(), &base_ctx).is_empty());

        // DQ-01: Crossed book
        let mut t1 = healthy_tick();
        t1.bids[0].price = t1.asks[0].price;
        assert!(validate_tick_dq(&t1, &base_ctx).contains(&DqRuleCode::Dq01CrossedBook));
        let q1 = write_quarantine_record(&root, "2026-12-30", DqRuleCode::Dq01CrossedBook, &t1)
            .expect("quarantine");
        assert!(q1.exists());
        assert!(q1.to_string_lossy().contains("reason=DQ-01"));

        // DQ-02: Zero price / orphan qty
        let mut t2 = healthy_tick();
        t2.bids[2].price = 0;
        t2.bids[2].qty = 50;
        assert!(validate_tick_dq(&t2, &base_ctx).contains(&DqRuleCode::Dq02ZeroPriceOrOrphanQty));

        // DQ-03: Circuit / 15% jump breach
        let mut t3 = healthy_tick();
        t3.ltp = 1_250_000;
        assert!(validate_tick_dq(&t3, &base_ctx).contains(&DqRuleCode::Dq03CircuitOrJumpGuard));

        // DQ-04: Depth monotonicity breach
        let mut t4 = healthy_tick();
        t4.bids[1].price = t4.bids[0].price + 500;
        assert!(validate_tick_dq(&t4, &base_ctx).contains(&DqRuleCode::Dq04DepthMonotonicity));

        // DQ-05: Volume decrease outside 100 ms tolerance
        let mut t5 = healthy_tick();
        t5.volume = 9_500;
        assert!(validate_tick_dq(&t5, &base_ctx).contains(&DqRuleCode::Dq05VolumeMonotonicity));

        // DQ-06: Clock skew > 5 s
        let mut t6 = healthy_tick();
        t6.recv_ts_ns = t6.exchange_ts_ns + 6_000_000_000;
        assert!(validate_tick_dq(&t6, &base_ctx).contains(&DqRuleCode::Dq06ClockSkew));

        // DQ-07: EOD 1m coverage < 99.5% triggers backfill
        let ok_cov = evaluate_dq07_coverage(375, 374);
        assert_eq!(ok_cov.coverage_bps, 9_973);
        assert!(!ok_cov.trigger_backfill);
        let bad_cov = evaluate_dq07_coverage(375, 370);
        assert_eq!(bad_cov.coverage_bps, 9_866);
        assert!(bad_cov.trigger_backfill);

        let _ = fs::remove_dir_all(&root);
    }
}
