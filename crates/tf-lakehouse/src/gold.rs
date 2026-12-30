//! Gold IST-anchored `1m`/`5m`/`15m` bar materializer (`25` `15m` bars per NSE continuous session
//! excluding `FLAG_PRE_OPEN`) plus lazy Gold feature virtualization (`ADR-C13-05`: `Float16`
//! non-monetary analytics only, zero monetary floats) (`tf-p1-f6-t4`).

use std::collections::BTreeMap;

use chrono::NaiveDate;
use half::f16;
use serde::{Deserialize, Serialize};
use tf_black76::{black76_greeks, solve_iv_black76};
use tf_core::instrument::InstrumentKey;
use tf_core::market_data::{FLAG_PRE_OPEN, TickL5};
use tf_rules::calendar::ist_date_sec_to_utc_ns;

/// Supported IST-anchored Gold bar granularities.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BarInterval {
    /// 1-minute continuous bar (`60 s`).
    Min1,
    /// 5-minute continuous bar (`300 s`).
    Min5,
    /// 15-minute continuous bar (`900 s`; `25` bars per NSE `09:15–15:30 IST` continuous session).
    Min15,
}

impl BarInterval {
    /// Bar duration in nanoseconds.
    #[must_use]
    pub const fn duration_ns(self) -> i64 {
        match self {
            Self::Min1 => 60_000_000_000,
            Self::Min5 => 300_000_000_000,
            Self::Min15 => 900_000_000_000,
        }
    }
}

/// Compact Gold base anchor bar persisted to disk (`ADR-C13-05` — strictly integer prices/qty).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoldBarAnchor {
    /// Target instrument key.
    pub instrument_key: InstrumentKey,
    /// Bar bucket start timestamp (UTC ns, anchored to C10 `continuous_start_ist`).
    pub bar_start_ts_ns: i64,
    /// Bar interval.
    pub interval: BarInterval,
    /// Open LTP (`1e-4` INR).
    pub open_1e4: i64,
    /// High LTP (`1e-4` INR).
    pub high_1e4: i64,
    /// Low LTP (`1e-4` INR).
    pub low_1e4: i64,
    /// Close LTP (`1e-4` INR).
    pub close_1e4: i64,
    /// Traded volume delta inside bar.
    pub volume: u64,
    /// Closing open interest.
    pub oi: u64,
    /// Number of constituent ticks.
    pub tick_count: u32,
}

/// Lazily materialized non-monetary Gold option analytics (`Float16` analytics only; zero money).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VirtualOptionGreeksF16 {
    /// Implied volatility stored as IEEE-754 binary16 (`Float16`).
    pub iv_f16: f16,
    /// Black-76 delta (`Float16`).
    pub delta_f16: f16,
    /// Black-76 gamma (`Float16`).
    pub gamma_f16: f16,
    /// Black-76 vega (`Float16`).
    pub vega_f16: f16,
    /// Black-76 theta (`Float16`).
    pub theta_f16: f16,
}

/// Build IST-anchored Gold bars aligned strictly to C10 `continuous_start_ist_sec` (e.g.
/// `09:15:00 IST` = `33_300 s`, closing at `15:30:00 IST` = `55_800 s`, producing exactly `25`
/// `15m` bars), excluding `FLAG_PRE_OPEN` ticks and ticks outside `[continuous_start, continuous_end)`.
#[must_use]
pub fn build_ist_anchored_bars(
    trade_date: NaiveDate,
    continuous_start_ist_sec: u32,
    continuous_end_ist_sec: u32,
    interval: BarInterval,
    ticks: &[TickL5],
) -> Vec<GoldBarAnchor> {
    let start_ns = ist_date_sec_to_utc_ns(trade_date, continuous_start_ist_sec);
    let end_ns = ist_date_sec_to_utc_ns(trade_date, continuous_end_ist_sec);
    let dur = interval.duration_ns();

    let mut buckets: BTreeMap<(u64, i64), GoldBarAnchor> = BTreeMap::new();
    for t in ticks {
        if (t.flags & FLAG_PRE_OPEN) != 0 {
            continue;
        }
        if t.exchange_ts_ns < start_ns || t.exchange_ts_ns >= end_ns {
            continue;
        }
        let idx = (t.exchange_ts_ns - start_ns) / dur;
        let bucket_start = start_ns + idx * dur;
        let key = (t.instrument_key, bucket_start);
        buckets
            .entry(key)
            .and_modify(|bar| {
                bar.high_1e4 = bar.high_1e4.max(t.ltp);
                bar.low_1e4 = bar.low_1e4.min(t.ltp);
                bar.close_1e4 = t.ltp;
                bar.volume = bar.volume.max(t.volume);
                bar.oi = t.oi;
                bar.tick_count = bar.tick_count.saturating_add(1);
            })
            .or_insert_with(|| GoldBarAnchor {
                instrument_key: InstrumentKey(t.instrument_key),
                bar_start_ts_ns: bucket_start,
                interval,
                open_1e4: t.ltp,
                high_1e4: t.ltp,
                low_1e4: t.ltp,
                close_1e4: t.ltp,
                volume: t.volume,
                oi: t.oi,
                tick_count: 1,
            });
    }
    buckets.into_values().collect()
}

