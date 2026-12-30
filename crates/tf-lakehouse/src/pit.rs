//! Strict Point-in-Time `ASOF JOIN` enforcing `right.available_at_ts_ns <= left.event_ts_ns`
//! (`0` look-ahead leaks, TrueFill System Invariant #2) and explicit `max_staleness_ns` flagging
//! (`tf-p1-f6-t4`).

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Default maximum staleness window for EOD reference series (`3` calendar days in ns).
pub const DEFAULT_MAX_STALENESS_NS: i64 = 3 * 86_400 * 1_000_000_000;

/// Left-side market event timestamped by its exchange event time (`event_ts_ns`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PitEventRow<L> {
    /// Market event timestamp (UTC ns).
    pub event_ts_ns: i64,
    /// Left event payload.
    pub payload: L,
}

/// Right-side reference datum carrying its strictly verified publication availability timestamp
/// (`available_at_ts_ns`, e.g. `19:30:00 IST` for EOD FII/DII).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PitRefRow<R> {
    /// Earliest UTC nanosecond when this datum was actually observable in production.
    pub available_at_ts_ns: i64,
    /// Reference payload.
    pub payload: R,
}

/// Result row emitted by [`pit_asof_join`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PitJoinedRow<L, R> {
    /// Market event timestamp (UTC ns).
    pub event_ts_ns: i64,
    /// Left payload.
    pub left: L,
    /// Matched right reference row (`None` if no prior available datum existed).
    pub right: Option<PitRefRow<R>>,
    /// `true` if the matched right datum exceeded `max_staleness_ns`.
    pub is_stale: bool,
}

/// Audit issue recorded into `data_quality_issues` (`rule_code = 'PIT_LEAK'`) if any violating
/// join candidate is detected.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
#[error("DATA_LEAKAGE_BLOCKED: {pit_leak_count} PIT look-ahead violations detected")]
pub struct PitLeakError {
    /// Count of look-ahead violations (`> 0`).
    pub pit_leak_count: usize,
    /// First violating pair `(event_ts_ns, available_at_ts_ns)`.
    pub first_violation: (i64, i64),
}

/// Perform a deterministic Point-in-Time `ASOF JOIN` matching each left event against the latest
/// right reference datum with `right.available_at_ts_ns <= left.event_ts_ns`.
///
/// Flags matches older than `max_staleness_ns` explicitly (`is_stale = true`) rather than silently
/// forward-filling forever. Verifies post-join that `pit_leak_count == 0`.
pub fn pit_asof_join<L: Clone, R: Clone>(
    left_events: &[PitEventRow<L>],
    right_ref: &[PitRefRow<R>],
    max_staleness_ns: i64,
) -> Result<Vec<PitJoinedRow<L, R>>, PitLeakError> {
    let mut right_sorted: Vec<&PitRefRow<R>> = right_ref.iter().collect();
    right_sorted.sort_by_key(|r| r.available_at_ts_ns);

    let mut out = Vec::with_capacity(left_events.len());
    for ev in left_events {
        // Binary search for the rightmost `right` where `available_at_ts_ns <= ev.event_ts_ns`.
        let idx = right_sorted.partition_point(|r| r.available_at_ts_ns <= ev.event_ts_ns);
        let matched = if idx == 0 {
            None
        } else {
            Some((*right_sorted[idx - 1]).clone())
        };
        let is_stale = matched.as_ref().is_some_and(|r| {
            ev.event_ts_ns.saturating_sub(r.available_at_ts_ns) > max_staleness_ns
        });
        out.push(PitJoinedRow {
            event_ts_ns: ev.event_ts_ns,
            left: ev.payload.clone(),
            right: matched,
            is_stale,
        });
    }

    assert_zero_pit_leaks(&out)?;
    Ok(out)
}

