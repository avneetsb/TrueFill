//! Hard Zero-CAS (Call Auction / Closing Auction Session) Window Gate (`tf-p2-f13-t5`,
//! `ARCH-01` pure deterministic).
//!
//! Blocks any `Opening`, `ScaleIn`, or non-emergency order during exchange Pre-Open CAS
//! (`09:00–09:15 IST`), Closing CAS (`15:30–15:45 IST`), or MCX pre-open (`< 09:00 IST`)
//! sourced from Market Rules `ContiguousTradingWindow` / `market_session_slots`, returning
//! [`BlockReason::CasWindowLockout`].
//!
//! `OrderIntent::RiskReducing` and `OrderIntent::EmergencyFlatten` are NEVER blocked by the
//! CAS gate during emergency unwinds!

use chrono::NaiveDate;
use tf_core::{BrokerId, OrderIntent};
use tf_rules::{ContiguousTradingWindow, MarketSegment, RulesExchange};

use crate::evaluator::BlockReason;

/// Evaluate the hard zero-CAS window lockout against Market Rules `ContiguousTradingWindow`.
///
/// - `RiskReducing` & `EmergencyFlatten` ALWAYS pass (`Ok(())`).
/// - Any non-emergency order inside Pre-Open CAS, Closing CAS, or outside the contiguous
///   safe MIS entry window returns `Err(BlockReason::CasWindowLockout)`.
pub fn check_cas_window_gate(
    window: &ContiguousTradingWindow,
    intent: OrderIntent,
    utc_ts_ns: i64,
) -> Result<(), BlockReason> {
    if !intent.increases_risk() {
        return Ok(());
    }
    if window.is_cas_lockout(utc_ts_ns) || !window.allows_new_mis_entry(utc_ts_ns) {
        return Err(BlockReason::CasWindowLockout);
    }
    Ok(())
}

/// Convenience wrapper deriving the broker's Market Rules `ContiguousTradingWindow` for `date` and
/// evaluating the zero-CAS lockout gate.
#[allow(clippy::too_many_arguments)]
pub fn check_broker_cas_lockout(
    date: NaiveDate,
    broker_id: BrokerId,
    exchange: RulesExchange,
    segment: MarketSegment,
    is_expiry_day: bool,
    intent: OrderIntent,
    utc_ts_ns: i64,
) -> Result<(), BlockReason> {
    if !intent.increases_risk() {
        return Ok(());
    }
    let window = ContiguousTradingWindow::derive(
        date,
        broker_id,
        exchange,
        segment,
        is_expiry_day,
        [0u8; 32],
    );
    check_cas_window_gate(&window, intent, utc_ts_ns)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tf_rules::calendar::{hms, ist_date_sec_to_utc_ns};

    #[test]
    fn blocks_openings_in_preopen_and_closing_cas_while_exempting_emergency_exits() {
        let day = NaiveDate::from_ymd_opt(2026, 7, 15).expect("day");
        let w = ContiguousTradingWindow::derive(
            day,
            BrokerId::Dhan,
            RulesExchange::Nse,
            MarketSegment::Fno,
            false,
            [1u8; 32],
        );

        // Pre-open CAS (09:07 IST) -> CasWindowLockout for Opening & ScaleIn!
        let preopen = ist_date_sec_to_utc_ns(day, hms(9, 7, 0));
        assert_eq!(
            check_cas_window_gate(&w, OrderIntent::Opening, preopen),
            Err(BlockReason::CasWindowLockout)
        );
        assert_eq!(
            check_cas_window_gate(&w, OrderIntent::ScaleIn, preopen),
            Err(BlockReason::CasWindowLockout)
        );
        // RiskReducing & EmergencyFlatten ALWAYS pass even inside CAS!
        assert!(check_cas_window_gate(&w, OrderIntent::RiskReducing, preopen).is_ok());
        assert!(check_cas_window_gate(&w, OrderIntent::EmergencyFlatten, preopen).is_ok());

        // Safe contiguous window (10:30 IST) -> Allowed!
        let mid_session = ist_date_sec_to_utc_ns(day, hms(10, 30, 0));
        assert!(check_cas_window_gate(&w, OrderIntent::Opening, mid_session).is_ok());

        // Closing CAS (15:35 IST) -> CasWindowLockout for Opening, Allowed for EmergencyFlatten!
        let closing_cas = ist_date_sec_to_utc_ns(day, hms(15, 35, 0));
        assert_eq!(
            check_cas_window_gate(&w, OrderIntent::Opening, closing_cas),
            Err(BlockReason::CasWindowLockout)
        );
        assert!(check_cas_window_gate(&w, OrderIntent::EmergencyFlatten, closing_cas).is_ok());

        // Convenience broker wrapper for MCX pre-open (< 09:00 IST) -> CasWindowLockout!
        assert_eq!(
            check_broker_cas_lockout(
                day,
                BrokerId::Fyers,
                RulesExchange::Mcx,
                MarketSegment::Com,
                false,
                OrderIntent::Opening,
                ist_date_sec_to_utc_ns(day, hms(8, 55, 0)),
            ),
            Err(BlockReason::CasWindowLockout)
        );
    }
}