/// Lazily derive option Greeks & IV on demand from a persisted [`GoldBarAnchor`] (`ADR-C13-05`),
/// returning `Float16` non-monetary analytics without bloating Gold Parquet storage.
#[must_use]
pub fn materialize_virtual_greeks(
    bar: &GoldBarAnchor,
    forward_inr: f64,
    strike_inr: f64,
    dt_sec: f64,
    rate: f64,
    is_call: bool,
) -> Option<VirtualOptionGreeksF16> {
    let market_price = (bar.close_1e4 as f64) / 10_000.0;
    let iv = solve_iv_black76(market_price, forward_inr, strike_inr, dt_sec, rate, is_call).ok()?;
    let g = black76_greeks(forward_inr, strike_inr, dt_sec, rate, iv, is_call).ok()?;
    Some(VirtualOptionGreeksF16 {
        iv_f16: f16::from_f64(iv),
        delta_f16: f16::from_f64(g.delta),
        gamma_f16: f16::from_f64(g.gamma),
        vega_f16: f16::from_f64(g.vega),
        theta_f16: f16::from_f64(g.theta_per_day),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_rules::calendar::hms;

    #[test]
    fn nse_continuous_session_yields_exact_25_fifteen_minute_bars_excluding_preopen() {
        let day = NaiveDate::from_ymd_opt(2026, 12, 30).expect("day");
        let start_sec = hms(9, 15, 0);
        let end_sec = hms(15, 30, 0);
        let start_ns = ist_date_sec_to_utc_ns(day, start_sec);

        let mut ticks = Vec::new();
        // Pre-open tick at 09:07 IST -> excluded
        ticks.push(TickL5 {
            instrument_key: 7,
            exchange_ts_ns: ist_date_sec_to_utc_ns(day, hms(9, 7, 0)),
            ltp: 1_800_000,
            flags: FLAG_PRE_OPEN,
            ..TickL5::default()
        });
        // One tick every 15 minutes across 09:15..15:30 IST (25 continuous bars)
        for i in 0..25_i64 {
            ticks.push(TickL5 {
                instrument_key: 7,
                exchange_ts_ns: start_ns + i * BarInterval::Min15.duration_ns() + 1_000_000,
                ltp: 1_850_000 + i * 500,
                volume: (i as u64 + 1) * 100,
                ..TickL5::default()
            });
        }
        // Post-close tick at 15:35 IST -> excluded
        ticks.push(TickL5 {
            instrument_key: 7,
            exchange_ts_ns: ist_date_sec_to_utc_ns(day, hms(15, 35, 0)),
            ltp: 1_999_000,
            ..TickL5::default()
        });

        let bars = build_ist_anchored_bars(day, start_sec, end_sec, BarInterval::Min15, &ticks);
        assert_eq!(bars.len(), 25);
        assert_eq!(bars[0].open_1e4, 1_850_000);
        assert_eq!(bars[24].close_1e4, 1_850_000 + 24 * 500);

        let g =
            materialize_virtual_greeks(&bars[0], 24_500.0, 24_500.0, 7.0 * 86_400.0, 0.065, true)
                .expect("virtual greeks");
        assert!(g.iv_f16.to_f64() > 0.05 && g.iv_f16.to_f64() < 1.0);
        assert!(g.delta_f16.to_f64() > 0.40 && g.delta_f16.to_f64() < 0.65);
    }
}
