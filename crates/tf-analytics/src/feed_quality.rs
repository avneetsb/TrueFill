//! Per-broker feed-quality rollup (`Dhan=1`, `Zerodha=2`, `Fyers=3`), exact `i128` cross-broker
//! mid-price divergence, exchange-timestamp alignment (`±500 ms`),
//! and IEEE-754 `Float16` saturation/overflow monitor (`|x| > 65_504`, `Inf`, `NaN`) strictly on
//! non-monetary analytics columns (`tf-p1-f12-t5`).

use std::collections::BTreeMap;

use chrono::NaiveDate;
use tf_core::BrokerId;

use crate::dto::FeedQualityRow;

/// Maximum finite IEEE-754 binary16 (`Float16`) magnitude (`65_504.0`).
pub const FLOAT16_MAX_FINITE: f64 = 65_504.0;
/// Exchange-timestamp alignment tolerance bucket for cross-broker comparisons (`±500 ms`).
pub const CROSS_BROKER_ALIGN_TOLERANCE_MS: i64 = 500;

/// Compute exact integer cross-broker mid-price divergence in basis points:
/// `floor(|mid_a - mid_b| * 10_000 / ((mid_a + mid_b) / 2))` using `i128` intermediates.
/// Returns `0` if reference midpoint is non-positive.
#[must_use]
pub fn cross_broker_mid_diff_bps(mid_a_1e4: i64, mid_b_1e4: i64) -> u32 {
    let a = i128::from(mid_a_1e4);
    let b = i128::from(mid_b_1e4);
    let m_ref = (a + b) / 2;
    if m_ref <= 0 {
        return 0;
    }
    let diff = a.abs_diff(b);
    ((diff * 10_000) / m_ref as u128).min(u32::MAX as u128) as u32
}

/// Returns `true` iff two exchange timestamps fall inside the `±500 ms` alignment bucket.
#[must_use]
pub const fn timestamps_aligned_for_quorum(ts_a_ms: i64, ts_b_ms: i64) -> bool {
    ts_a_ms.abs_diff(ts_b_ms) <= CROSS_BROKER_ALIGN_TOLERANCE_MS as u64
}

/// Returns `true` iff a non-monetary analytics value overflows, saturates, or produces `Inf`/`NaN`
/// when cast into `Float16`.
#[must_use]
pub fn is_float16_saturated(val: f64) -> bool {
    !val.is_finite() || val.abs() > FLOAT16_MAX_FINITE
}

/// Count `Float16` saturation/overflow/NaN/Inf occurrences across a non-monetary analytics slice.
#[must_use]
pub fn count_float16_saturations(values: &[f64]) -> u32 {
    values.iter().filter(|&&v| is_float16_saturated(v)).count() as u32
}

/// Per-broker rolling feed-quality collector maintaining isolated metrics per `(BrokerId, segment)`.
#[derive(Clone, Debug, Default)]
pub struct FeedQualityMonitor {
    buckets: BTreeMap<(BrokerId, String), FeedBucket>,
}

#[derive(Clone, Debug, Default)]
struct FeedBucket {
    latencies_us: Vec<u32>,
    reconnect_count: u32,
    seq_gap_count: u32,
    float16_sat_count: u32,
    outlier_clamp_count: u32,
}

impl FeedQualityMonitor {
    /// Record one decoded frame latency (microseconds) for `(broker, segment)`.
    pub fn record_decode_latency(&mut self, broker: BrokerId, segment: &str, latency_us: u32) {
        self.buckets
            .entry((broker, segment.to_string()))
            .or_default()
            .latencies_us
            .push(latency_us);
    }

    /// Record reconnect, sequence gap, and outlier clamp counts for `(broker, segment)`.
    pub fn record_anomalies(
        &mut self,
        broker: BrokerId,
        segment: &str,
        reconnects: u32,
        seq_gaps: u32,
        outliers: u32,
    ) {
        let b = self
            .buckets
            .entry((broker, segment.to_string()))
            .or_default();
        b.reconnect_count = b.reconnect_count.saturating_add(reconnects);
        b.seq_gap_count = b.seq_gap_count.saturating_add(seq_gaps);
        b.outlier_clamp_count = b.outlier_clamp_count.saturating_add(outliers);
    }

