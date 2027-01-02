//! 2-stage missing-SPAN fallback calibration (`+15%` stale buffer + 3-broker `+10%` haircut)
//! and `LiveBrokerAccountState` freshness check (`<= 5 s` pre-order, `> 30 s` fail-closed
//! `StaleBrokerCapital`, `tf-p2-f2-t3`).

use serde::{Deserialize, Serialize};
use tf_core::{BrokerId, Paise};

/// Maximum trading days prior `.spn` may be used before hard block (`StaleSpanParameters`).
pub const MAX_STALE_SPAN_TRADING_DAYS: u8 = 2;
/// Prior-day stale `.spn` safety buffer (`+15% = 1_500 bps` -> multiplier `11_500 / 10_000`).
pub const STALE_SPAN_BUFFER_BPS: u32 = 1_500;
/// Conservative broker basket-margin haircut (`+10% = 1_000 bps` -> multiplier `1_100 / 1_000`).
pub const BROKER_BASKET_HAIRCUT_PERMILLE: u64 = 1_100;
/// Pre-order desired account freshness (`5 s = 5_000_000_000 ns`).
pub const PRE_ORDER_FRESHNESS_NS: i64 = 5_000_000_000;
/// Hard fail-closed broker capital staleness ceiling (`30 s = 30_000_000_000 ns`).
pub const MAX_BROKER_CAPITAL_STALE_NS: i64 = 30_000_000_000;

/// Live funds, collateral, and margin polled from segment-locked brokers (`Dhan`, `Zerodha`, `Fyers`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveBrokerAccountState {
    /// Segment-locked broker.
    pub broker_id: BrokerId,
    /// Available liquid cash in exact paise.
    pub available_cash: Paise,
    /// Pledged collateral after haircut in exact paise.
    pub collateral: Paise,
    /// Broker-reported utilized margin in exact paise.
    pub utilized_margin: Paise,
    /// Deterministic timestamp (UTC ns) when this snapshot was confirmed from the broker.
    pub fetched_ts_ns: i64,
}

/// Risk rejection codes emitted by calibration and capital freshness guards.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CalibrationRejectCode {
    /// `.spn` file is older than `MAX_STALE_SPAN_TRADING_DAYS` (`2`); block all new F&O entries.
    StaleSpanParameters,
    /// `LiveBrokerAccountState` is older than `30 s`; fail closed (`BlockReason::StaleBrokerCapital`).
    StaleBrokerCapital,
}

/// Outcome of resolving effective SPAN calibration multiplier (`1_000 = 1.000x`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpanCalibrationOutcome {
    /// Effective multiplier in permille (`>= 1_000`, e.g. `1_150` = `+15%`).
    pub multiplier_permille: u64,
    /// Whether a `P1` stale-SPAN alert must be emitted.
    pub emit_alert_p1: bool,
    /// Whether a pre-order live refresh is recommended (`age > 5 s && age <= 30 s`).
    pub needs_preorder_refresh: bool,
}

/// Verify `LiveBrokerAccountState` freshness (`> 30 s` fails closed with `StaleBrokerCapital`).
pub fn check_broker_capital_freshness(
    account: &LiveBrokerAccountState,
    now_ns: i64,
) -> Result<bool, CalibrationRejectCode> {
    let age_ns = now_ns.saturating_sub(account.fetched_ts_ns);
    if !(0..=MAX_BROKER_CAPITAL_STALE_NS).contains(&age_ns) {
        return Err(CalibrationRejectCode::StaleBrokerCapital);
    }
    Ok(age_ns > PRE_ORDER_FRESHNESS_NS)
}

