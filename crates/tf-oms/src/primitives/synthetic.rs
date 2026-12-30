//! Server-side gap-safe OCO, Bracket, and Trailing-SL synthetic manager (`tf-p2-f1-t3`).
//!
//! Enforces conservative SL-before-target evaluation whenever a gap tick crosses both bounds.

use serde::{Deserialize, Serialize};
use tf_core::Price;

use crate::fsm::Side;

/// Outcome of evaluating a server-side OCO / Trailing-SL bracket against an observed LTP.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SyntheticTrigger {
    /// Neither stop-loss nor take-profit triggered yet.
    Hold,
    /// Stop-loss triggered (takes priority over target on gap ticks).
    StopLossHit {
        /// Trigger price in `1e-4` INR.
        trigger_price: Price,
    },
    /// Take-profit target triggered.
    TargetHit {
        /// Target price in `1e-4` INR.
        target_price: Price,
    },
}

/// Active server-side OCO / Trailing-SL bracket attached to an open position.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OcoBracket {
    /// Position entry side (`Buy` = long position; `Sell` = short position).
    pub entry_side: Side,
    /// Stop-loss price (`Price(i64)` in `1e-4` INR).
    pub stop_loss_price: Price,
    /// Take-profit target price (`Price(i64)` in `1e-4` INR).
    pub target_price: Price,
    /// Optional trailing distance (`1e-4` INR); `0` disables trailing.
    pub trailing_offset_1e4: i64,
    /// Best favorable price seen since entry (for monotonic trailing SL ratchet).
    pub best_favorable_price: Price,
    /// `true` once one leg fired (cancels sibling leg idempotently).
    pub triggered: bool,
}

impl OcoBracket {
    /// Construct a validated server-side OCO / Trailing-SL bracket.
    pub fn new(
        entry_side: Side,
        entry_price: Price,
        stop_loss_price: Price,
        target_price: Price,
        trailing_offset_1e4: i64,
    ) -> Result<Self, &'static str> {
        if entry_price.0 <= 0 || stop_loss_price.0 <= 0 || target_price.0 <= 0 {
            return Err("bracket prices must be > 0");
        }
        if trailing_offset_1e4 < 0 {
            return Err("trailing_offset_1e4 must be >= 0");
        }
        Ok(Self {
            entry_side,
            stop_loss_price,
            target_price,
            trailing_offset_1e4,
            best_favorable_price: entry_price,
            triggered: false,
        })
    }

    /// Evaluate incoming `tick_low..=tick_high` range conservatively (SL checked strictly BEFORE target).
    pub fn evaluate_bar_or_tick(&mut self, tick_low: Price, tick_high: Price) -> SyntheticTrigger {
        if self.triggered {
            return SyntheticTrigger::Hold;
        }
        match self.entry_side {
            Side::Buy => {
                // Gap-safe conservative order: stop-loss checked FIRST!
                if tick_low.0 <= self.stop_loss_price.0 {
                    self.triggered = true;
                    return SyntheticTrigger::StopLossHit {
                        trigger_price: self.stop_loss_price,
                    };
                }
                if tick_high.0 >= self.target_price.0 {
                    self.triggered = true;
                    return SyntheticTrigger::TargetHit {
                        target_price: self.target_price,
                    };
                }
                if self.trailing_offset_1e4 > 0 && tick_high.0 > self.best_favorable_price.0 {
                    self.best_favorable_price = tick_high;
                    let candidate_sl = tick_high.0.saturating_sub(self.trailing_offset_1e4);
                    if candidate_sl > self.stop_loss_price.0 {
                        self.stop_loss_price = Price(candidate_sl);
                    }
                }
            }
            Side::Sell => {
                if tick_high.0 >= self.stop_loss_price.0 {
                    self.triggered = true;
                    return SyntheticTrigger::StopLossHit {
                        trigger_price: self.stop_loss_price,
                    };
                }
                if tick_low.0 <= self.target_price.0 {
                    self.triggered = true;
                    return SyntheticTrigger::TargetHit {
                        target_price: self.target_price,
                    };
                }
                if self.trailing_offset_1e4 > 0 && tick_low.0 < self.best_favorable_price.0 {
                    self.best_favorable_price = tick_low;
                    let candidate_sl = tick_low.0.saturating_add(self.trailing_offset_1e4);
                    if candidate_sl < self.stop_loss_price.0 {
                        self.stop_loss_price = Price(candidate_sl);
                    }
                }
            }
        }
        SyntheticTrigger::Hold
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gap_safe_sl_takes_priority_and_trailing_sl_ratchets_monotonically() {
        let mut br = OcoBracket::new(
            Side::Buy,
            Price(1_000_000),
            Price(980_000),
            Price(1_050_000),
            20_000,
        )
        .expect("br");
        // Price rallies to 1_030_000 -> trailing SL ratchets from 980_000 to 1_010_000.
        assert_eq!(
            br.evaluate_bar_or_tick(Price(1_005_000), Price(1_030_000)),
            SyntheticTrigger::Hold
        );
        assert_eq!(br.stop_loss_price, Price(1_010_000));

        // Gap bar hits BOTH SL and target -> SL MUST fire conservatively!
        assert_eq!(
            br.evaluate_bar_or_tick(Price(990_000), Price(1_060_000)),
            SyntheticTrigger::StopLossHit {
                trigger_price: Price(1_010_000)
            }
        );
        // Once triggered, sibling leg is cancelled and future ticks hold.
        assert_eq!(
            br.evaluate_bar_or_tick(Price(1_060_000), Price(1_070_000)),
            SyntheticTrigger::Hold
        );
    }
}