    /// Inspect non-monetary analytics floats for `Float16` saturation (`|x| > 65_504`, `Inf`, `NaN`).
    pub fn inspect_analytics_f16(
        &mut self,
        broker: BrokerId,
        segment: &str,
        analytics_values: &[f64],
    ) -> u32 {
        let sat = count_float16_saturations(analytics_values);
        let b = self
            .buckets
            .entry((broker, segment.to_string()))
            .or_default();
        b.float16_sat_count = b.float16_sat_count.saturating_add(sat);
        sat
    }

    /// Produce isolated daily rollups across all 3 segment-locked brokers plus `emit_p1_alert`
    /// flag (`true` whenever any broker recorded `float16_sat_count > 0`).
    #[must_use]
    pub fn flush_daily_rollups(&self, trade_date: NaiveDate) -> (Vec<FeedQualityRow>, bool) {
        let mut rows = Vec::with_capacity(self.buckets.len());
        let mut emit_p1 = false;
        for ((broker_id, segment), b) in &self.buckets {
            let mut sorted = b.latencies_us.clone();
            sorted.sort_unstable();
            let p50 = percentile_u32(&sorted, 50);
            let p99 = percentile_u32(&sorted, 99);
            if b.float16_sat_count > 0 {
                emit_p1 = true;
            }
            rows.push(FeedQualityRow {
                trade_date,
                broker_id: *broker_id,
                segment: segment.clone(),
                decode_p50_us: p50,
                decode_p99_us: p99,
                reconnect_count: b.reconnect_count,
                seq_gap_count: b.seq_gap_count,
                float16_sat_count: b.float16_sat_count,
                outlier_clamp_count: b.outlier_clamp_count,
            });
        }
        (rows, emit_p1)
    }
}

fn percentile_u32(sorted: &[u32], pct: usize) -> u32 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = ((sorted.len() - 1) * pct) / 100;
    sorted[idx]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catches_float16_overflow_inf_nan_cross_broker_bps_and_isolates_three_brokers() {
        // Exact example: 24500.00 vs 24506.25 -> 2 bps!
        assert_eq!(cross_broker_mid_diff_bps(245_000_000, 245_062_500), 2);
        assert_eq!(cross_broker_mid_diff_bps(0, 0), 0);
        assert!(timestamps_aligned_for_quorum(1_000, 1_450));
        assert!(!timestamps_aligned_for_quorum(1_000, 1_600));

        let day = NaiveDate::from_ymd_opt(2026, 12, 30).expect("day");
        let mut mon = FeedQualityMonitor::default();

        mon.record_decode_latency(BrokerId::Dhan, "FNO", 40);
        mon.record_decode_latency(BrokerId::Dhan, "FNO", 120);
        mon.record_decode_latency(BrokerId::Zerodha, "EQ", 80);
        mon.record_decode_latency(BrokerId::Fyers, "MCX", 65);
        mon.record_anomalies(BrokerId::Fyers, "MCX", 1, 2, 0);

        let sat = mon.inspect_analytics_f16(
            BrokerId::Dhan,
            "FNO",
            &[0.25, 65_504.0, 65_505.0, f64::INFINITY, f64::NAN],
        );
        assert_eq!(sat, 3);

        let (rows, emit_p1) = mon.flush_daily_rollups(day);
        assert!(emit_p1);
        assert_eq!(rows.len(), 3);
        let dhan = rows
            .iter()
            .find(|r| r.broker_id == BrokerId::Dhan)
            .expect("dhan");
        let zerodha = rows
            .iter()
            .find(|r| r.broker_id == BrokerId::Zerodha)
            .expect("zerodha");
        let fyers = rows
            .iter()
            .find(|r| r.broker_id == BrokerId::Fyers)
            .expect("fyers");
        assert_eq!(dhan.float16_sat_count, 3);
        assert_eq!(zerodha.float16_sat_count, 0);
        assert_eq!(fyers.seq_gap_count, 2);
        assert_eq!(fyers.float16_sat_count, 0);
    }
}