/// Audit an already-assembled joined dataset and abort with [`PitLeakError`]
/// (`DATA_LEAKAGE_BLOCKED`) if any row violates `available_at_ts_ns <= event_ts_ns`.
pub fn assert_zero_pit_leaks<L, R>(joined: &[PitJoinedRow<L, R>]) -> Result<(), PitLeakError> {
    let mut leak_count = 0_usize;
    let mut first = None;
    for row in joined {
        if let Some(ref right) = row.right
            && right.available_at_ts_ns > row.event_ts_ns
        {
            leak_count += 1;
            if first.is_none() {
                first = Some((row.event_ts_ns, right.available_at_ts_ns));
            }
        }
    }
    if leak_count > 0 {
        return Err(PitLeakError {
            pit_leak_count: leak_count,
            first_violation: first.unwrap_or((0, 0)),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use tf_rules::calendar::{hms, ist_date_sec_to_utc_ns};

    #[test]
    fn ten_thousand_pairs_zero_lookahead() {
        let base_day = NaiveDate::from_ymd_opt(2026, 1, 5).expect("day");
        // Build 10_000 (event, reference) pairs spanning multi-day intraday bars and 19:30 IST EOD FII/DII prints.
        let mut refs = Vec::with_capacity(100);
        for d in 0..100_i64 {
            let day = base_day + chrono::Duration::days(d);
            let avail_1930_ist = ist_date_sec_to_utc_ns(day, hms(19, 30, 0));
            refs.push(PitRefRow {
                available_at_ts_ns: avail_1930_ist,
                payload: d,
            });
        }

        let mut events = Vec::with_capacity(10_000);
        for i in 0..10_000_i64 {
            let day_idx = i / 100;
            let bar_slot = i % 100;
            let day = base_day + chrono::Duration::days(day_idx);
            // Intraday 09:15..15:30 IST bars on day `day_idx` must NEVER see day `day_idx`'s 19:30 IST FII/DII!
            let sec = hms(9, 15, 0) + (bar_slot as u32 * 225);
            events.push(PitEventRow {
                event_ts_ns: ist_date_sec_to_utc_ns(day, sec),
                payload: day_idx,
            });
        }

        let joined = pit_asof_join(&events, &refs, DEFAULT_MAX_STALENESS_NS)
            .expect("zero PIT leaks across 10_000 pairs");
        assert_eq!(joined.len(), 10_000);

        for row in &joined {
            if row.left == 0 {
                // Day 0 intraday bars precede Day 0 19:30 IST -> no reference available yet!
                assert!(row.right.is_none());
            } else {
                let r = row.right.as_ref().expect("prior day ref");
                assert!(
                    r.available_at_ts_ns <= row.event_ts_ns,
                    "look-ahead violation"
                );
                // Must match day_idx - 1, NEVER same-day 19:30 IST!
                assert_eq!(r.payload, row.left - 1);
                assert!(!row.is_stale);
            }
        }

        // Verify explicit staleness flagging when gap exceeds max_staleness_ns.
        let late_day = base_day + chrono::Duration::days(120);
        let stale_joined = pit_asof_join(
            &[PitEventRow {
                event_ts_ns: ist_date_sec_to_utc_ns(late_day, hms(10, 0, 0)),
                payload: 120_i64,
            }],
            &refs,
            DEFAULT_MAX_STALENESS_NS,
        )
        .expect("stale flag without leak");
        assert!(stale_joined[0].is_stale);

        // Verify assert_zero_pit_leaks hard-aborts with DATA_LEAKAGE_BLOCKED if a leak is injected.
        let mut tampered = joined[..1].to_vec();
        tampered[0].right = Some(PitRefRow {
            available_at_ts_ns: tampered[0].event_ts_ns + 1,
            payload: 999,
        });
        let err = assert_zero_pit_leaks(&tampered).expect_err("must reject lookahead");
        assert_eq!(err.pit_leak_count, 1);
        assert!(err.to_string().contains("DATA_LEAKAGE_BLOCKED"));
    }
}