/// Compute effective SPAN calibration multiplier from staleness days and optional 3-broker
/// basket-margin REST quote (`cal_factor = max(1_000, broker_basket / local_span * 1_100)`).
pub fn resolve_span_calibration(
    stale_trading_days: u8,
    local_span: Paise,
    broker_basket_quote: Option<Paise>,
    account: &LiveBrokerAccountState,
    now_ns: i64,
) -> Result<SpanCalibrationOutcome, CalibrationRejectCode> {
    let needs_preorder_refresh = check_broker_capital_freshness(account, now_ns)?;
    if stale_trading_days > MAX_STALE_SPAN_TRADING_DAYS {
        return Err(CalibrationRejectCode::StaleSpanParameters);
    }
    if stale_trading_days == 0 {
        return Ok(SpanCalibrationOutcome {
            multiplier_permille: 1_000,
            emit_alert_p1: false,
            needs_preorder_refresh,
        });
    }

    // Stage 1: prior-day .spn +15% buffer (1_150 permille).
    let mut factor = 1_000_u64 + u64::from(STALE_SPAN_BUFFER_BPS) / 10;

    // Stage 2: 3-broker basket calibration with conservative +10% haircut.
    if let Some(broker_quote) = broker_basket_quote
        && broker_quote.0 > 0
        && local_span.0 > 0
    {
        let ratio_with_haircut = (u128::from(broker_quote.0 as u64)
            * u128::from(BROKER_BASKET_HAIRCUT_PERMILLE))
        .div_ceil(u128::from(local_span.0 as u64));
        let broker_factor = u64::try_from(ratio_with_haircut)
            .unwrap_or(u64::MAX)
            .max(1_000);
        if broker_factor > factor {
            factor = broker_factor;
        }
    }

    Ok(SpanCalibrationOutcome {
        multiplier_permille: factor,
        emit_alert_p1: true,
        needs_preorder_refresh,
    })
}

/// Apply a permille calibration multiplier (`>= 1_000`) to a margin amount using integer ceiling math.
#[must_use]
pub const fn apply_calibration_permille(margin: Paise, multiplier_permille: u64) -> Paise {
    if margin.0 <= 0 {
        return Paise(0);
    }
    let scaled = (margin.0 as u128 * multiplier_permille as u128).div_ceil(1_000);
    Paise(scaled as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh_account(ts: i64) -> LiveBrokerAccountState {
        LiveBrokerAccountState {
            broker_id: BrokerId::Dhan,
            available_cash: Paise(50_000_000),
            collateral: Paise(25_000_000),
            utilized_margin: Paise(10_000_000),
            fetched_ts_ns: ts,
        }
    }

    #[test]
    fn enforces_stale_span_fallback_broker_haircut_and_30s_capital_fail_closed() {
        let now = 100_000_000_000_i64;
        let acct = fresh_account(now - 2_000_000_000);

        // Fresh SPAN -> 1.000x, no P1 alert.
        let ok = resolve_span_calibration(0, Paise(10_000_000), None, &acct, now).expect("ok");
        assert_eq!(ok.multiplier_permille, 1_000);
        assert!(!ok.emit_alert_p1);
        assert!(!ok.needs_preorder_refresh);

        // 1-day stale with broker basket quote 1.20x local -> +10% haircut = 1.320x (1320 permille).
        let cal =
            resolve_span_calibration(1, Paise(10_000_000), Some(Paise(12_000_000)), &acct, now)
                .expect("cal");
        assert_eq!(cal.multiplier_permille, 1_320);
        assert!(cal.emit_alert_p1);
        assert_eq!(
            apply_calibration_permille(Paise(10_000_000), cal.multiplier_permille),
            Paise(13_200_000)
        );

        // > 2 trading days stale -> hard block StaleSpanParameters.
        assert_eq!(
            resolve_span_calibration(3, Paise(10_000_000), None, &acct, now),
            Err(CalibrationRejectCode::StaleSpanParameters)
        );

        // > 30 s stale broker capital -> hard block StaleBrokerCapital!
        let stale_acct = fresh_account(now - 31_000_000_000);
        assert_eq!(
            resolve_span_calibration(0, Paise(10_000_000), None, &stale_acct, now),
            Err(CalibrationRejectCode::StaleBrokerCapital)
        );
    }
}
