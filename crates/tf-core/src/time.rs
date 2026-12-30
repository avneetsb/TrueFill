//! Deterministic IST (`Asia/Kolkata`) and MCX US-DST time facade backed by `jiff`.
//!
//! No ambient clock read is permitted anywhere inside this module; callers inject
//! an explicit `Clock` implementation so replay kernels remain bit-for-bit identical.

use core::fmt;

use jiff::Timestamp;
use jiff::civil::{Date, DateTime, Time};
use jiff::tz::TimeZone;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Canonical Indian market timezone name (`+05:30`, no DST).
const IST_TZ_NAME: &str = "Asia/Kolkata";

/// US Eastern timezone governing MCX winter vs summer close shift.
const US_EASTERN_TZ_NAME: &str = "America/New_York";

/// Errors returned by strict date/timestamp parsing or timezone resolution.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum TimeError {
    /// Date string did not match strict fixed format (`YYYY-MM-DD` or `YYYYMMDD`).
    #[error("invalid date format: {0}")]
    InvalidDateFormat(String),
    /// Calendar date components were invalid (e.g. Feb 30).
    #[error("invalid calendar date: {0}")]
    InvalidCalendarDate(String),
    /// Nanosecond epoch timestamp fell outside representable `jiff::Timestamp` range.
    #[error("timestamp out of range: {0}")]
    TimestampOutOfRange(i64),
    /// Failed to resolve bundled timezone database entry.
    #[error("timezone database error: {0}")]
    Timezone(String),
}

/// Deterministic timestamp stored as UTC Unix nanoseconds with IST formatting helpers.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[repr(transparent)]
pub struct IstTimestamp(pub i64);

impl IstTimestamp {
    /// Construct from Unix epoch nanoseconds, validating `jiff::Timestamp` bounds.
    pub fn from_unix_ns(ns: i64) -> Result<Self, TimeError> {
        Timestamp::from_nanosecond(i128::from(ns))
            .map(|_| Self(ns))
            .map_err(|_| TimeError::TimestampOutOfRange(ns))
    }

    /// Return raw Unix epoch nanoseconds.
    #[must_use]
    pub const fn as_unix_ns(self) -> i64 {
        self.0
    }

    /// Convert to civil `TradingDate` in `Asia/Kolkata`.
    pub fn ist_date(self) -> Result<TradingDate, TimeError> {
        let tz = TimeZone::get(IST_TZ_NAME).map_err(|e| TimeError::Timezone(e.to_string()))?;
        let ts = Timestamp::from_nanosecond(i128::from(self.0))
            .map_err(|_| TimeError::TimestampOutOfRange(self.0))?;
        let d = ts.to_zoned_datetime(tz).date();
        Ok(TradingDate {
            year: d.year(),
            month: d.month() as u8,
            day: d.day() as u8,
        })
    }

    /// Return `(hour, minute, second)` wall-clock components in `Asia/Kolkata`.
    pub fn ist_hms(self) -> Result<(u8, u8, u8), TimeError> {
        let tz = TimeZone::get(IST_TZ_NAME).map_err(|e| TimeError::Timezone(e.to_string()))?;
        let ts = Timestamp::from_nanosecond(i128::from(self.0))
            .map_err(|_| TimeError::TimestampOutOfRange(self.0))?;
        let t = ts.to_zoned_datetime(tz).time();
        Ok((t.hour() as u8, t.minute() as u8, t.second() as u8))
    }
}

/// Civil Indian trading date (`YYYY-MM-DD`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct TradingDate {
    /// Four-digit Gregorian year (`1970..=2199`).
    pub year: i16,
    /// Calendar month (`1..=12`).
    pub month: u8,
    /// Calendar day (`1..=31`).
    pub day: u8,
}

impl TradingDate {
    /// Construct and validate a calendar `TradingDate`.
    pub fn new(year: i16, month: u8, day: u8) -> Result<Self, TimeError> {
        Date::new(year, month as i8, day as i8)
            .map(|_| Self { year, month, day })
            .map_err(|_| TimeError::InvalidCalendarDate(format!("{year:04}-{month:02}-{day:02}")))
    }

    /// Encode as compact `YYYYMMDD` unsigned integer.
    #[must_use]
    pub const fn to_yyyymmdd(self) -> u32 {
        (self.year as u32) * 10_000 + (self.month as u32) * 100 + (self.day as u32)
    }

    fn to_jiff_date(self) -> Result<Date, TimeError> {
        Date::new(self.year, self.month as i8, self.day as i8)
            .map_err(|_| TimeError::InvalidCalendarDate(self.to_string()))
    }
}

impl fmt::Display for TradingDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// Deterministic clock trait injected into domain services and replay kernels.
pub trait Clock: Send + Sync {
    /// Return the current logical timestamp.
    fn now_ist(&self) -> IstTimestamp;
}

/// Fixed deterministic clock for unit tests and replay fixtures.
#[derive(Clone, Copy, Debug)]
pub struct FixedClock(pub IstTimestamp);

impl Clock for FixedClock {
    fn now_ist(&self) -> IstTimestamp {
        self.0
    }
}

/// Construct an `IstTimestamp` from validated Unix nanoseconds.
pub fn from_unix_ns(ns: i64) -> Result<IstTimestamp, TimeError> {
    IstTimestamp::from_unix_ns(ns)
}

/// Strictly parse an ISO `YYYY-MM-DD` trading date string.
pub fn parse_yyyy_mm_dd(s: &str) -> Result<TradingDate, TimeError> {
    let b = s.as_bytes();
    if b.len() != 10
        || b[4] != b'-'
        || b[7] != b'-'
        || !b[0..4].iter().all(u8::is_ascii_digit)
        || !b[5..7].iter().all(u8::is_ascii_digit)
        || !b[8..10].iter().all(u8::is_ascii_digit)
    {
        return Err(TimeError::InvalidDateFormat(s.to_owned()));
    }
    let year = s[0..4]
        .parse::<i16>()
        .map_err(|_| TimeError::InvalidDateFormat(s.to_owned()))?;
    let month = s[5..7]
        .parse::<u8>()
        .map_err(|_| TimeError::InvalidDateFormat(s.to_owned()))?;
    let day = s[8..10]
        .parse::<u8>()
        .map_err(|_| TimeError::InvalidDateFormat(s.to_owned()))?;
    TradingDate::new(year, month, day)
}

/// Strictly parse a compact `YYYYMMDD` trading date string.
pub fn parse_yyyymmdd(s: &str) -> Result<TradingDate, TimeError> {
    let b = s.as_bytes();
    if b.len() != 8 || !b.iter().all(u8::is_ascii_digit) {
        return Err(TimeError::InvalidDateFormat(s.to_owned()));
    }
    let year = s[0..4]
        .parse::<i16>()
        .map_err(|_| TimeError::InvalidDateFormat(s.to_owned()))?;
    let month = s[4..6]
        .parse::<u8>()
        .map_err(|_| TimeError::InvalidDateFormat(s.to_owned()))?;
    let day = s[6..8]
        .parse::<u8>()
        .map_err(|_| TimeError::InvalidDateFormat(s.to_owned()))?;
    TradingDate::new(year, month, day)
}

fn ist_wall_to_ts(
    date: TradingDate,
    hour: i8,
    minute: i8,
    second: i8,
) -> Result<IstTimestamp, TimeError> {
    let tz = TimeZone::get(IST_TZ_NAME).map_err(|e| TimeError::Timezone(e.to_string()))?;
    let dt = DateTime::from_parts(
        date.to_jiff_date()?,
        Time::constant(hour, minute, second, 0),
    );
    let zoned = tz
        .to_ambiguous_zoned_datetime(dt)
        .compatible()
        .map_err(|e| TimeError::Timezone(e.to_string()))?;
    let ns = i64::try_from(zoned.timestamp().as_nanosecond())
        .map_err(|_| TimeError::TimestampOutOfRange(i64::MAX))?;
    Ok(IstTimestamp(ns))
}

/// Return regular NSE continuous session bounds `(09:15:00 IST, 15:30:00 IST)`.
pub fn nse_session_bounds(date: TradingDate) -> Result<(IstTimestamp, IstTimestamp), TimeError> {
    Ok((
        ist_wall_to_ts(date, 9, 15, 0)?,
        ist_wall_to_ts(date, 15, 30, 0)?,
    ))
}

/// Return MCX session close timestamp in IST, shifting with US Eastern DST:
/// `23:30:00 IST` during US daylight saving time, `23:55:00 IST` during standard time.
pub fn mcx_close_ist(date: TradingDate) -> Result<IstTimestamp, TimeError> {
    let ny_tz =
        TimeZone::get(US_EASTERN_TZ_NAME).map_err(|e| TimeError::Timezone(e.to_string()))?;
    let midday_ny = DateTime::from_parts(date.to_jiff_date()?, Time::constant(12, 0, 0, 0));
    let ny_zoned = ny_tz
        .to_ambiguous_zoned_datetime(midday_ny)
        .compatible()
        .map_err(|e| TimeError::Timezone(e.to_string()))?;
    let in_us_dst = ny_tz.to_offset_info(ny_zoned.timestamp()).dst().is_dst();
    let close_minute = if in_us_dst { 30 } else { 55 };
    ist_wall_to_ts(date, 23, close_minute, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_dates_and_rejects_malformed() -> Result<(), TimeError> {
        let d = parse_yyyy_mm_dd("2026-12-30")?;
        assert_eq!(d.to_yyyymmdd(), 20261230);
        assert_eq!(parse_yyyymmdd("20261230"), Ok(d));
        assert!(parse_yyyy_mm_dd("2026-02-30").is_err());
        assert!(parse_yyyy_mm_dd("2026/12/30").is_err());
        assert!(parse_yyyymmdd("2026123").is_err());
        Ok(())
    }

    #[test]
    fn nse_bounds_and_mcx_us_dst_shift() -> Result<(), TimeError> {
        let summer = parse_yyyy_mm_dd("2026-07-15")?;
        let winter = parse_yyyy_mm_dd("2026-01-15")?;
        let (open, close) = nse_session_bounds(summer)?;
        assert_eq!(open.ist_hms(), Ok((9, 15, 0)));
        assert_eq!(close.ist_hms(), Ok((15, 30, 0)));

        let mcx_summer = mcx_close_ist(summer)?;
        let mcx_winter = mcx_close_ist(winter)?;
        assert_eq!(mcx_summer.ist_hms(), Ok((23, 30, 0)));
        assert_eq!(mcx_winter.ist_hms(), Ok((23, 55, 0)));

        let clk = FixedClock(open);
        assert_eq!(clk.now_ist(), open);
        Ok(())
    }
}
